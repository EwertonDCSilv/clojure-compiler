//! Build-time expansion of user macros (ADR-0004, issues #212 and #213).
//!
//! This stage runs after dependency loading and before semantic analysis.
//! Top-level forms are grouped by source file and, within a file, by its `ns`
//! declarations; a file starts in `user`, matching the reader's default
//! context. Dependencies arrive before their dependents, so a namespace's
//! macros are registered before any namespace that requires it is expanded.
//!
//! A namespace that defines `defmacro` gets its own bootstrap interpreter (see
//! `namespace`): each macro becomes an interpreted function of `&form`, `&env`
//! (the call site's visible locals) and its parameters, and the namespace's `def`/`defn`/`defn-`/`defonce`
//! forms are evaluated in source order so macro bodies can call earlier helpers.
//! `defmacro` forms are removed from the compiled program. A namespace that
//! neither defines macros nor requires a namespace that does passes through
//! untouched, so programs without user macros reach the analyzer unchanged.
//!
//! A top-level `do` is replaced by its forms, which are then handled as
//! top-level forms in order (#967); the analyzer splices the forms of programs
//! that skip this stage the same way.
//!
//! Forms are expanded to a fixed point. A list head names a macro when it is:
//! an unqualified macro of the current namespace; a name referred through
//! `:refer` or `:use`; or a name qualified by an alias or by the full name of a
//! namespace that defines it (syntax quote emits the latter). Each macro runs in
//! the interpreter of the namespace that defined it, so its helpers stay
//! available. Results are converted back to syntax with the call's span, and
//! `quote` and `ns` forms are never traversed. A core threading macro (`->`, `->>`,
//! `some->`, `some->>`, `cond->`, `cond->>`) is threaded before its steps are
//! expanded, as the JVM expands the outer form first, so a user macro used as a
//! step receives the threaded argument (#379). Expansion tracks lexical locals
//! (see `scoped`, #1152): a local that shadows a macro name in operator
//! position is called, and `&env` maps the visible local symbols to `nil`.
//!
//! The interpreter has no file, network, environment or process primitives, so
//! expansion cannot perform I/O. Helpers the interpreter cannot evaluate are
//! skipped; a macro that needs them fails with E0130 naming them. A macro body
//! can call the public functions of the namespaces its namespace requires, by
//! alias, `:refer` or full name (see `helpers`, #923); a private one fails
//! with E0130 and the JVM's `is not public` message.

mod call_site;
pub(crate) mod caller_classes;
mod definition;
mod foreign_methods;
mod helpers;
mod namespace;
mod requires;
mod runtime_calls;
mod scoped;
mod set_macro;
mod var_tests;

use crate::session::BuildSession;
use clojure_diagnostics::Diagnostic;
use clojure_expand::{LexicalScope, SpecialForm};
use clojure_interp::{value_to_form_from, Origins};
use clojure_span::{SourceMap, Spanned};
use clojure_syntax::{Form, Name, SForm};
use definition::{
    declared_namespace, definition_name, has_definition, head_is, head_is_unexpanded, macro_arity,
    parse_defmacro,
};
use helpers::Helpers;
use namespace::NamespaceMacros;
use requires::Refs;
use set_macro::{defines_macro, set_macro_target, var_alias};
use std::collections::{HashMap, HashSet, VecDeque};

/// Maximum chain of nested expansions of one call before E0131.
const MAX_EXPANSION_DEPTH: usize = 256;

/// Macro tables of every namespace expanded so far, by namespace name.
type Registry = HashMap<String, NamespaceMacros>;

/// Expands user macros in `forms`, preserving the order of every other form.
///
/// # Errors
///
/// Returns E0133 for a malformed `defmacro`; E0130 when a macro definition or
/// call fails in the interpreter; E0131 when expansion does not terminate within
/// [`MAX_EXPANSION_DEPTH`]; E0132 when a macro returns a function; E0134 when a
/// macro is called before its `defmacro`; and E0135 when another namespace calls
/// a private macro.
pub(crate) fn expand_user_macros(
    forms: Vec<SForm>,
    session: &BuildSession,
    sources: &SourceMap,
) -> Result<Vec<SForm>, Diagnostic> {
    // One counter per build, shared with the data readers (#753): expansions
    // from different namespaces nest, so generated names must not repeat
    // across their interpreters (#247).
    let mut build = Build {
        registry: Registry::new(),
        helpers: Helpers::default(),
        session,
        sources,
    };
    let mut output = Vec::with_capacity(forms.len());
    let mut group = Vec::new();
    let mut namespace = String::from("user");
    let mut source = forms.first().map(|form| form.span.source);
    for form in forms {
        let new_file = Some(form.span.source) != source;
        let declared = declared_namespace(&form);
        if new_file || declared.is_some() {
            let finished = std::mem::take(&mut group);
            output.extend(build.expand_namespace(&namespace, finished)?);
            namespace = declared.unwrap_or_else(|| String::from("user"));
            source = Some(form.span.source);
        }
        group.push(form);
    }
    output.extend(build.expand_namespace(&namespace, group)?);
    Ok(output)
}

/// The state of one build's expansion, shared by its namespace groups.
struct Build<'b> {
    registry: Registry,
    helpers: Helpers,
    session: &'b BuildSession,
    /// Resolves call spans to the file and line a macro's `&form` reports.
    sources: &'b SourceMap,
}

impl Build<'_> {
    /// Expands the top-level forms of one namespace in source order.
    ///
    /// The definitions of a namespace without macros are recorded in `helpers`,
    /// so the macro bodies of a namespace that requires it can call them (#923).
    fn expand_namespace(
        &mut self,
        namespace: &str,
        forms: Vec<SForm>,
    ) -> Result<Vec<SForm>, Diagnostic> {
        let refs = Refs::from_forms(&forms);
        let defines = forms.iter().any(defines_macro);
        if !defines && !refs.required().any(|t| self.registry.contains_key(t)) {
            let forms = var_tests::lift_all(forms, namespace);
            self.helpers.record(namespace, &forms);
            return Ok(forms);
        }
        let own = match defines {
            true => Some(self.namespace_macros(&forms, &refs)?),
            false => None,
        };
        let mut group = GroupExpander {
            namespace: namespace.to_owned(),
            refs,
            own,
            classes: Vec::new(),
            helpers: &mut self.helpers,
            registry: &mut self.registry,
            sources: self.sources,
            pending: pending_macros(&forms),
            var_aliases: HashMap::new(),
            threading_locals: 0,
            session: self.session,
        };
        let output = group.run(forms)?;
        let own = group.own;
        match own {
            Some(own) => {
                self.registry.insert(namespace.to_owned(), own);
            }
            None => self.helpers.record(namespace, &output),
        }
        Ok(output)
    }

    /// A new macro table for a namespace with `forms` and `refs`, with the
    /// functions of its required namespaces imported (#923).
    fn namespace_macros(
        &mut self,
        forms: &[SForm],
        refs: &Refs,
    ) -> Result<NamespaceMacros, Diagnostic> {
        new_macro_table(&mut self.helpers, forms, refs, &self.registry, self.session)
    }
}

/// A new macro table for a namespace with `forms` and `refs`, with the
/// functions of its required namespaces in `registry` and `helpers`
/// imported (#923).
fn new_macro_table(
    helpers: &mut Helpers,
    forms: &[SForm],
    refs: &Refs,
    registry: &Registry,
    session: &BuildSession,
) -> Result<NamespaceMacros, Diagnostic> {
    let mut own = NamespaceMacros::new(session).map_err(unavailable)?;
    helpers
        .import(&mut own, forms, refs, registry, session)
        .map_err(unavailable)?;
    Ok(own)
}

/// Names of the macros `forms` define, so earlier calls to them are rejected.
fn pending_macros(forms: &[SForm]) -> HashSet<String> {
    forms
        .iter()
        .filter(|form| head_is(form, &["defmacro"]))
        .filter_map(|form| parse_defmacro(form).ok().map(|definition| definition.name))
        .collect()
}

/// Which namespace's interpreter runs a resolved macro.
#[derive(Clone)]
enum Owner {
    Own,
    Foreign(String),
}

/// A macro resolved from a call head: its owner and simple name.
type Resolved = Option<(Owner, String)>;

/// Expansion state of one namespace group.
struct GroupExpander<'r> {
    namespace: String,
    refs: Refs,
    /// This namespace's macros; `None` until it defines one.
    own: Option<NamespaceMacros>,
    /// The records and imports of this namespace so far, which the macros
    /// of other namespaces resolve in it (#1259).
    classes: Vec<caller_classes::CallerClass>,
    /// Definitions of the build's namespaces without macros (#923).
    helpers: &'r mut Helpers,
    registry: &'r mut Registry,
    /// Resolves call spans to the file and line a macro's `&form` reports.
    sources: &'r SourceMap,
    /// Macros defined later in this group, so earlier calls are rejected.
    pending: HashSet<String>,
    /// Names whose top-level `def` made their value another Var, with that
    /// Var's symbol, for a later `.setMacro` (#1308).
    var_aliases: HashMap<String, Name>,
    /// Numbers the locals of threading macros expanded here (#379).
    threading_locals: u64,
    /// The build's shared counter, for scratch interpreters (#1091).
    session: &'r BuildSession,
}

impl GroupExpander<'_> {
    /// Defines macros and expands every other form, in source order.
    ///
    /// A top-level `do`, written or returned by a macro, is replaced by its
    /// forms, each handled here as a top-level form (#967). As on the JVM, a
    /// top-level macro call is expanded one step at a time, so the definitions
    /// of a returned `do` are remembered before its next form expands. A
    /// `defmethod` of another macro namespace's multimethod is registered
    /// there before the next form expands (#1091).
    fn run(&mut self, forms: Vec<SForm>) -> Result<Vec<SForm>, Diagnostic> {
        let mut output = Vec::with_capacity(forms.len());
        let mut pending: VecDeque<(SForm, usize)> = forms.into_iter().map(|f| (f, 0)).collect();
        while let Some((form, depth)) = pending.pop_front() {
            if let Some(body) = clojure_analyzer::top_level_do_body(&form) {
                let body = body.iter().rev().map(|item| (item.clone(), depth));
                body.for_each(|item| pending.push_front(item));
                continue;
            }
            if head_is(&form, &["defmacro"]) {
                self.ensure_own(&output, &form, &pending)?;
                self.define(&form)?;
                continue;
            }
            if let Some(step) = self.expand_call(&form, depth)? {
                pending.push_front((step, depth + 1));
                continue;
            }
            let form = self.expand(form, depth, &mut LexicalScope::default())?;
            if clojure_analyzer::top_level_do_body(&form).is_some() {
                pending.push_front((form, depth));
                continue;
            }
            self.record(&form);
            if let Some(name) = set_macro_target(&form) {
                self.set_macro(&form, &name)?;
            }
            self.add_foreign_method(&form, &output)?;
            output.push(form);
        }
        Ok(output)
    }

    /// Creates this namespace's macro table when `defmacro`, the next form,
    /// came from a macro's expansion in a namespace that wrote none, as
    /// macrovich's `deftime` returns (#1125). The table imports the helpers
    /// that the group's forms name, then replays the `ns` form and the
    /// definitions already in `output`, so the new macros see them.
    fn ensure_own(
        &mut self,
        output: &[SForm],
        defmacro: &SForm,
        pending: &VecDeque<(SForm, usize)>,
    ) -> Result<(), Diagnostic> {
        if self.own.is_some() {
            return Ok(());
        }
        let group: Vec<SForm> = output
            .iter()
            .chain(std::iter::once(defmacro))
            .chain(pending.iter().map(|(form, _)| form))
            .cloned()
            .collect();
        let own = new_macro_table(
            self.helpers,
            &group,
            &self.refs,
            self.registry,
            self.session,
        )
        .map_err(|diagnostic| diagnostic.with_span(defmacro.span))?;
        self.own = Some(own);
        output.iter().for_each(|form| self.record(form));
        Ok(())
    }

    /// Updates the interpreter after the top-level `form`: enters its namespace,
    /// remembers its definition, declares its record or type class or the
    /// aliases of its `alias` calls, so later macro bodies can use them, and
    /// notes a `def` whose value is another Var, for a later `.setMacro`.
    fn record(&mut self, form: &SForm) {
        self.classes.extend(caller_classes::declared_classes(form));
        self.var_aliases.extend(var_alias(form));
        let Some(own) = self.own.as_mut() else {
            return;
        };
        if head_is(form, &["ns"]) {
            own.enter_namespace(form);
        }
        if has_definition(form) {
            own.remember(form, definition_name(form));
        }
        if head_is(form, &["defrecord", "deftype"]) {
            own.declare_type(form);
        }
        own.declare_aliases(form);
    }

    /// One expansion step of `form` when its head names a macro, else `None`.
    fn expand_call(&mut self, form: &SForm, depth: usize) -> Result<Option<SForm>, Diagnostic> {
        let Form::List(items) = &form.node else {
            return Ok(None);
        };
        let scope = LexicalScope::default();
        match self.resolve(items, form.span, &scope)? {
            Some((owner, name)) => self.call(&owner, &name, form, depth, &scope).map(Some),
            None => Ok(None),
        }
    }

    /// Evaluates one `defmacro` in this namespace's interpreter.
    fn define(&mut self, form: &SForm) -> Result<(), Diagnostic> {
        let definition = parse_defmacro(form)?;
        // Core-qualified, so a namespace that excludes `fn` still works (#1296).
        let mut arities = vec![clojure_expand::core_symbol("fn", form.span)];
        for (params, body) in definition.methods {
            let mut scope = LexicalScope::default();
            scope.bind_pattern(params);
            let mut expanded = Vec::with_capacity(body.len());
            for item in body {
                expanded.push(self.expand(item.clone(), 0, &mut scope)?);
            }
            arities.push(macro_arity(params, expanded, form));
        }
        let function = Spanned::new(Form::List(arities), form.span);
        // INVARIANT: `own` exists whenever the group contains a `defmacro`.
        let Some(own) = self.own.as_mut() else {
            return Err(unavailable("namespace sem tabela de macros".into()));
        };
        own.install(
            &self.namespace,
            &definition.name,
            definition.private,
            &function,
        )
        .map_err(|message| expansion_failure(form, &definition.name, &message, own))?;
        self.pending.remove(&definition.name);
        Ok(())
    }

    /// Replaces macro calls in `form` until no resolvable call remains, with
    /// `scope` as the visible locals (#1152). A definition with `:test` name
    /// metadata is first lifted into its registration (#1093), so the test
    /// form expands like any other.
    fn expand(
        &mut self,
        form: SForm,
        depth: usize,
        scope: &mut LexicalScope,
    ) -> Result<SForm, Diagnostic> {
        let span = form.span;
        if let Some(lifted) = var_tests::lift(&form, &self.namespace) {
            return self.expand(lifted, depth + 1, scope);
        }
        let node = match form.node {
            Form::List(items) => return self.expand_list(items, span, depth, scope),
            Form::Vector(items) => Form::Vector(self.expand_all(items, depth, scope)?),
            Form::Set(items) => Form::Set(self.expand_all(items, depth, scope)?),
            Form::Map(pairs) => Form::Map(self.expand_pairs(pairs, depth, scope)?),
            Form::Meta { meta, form } => Form::Meta {
                meta,
                form: Box::new(self.expand(*form, depth, scope)?),
            },
            other => other,
        };
        Ok(Spanned::new(node, span))
    }

    /// Expands list `items`: a `macroexpand` call on a quoted user-macro call
    /// is folded (see `runtime_calls`) and `(var m)` of a user macro becomes
    /// its compiled Var (see `set_macro`); a macro call, then a core threading
    /// macro, expand and are expanded again; `quote` and `ns` are kept; any other list has
    /// its operands expanded in the scope its head sets up.
    fn expand_list(
        &mut self,
        items: Vec<SForm>,
        span: clojure_span::Span,
        depth: usize,
        scope: &mut LexicalScope,
    ) -> Result<SForm, Diagnostic> {
        if let Some(folded) = self.fold_runtime_call(&items, span, depth, scope)? {
            return Ok(folded);
        }
        if let Some(var) = self.macro_var(&items, span, scope) {
            return Ok(var);
        }
        if let Some((owner, name)) = self.resolve(&items, span, scope)? {
            let call = Spanned::new(Form::List(items), span);
            let expanded = self.call(&owner, &name, &call, depth, scope)?;
            return self.expand(expanded, depth + 1, scope);
        }
        if let Some(threaded) = self.thread(&items, span, scope) {
            return self.expand(threaded, depth + 1, scope);
        }
        if head_is_unexpanded(&items) {
            return Ok(Spanned::new(Form::List(items), span));
        }
        self.expand_operands(items, span, depth, scope)
    }

    /// Threads a core threading-macro call before its steps are expanded, as the
    /// JVM expands the outer form first (#379), so a user macro used as a step
    /// receives the threaded argument. `None` for any other call.
    fn thread(
        &mut self,
        items: &[SForm],
        span: clojure_span::Span,
        scope: &LexicalScope,
    ) -> Option<SForm> {
        let (head, args) = items.split_first()?;
        let Form::Symbol(name) = head.node.strip_meta() else {
            return None;
        };
        if scoped::is_local_head(name, scope) {
            return None;
        }
        let builtin = clojure_expand::builtin_name(name)?;
        if !clojure_expand::THREADING_MACROS.contains(&builtin) {
            return None;
        }
        clojure_expand::expand_threading(&name.name, args, span, &mut self.threading_locals)
    }

    /// Expands each of `items` at `depth`.
    fn expand_all(
        &mut self,
        items: Vec<SForm>,
        depth: usize,
        scope: &mut LexicalScope,
    ) -> Result<Vec<SForm>, Diagnostic> {
        items
            .into_iter()
            .map(|item| self.expand(item, depth, scope))
            .collect()
    }

    /// Expands the keys and values of map entries at `depth`.
    fn expand_pairs(
        &mut self,
        pairs: Vec<(SForm, SForm)>,
        depth: usize,
        scope: &mut LexicalScope,
    ) -> Result<Vec<(SForm, SForm)>, Diagnostic> {
        pairs
            .into_iter()
            .map(|(key, value)| {
                Ok((
                    self.expand(key, depth, scope)?,
                    self.expand(value, depth, scope)?,
                ))
            })
            .collect()
    }

    /// Resolves the macro named by a call's head, if any.
    ///
    /// An unqualified head that names a special form (`def`, `if`, `do`, ...)
    /// is that special form even when the namespace defines a macro of the
    /// same name, which is reached qualified, as on the JVM (#927). An
    /// unqualified head that names a visible local in `scope` is a call of
    /// that local (#1152). Any other unqualified head tries this namespace,
    /// then referred namespaces; a qualified head tries the namespace its
    /// qualifier or alias names.
    ///
    /// # Errors
    ///
    /// Returns E0134 for a call to a macro of this namespace defined later and
    /// E0135 for a call to another namespace's private macro.
    fn resolve(
        &self,
        items: &[SForm],
        span: clojure_span::Span,
        scope: &LexicalScope,
    ) -> Result<Resolved, Diagnostic> {
        let Some(Form::Symbol(head)) = items.first().map(|head| head.node.strip_meta()) else {
            return Ok(None);
        };
        let special = head.ns.is_none() && SpecialForm::named(&head.name).is_some();
        if special || scoped::is_local_head(head, scope) {
            return Ok(None);
        }
        let target = head
            .ns
            .as_deref()
            .map(|qualifier| self.refs.alias(qualifier).unwrap_or(qualifier));
        if target.is_none_or(|target| target == self.namespace) {
            if let Some(found) = self.resolve_own(head, span)? {
                return Ok(Some(found));
            }
        }
        if target.is_none() {
            if let Some((namespace, original)) = self.refs.renamed_target(&head.name) {
                return self.resolve_foreign(namespace, original, span);
            }
        }
        let candidates: Vec<&str> = match target {
            Some(target) => vec![target],
            None => self.refs.refer_targets(&head.name).collect(),
        };
        for candidate in candidates.into_iter().filter(|c| *c != self.namespace) {
            if let Some(found) = self.resolve_foreign(candidate, &head.name, span)? {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    /// Resolves a macro of this namespace, rejecting calls before its definition.
    fn resolve_own(&self, head: &Name, span: clojure_span::Span) -> Result<Resolved, Diagnostic> {
        if self.own.as_ref().is_some_and(|own| own.has(&head.name)) {
            return Ok(Some((Owner::Own, head.name.clone())));
        }
        if !self.pending.contains(&head.name) {
            return Ok(None);
        }
        Err(Diagnostic::error(
            "E0134",
            format!("macro {} usada antes de sua definição", head.name),
        )
        .with_span(span))
    }

    /// Resolves a public macro of another, already expanded namespace.
    fn resolve_foreign(
        &self,
        target: &str,
        name: &str,
        span: clojure_span::Span,
    ) -> Result<Resolved, Diagnostic> {
        let Some(macros) = self.registry.get(target).filter(|macros| macros.has(name)) else {
            return Ok(None);
        };
        if !macros.is_private(name) {
            return Ok(Some((Owner::Foreign(target.to_owned()), name.to_owned())));
        }
        Err(Diagnostic::error(
            "E0135",
            format!(
                "macro {target}/{name} é privada e não pode ser usada em {}",
                self.namespace
            ),
        )
        .with_span(span))
    }

    /// Invokes a resolved macro with `&form`, `&env` (the locals of `scope`)
    /// and its unevaluated arguments.
    fn call(
        &mut self,
        owner: &Owner,
        name: &str,
        call: &SForm,
        depth: usize,
        scope: &LexicalScope,
    ) -> Result<SForm, Diagnostic> {
        if depth >= MAX_EXPANSION_DEPTH {
            return Err(Diagnostic::error(
                "E0131",
                format!("expansão da macro {name} excedeu {MAX_EXPANSION_DEPTH} níveis"),
            )
            .with_span(call.span));
        }
        let mut origins = Origins::default();
        let site = call_site::of(self.sources, call, &mut origins);
        let mut args = vec![site.form, scoped::env_value(scope)];
        if let Form::List(items) = &call.node {
            args.extend(items[1..].iter().map(|item| origins.value_of(item)));
        }
        self.session
            .set_caller(&self.namespace, self.classes.clone());
        let (owner, name) = self.dealiased(owner.clone(), name.to_owned());
        let name = name.as_str();
        let macros = match &owner {
            Owner::Own => self.own.as_mut(),
            Owner::Foreign(target) => self.registry.get_mut(target),
        }
        .ok_or_else(|| unavailable(format!("macro {name} sem namespace")))?;
        let value = macros
            .invoke(name, &self.namespace, &site.file, args)
            .map_err(|message| expansion_failure(call, name, &message, macros))?;
        value_to_form_from(&value, call.span, &origins).map_err(|message| {
            Diagnostic::error(
                "E0132",
                format!("macro {name} não produziu uma forma: {message}"),
            )
            .with_span(call.span)
        })
    }
}

/// Builds an E0130 diagnostic, naming helpers the owning interpreter skipped.
fn expansion_failure(
    at: &SForm,
    name: &str,
    message: &str,
    macros: &NamespaceMacros,
) -> Diagnostic {
    let diagnostic =
        Diagnostic::error("E0130", format!("erro ao expandir macro {name}: {message}"))
            .with_span(at.span);
    match macros.skipped_note() {
        Some(note) => diagnostic.with_note(note),
        None => diagnostic,
    }
}

/// Reports that the macro interpreter could not be prepared.
fn unavailable(message: String) -> Diagnostic {
    Diagnostic::error(
        "E0130",
        format!("interpretador de macros indisponível: {message}"),
    )
}

#[cfg(test)]
#[path = "../tests/unit/macroexpand/mod.rs"]
mod tests;
