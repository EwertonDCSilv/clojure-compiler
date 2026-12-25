//! Scope, capture, and expression analysis: the `Frame`/`Analyzer` core
//! that resolves lexical locals and captures, assigns closure-conversion
//! frame slots, and validates call/`recur` arities. Kept as one cohesive
//! module rather than split further across private-field boundaries.

use crate::ast::*;
use crate::catch_clauses::{catch_handler, split_try};
use crate::int_literal::int_literal;
use crate::primitives::*;
use crate::regex_dialect;
use crate::top_level::*;
use clojure_diagnostics::Diagnostic;
use clojure_expand::destructure;
use clojure_expand::{
    is_core,
    macros::{case, case_star, letfn, reify},
};
use clojure_span::Span;
use clojure_syntax::{Form, SForm};
use std::collections::HashMap;

/// Lexical frame for one function or lambda analysis.
pub(crate) struct Frame {
    pub(crate) locals: Vec<crate::mutable_fields::LocalBinding>,
    pub(crate) next_slot: u32,
    pub(crate) max_slots: u32,
    pub(crate) recur_arity: Vec<usize>,
    pub(crate) is_lambda: bool,
    pub(crate) captures: Vec<Ast>,
    pub(crate) capture_names: Vec<(String, Option<crate::mutable_fields::FieldKind>)>,
    /// Whether this synthetic thunk preserves writable field captures.
    pub(crate) capture_field_cells: bool,
}

impl Frame {
    /// An empty frame; `is_lambda` marks a closure body, whose free locals become
    /// captures.
    pub(crate) fn new(is_lambda: bool) -> Self {
        Frame {
            locals: Vec::new(),
            next_slot: 0,
            max_slots: 0,
            recur_arity: Vec::new(),
            is_lambda,
            captures: Vec::new(),
            capture_names: Vec::new(),
            capture_field_cells: false,
        }
    }
}

/// Expression analyzer for one top-level form.
///
/// It borrows the program tables of the first pass (`sigs`: the `(fixed,
/// variadic)` arities of each mangled function name; `protos`: each protocol
/// method's id and arity; `records`: the record names), keeps a stack of lexical
/// `frames`, and collects the lifted lambdas in `functions`, numbered by `lam`.
pub(crate) struct Analyzer<'a> {
    pub(crate) sigs: &'a HashMap<String, Vec<(usize, bool)>>,
    pub(crate) protos: &'a HashMap<String, (i64, usize)>,
    /// Protocol name -> first method id, for `satisfies?` (issue #290).
    pub(crate) protocols: &'a HashMap<String, i64>,
    pub(crate) records: &'a std::collections::HashSet<String>,
    /// `deftype` short name -> class name, its dispatch key (issue #433).
    pub(crate) deftypes: &'a HashMap<String, String>,
    /// Field names declared by any `defrecord`, for `(.field r)` reads (#391).
    pub(crate) record_fields: &'a std::collections::HashSet<String>,
    /// Mangled top-level `def` name -> permanent-root index (ADR-0013 Gate 1).
    pub(crate) globals: &'a HashMap<String, u32>,
    /// Multimethod names and their runtime registration IDs.
    pub(crate) multis: &'a HashMap<String, i64>,
    /// Per-namespace alias -> target-namespace, for qualified references.
    pub(crate) aliases: &'a HashMap<String, HashMap<String, String>>,
    /// Per-namespace names referred with `:refer`/`:use` (issue #244).
    pub(crate) refers: &'a HashMap<String, crate::refers::NamespaceRefers>,
    /// Namespace of the current top-level form; drives `def`/`defn` mangling.
    pub(crate) cur_ns: String,
    pub(crate) frames: Vec<Frame>,
    pub(crate) functions: Vec<Function>,
    pub(crate) lam: u32,
    /// Whether unregistered interop lowers to the JVM bridge (`--jvm-interop`).
    pub(crate) jvm_interop: bool,
    /// Whether the emulated JDK classes resolve (#893).
    pub(crate) jdk_emulation: crate::JdkEmulation,
    /// The top-level `*unchecked-math*` setting of the current file (#1095).
    pub(crate) unchecked_math: crate::unchecked_math::UncheckedMath,
}

/// Returns whether any declared arity accepts `n` arguments.
pub(crate) fn arity_accepts(arities: &[(usize, bool)], n: usize) -> bool {
    arities
        .iter()
        .any(|&(fixed, variadic)| if variadic { n >= fixed } else { n == fixed })
}

impl<'a> Analyzer<'a> {
    /// The innermost frame.
    pub(crate) fn top(&mut self) -> &mut Frame {
        self.frames.last_mut().unwrap()
    }

    /// Analyzes a body; only its last form keeps the `tail` position. An empty body
    /// is nil and a single form is returned without a `Do` node.
    pub(crate) fn analyze_body(
        &mut self,
        body: &[SForm],
        _span: Span,
        tail: bool,
    ) -> Result<Ast, Diagnostic> {
        if body.is_empty() {
            return Ok(Ast::Nil);
        }
        let last = body.len() - 1;
        let mut stmts = Vec::new();
        for (i, f) in body.iter().enumerate() {
            stmts.push(self.analyze(f, tail && i == last)?);
        }
        if stmts.len() == 1 {
            Ok(stmts.into_iter().next().unwrap())
        } else {
            Ok(Ast::Do(stmts))
        }
    }

    /// Analyzes one form. Literals become constant nodes (a character becomes a
    /// `char` call), symbols resolve to locals, captures or globals, collection
    /// literals analyze their items, lists go through `analyze_list`, and a regex is
    /// checked against the ADR-0022 dialect. `recur` is allowed only where `tail`.
    pub(crate) fn analyze(&mut self, f: &SForm, tail: bool) -> Result<Ast, Diagnostic> {
        match f.node.strip_meta() {
            Form::Nil => Ok(Ast::Nil),
            Form::Bool(b) => Ok(Ast::Bool(*b)),
            Form::Int(n) => Ok(int_literal(*n)),
            Form::Float(x) => Ok(Ast::Float(*x)),
            Form::Str(s) => Ok(Ast::Str(s.clone())),
            Form::Char(c) => Ok(Ast::Call {
                // Character literals lower through `char` to an immediate code point.
                callee: Callee::Prim(Prim::CharOf),
                args: vec![Ast::Int(*c as u32 as i64)],
            }),
            // A namespaced keyword is a keyword whose name contains a slash, e.g.
            // `:cljn.error/domain` -> keyword text `cljn.error/domain` (ADR-0013 §7).
            Form::Keyword(n) => Ok(Ast::Keyword(keyword_text(n))),
            Form::Symbol(n) => self.symbol_named(n, f.span),
            Form::Vector(items) => self.analyze_vector(f, items),
            Form::Set(items) => Ok(Ast::SetLit(
                items
                    .iter()
                    .map(|it| self.analyze(it, false))
                    .collect::<Result<_, _>>()?,
            )),
            Form::Map(pairs) => self.analyze_map(f, pairs),
            Form::List(items) => self.analyze_list(items, f.span, tail),
            Form::Regex(source) => {
                self.analyze(&regex_dialect::literal_form(source, f.span)?, tail)
            }
            other => Err(unsupported_literal(other, f.span)),
        }
    }

    /// Resolves a symbol in value position to a local, capture, or function ref.
    pub(crate) fn analyze_symbol_value(
        &mut self,
        ns: &Option<String>,
        name: &str,
        span: Span,
    ) -> Result<Ast, Diagnostic> {
        // Unqualified names may be locals; they and `clojure.core/` names may be dynamic Vars.
        if ns.is_none() || is_core(ns.as_deref()) {
            if let Some(ast) = ns.is_none().then(|| self.resolve(name)).flatten() {
                return Ok(ast);
            }
            if let Some(id) = dyn_var_id(name) {
                // A dynamic Var in value position lowers to `(var-get id)`.
                return Ok(Ast::Call {
                    callee: Callee::Prim(Prim::VarGet),
                    args: vec![Ast::Int(id)],
                });
            }
        }
        // Top-level reference: resolve per-namespace to a mangled symbol.
        if let Some(sym) = self.resolve_top(ns.as_deref(), name) {
            if let Some(&idx) = self.globals.get(&sym) {
                return Ok(Ast::GlobalRef(idx));
            }
            return Ok(Ast::FnRef(sym));
        }
        // A record or `deftype` name as a value is its dispatch key, as `type` returns
        // it (#313, #433).
        if let Some(key) = ns.is_none().then(|| self.type_value(name)).flatten() {
            return Ok(key);
        }
        if let Some(field) = ns
            .as_deref()
            .and_then(|class| self.analyze_static_field(class, name, span))
        {
            return field;
        }
        if ns.is_some() && !(is_core(ns.as_deref()) && prim_of(name).is_some()) {
            return Err(unsupported(
                format!("referência qualificada não resolvida: {name}"),
                span,
            ));
        }
        if let Some(prim) = prim_of(name) {
            // A variadic primitive stands for a multi-arity function (#233).
            if let Some(source) = crate::prim_values::variadic_value_source(prim) {
                return self.checked_math(|an| an.analyze_prim_value(source, span));
            }
            // Other primitives used as values get a synthesized callable wrapper.
            if let Some(arity) = prim_value_arity(prim) {
                return Ok(self.prim_value_lambda(prim, arity));
            }
            return Err(unsupported(
                format!("primitiva variádica `{name}` como valor ainda não é compilável; envolva em (fn [& xs] ...)"),
                span,
            ));
        }
        if let Some(class) = ns
            .is_none()
            .then(|| self.analyze_class_value(name))
            .flatten()
        {
            return Ok(class);
        }
        Err(Diagnostic::error(
            "E0101",
            self.unresolved_message("símbolo não resolvido", name),
        )
        .with_span(span)
        .with_help("locais, capturas, funções de topo (como valor) e primitivas (em chamada)"))
    }

    /// Analyzes a list form. `()` evaluates to the empty list. A keyword head
    /// becomes `get`; special forms and the supported macros dispatch to their
    /// analyzers; any other head resolves to a primitive, a direct top-level call
    /// or an indirect call.
    pub(crate) fn analyze_list(
        &mut self,
        items: &[SForm],
        span: Span,
        tail: bool,
    ) -> Result<Ast, Diagnostic> {
        let Some((head, args)) = items.split_first() else {
            // `()` is self-evaluating: it builds the empty list, as `'()` does.
            return Ok(Ast::Call {
                callee: Callee::Prim(Prim::List),
                args: Vec::new(),
            });
        };

        // `(:kw coll)` → (get coll :kw); supports namespaced keywords too.
        if let Form::Keyword(n) = head.node.strip_meta() {
            if args.len() == 1 {
                let coll = self.analyze(&args[0], false)?;
                return Ok(Ast::Call {
                    callee: Callee::Prim(Prim::Get),
                    args: vec![coll, Ast::Keyword(keyword_text(n))],
                });
            }
        }

        // A non-symbol operator is an indirect call through a callable value.
        let Form::Symbol(op) = head.node.strip_meta() else {
            let f = self.analyze(head, false)?;
            let a = self.analyze_seq(args)?;
            return Ok(Ast::CallValue {
                f: Box::new(f),
                args: a,
            });
        };
        // A qualified operator (`alias/fn`) is never a special form; resolve it
        // per-namespace (ADR-0013).
        if op.ns.is_some() && !is_core(op.ns.as_deref()) {
            return self.resolve_call(op.ns.as_deref(), &op.name, args, span);
        }
        if self.shadows_core_operator(op) {
            return self.call_named(None, &op.name, args, span);
        }
        match op.name.as_str() {
            "if" => {
                if args.len() < 2 || args.len() > 3 {
                    return Err(Diagnostic::error(
                        "E0102",
                        "if requer test, then e (opcional) else",
                    )
                    .with_span(span));
                }
                let test = self.analyze(&args[0], false)?;
                let then = self.analyze(&args[1], tail)?;
                let els = match args.get(2) {
                    Some(e) => self.analyze(e, tail)?,
                    None => Ast::Nil,
                };
                Ok(Ast::If(Box::new(test), Box::new(then), Box::new(els)))
            }
            "do" => self.analyze_body(args, span, tail),
            "let" | "let*" => self.analyze_let(args, span, tail),
            "loop" | "loop*" => self.analyze_loop(args, span, tail),
            "recur" => self.analyze_recur(args, span, tail),
            "fn" | "fn*" => self.analyze_fn(args, span),
            // INVARIANT: the expander rewrites every well-formed `letfn*`.
            "letfn*" => Err(letfn::star_error(args, span)),
            // INVARIANT: the expander rewrites every well-formed `case*`.
            "case*" => Err(case_star::error(args, span)),
            // INVARIANT: the expander rewrites every well-formed `case` (#1202).
            "case" => Err(case::error(args, span)),
            // A supported `reify` was already expanded (#462).
            "reify" => Err(unsupported(reify::unsupported_message(args), span)),
            "reify*" => Err(unsupported(reify::star_unsupported_message(args), span)),
            "deftype" | "deftype*" => Err(crate::deftypes::unsupported(&op.name, span)),
            "try" => self.analyze_try(args, span),
            "set!" if crate::compiler_control::is_flag_assignment(args) => {
                self.analyze(&args[1], tail)
            }
            "set!" if self.jvm_interop && crate::jvm_interop::field_set(args, span).is_some() => {
                let write = crate::jvm_interop::field_set(args, span).expect("field place");
                self.analyze(&write, tail)
            }
            "with-out-str" => {
                // `with-out-str` turns its body into a thunk rebound through *out*.
                let body_fn = self.make_lambda(vec![], args.to_vec(), span)?;
                Ok(Ast::Call {
                    callee: Callee::Prim(Prim::WithOutStr),
                    args: vec![body_fn],
                })
            }
            "binding" => self.analyze_binding(args, span),
            n @ ("defmethod" | "extend" | "__cljn-extend!") => self.register(n, args, span),
            "set!" => self.analyze_set_field(args, span),
            "with-open" => self.analyze_with_open(args, span),
            "with-in-str" => {
                // `with-in-str` binds *in* to a Reader over the supplied string.
                if args.is_empty() {
                    return Err(unsupported("with-in-str requer a string de entrada", span));
                }
                let s = self.analyze(&args[0], false)?;
                let reader = Ast::Call {
                    callee: Callee::Prim(Prim::StringReader),
                    args: vec![s],
                };
                let body_fn = self.make_lambda(vec![], args[1..].to_vec(), span)?;
                Ok(Ast::Call {
                    callee: Callee::Prim(Prim::WithBinding),
                    args: vec![Ast::Int(3), reader, body_fn], // 3 = *in*
                })
            }
            "__cljn-with-binding" => {
                // Internal binding form produced by desugaring: `(id value thunk)`.
                let id = self.analyze(&args[0], false)?;
                let val = self.analyze(&args[1], false)?;
                let thunk = self.analyze(&args[2], false)?;
                Ok(Ast::Call {
                    callee: Callee::Prim(Prim::WithBinding),
                    args: vec![id, val, thunk],
                })
            }
            "apply" => {
                if args.len() < 2 {
                    return Err(unsupported("apply requer função e uma coleção", span));
                }
                let f = self.analyze(&args[0], false)?;
                let coll = self.analyze(&args[args.len() - 1], false)?;
                let fixed = self.analyze_seq(&args[1..args.len() - 1])?;
                Ok(Ast::Apply {
                    f: Box::new(f),
                    fixed,
                    coll: Box::new(coll),
                })
            }
            "quote" => crate::quote::quote_operands(args, span),
            "satisfies?" => self.analyze_satisfies(args, span),
            "get-method" | "prefer-method" => match self.analyze_multi_query(&op.name, args) {
                Some(lowered) => lowered,
                None => self.resolve_call(op.ns.as_deref(), &op.name, args, span),
            },
            "instance?" => match self
                .analyze_multi_fn_instance(args)
                .or_else(|| self.analyze_instance(args, span))
            {
                Some(lowered) => lowered,
                None => self.resolve_call(op.ns.as_deref(), "instance?", args, span),
            },
            "__cljn-set-global!" => self.analyze_set_global(args, span),
            "var" => self.analyze_var(args, span),
            name if crate::reflection::REFLECTION_FORMS.contains(&name) => {
                self.analyze_reflection(name, args, span)
            }
            "def" | "defn" | "defn-" => Err(destructure::definition_error(args, span)),
            "ns-unmap" => Err(crate::primitives::unsupported(
                crate::ns_unmap::UNSUPPORTED,
                span,
            )),
            name => self.call_named(op.ns.as_deref(), name, args, span),
        }
    }

    /// Resolves a top-level reference to its mangled linker symbol (ADR-0013).
    ///
    /// Unqualified names try the current namespace, project-global protocol
    /// and record names, explicit refers, then `clojure.core`.
    /// Qualified names are mangled using the target namespace of any alias.
    pub(crate) fn resolve_top(&self, ns: Option<&str>, name: &str) -> Option<String> {
        if let Some(q) = ns {
            let target = self
                .aliases
                .get(&self.cur_ns)
                .and_then(|m| m.get(q))
                .cloned()
                .unwrap_or_else(|| q.to_string());
            let sym = mangle(&target, name);
            if self.globals.contains_key(&sym) || self.sigs.contains_key(&sym) {
                return Some(sym);
            }
            // A project-global name through a namespace; `Math/floor` is static (#1304).
            if self.sigs.contains_key(name) && !crate::interop::looks_like_class(q) {
                return Some(name.to_string());
            }
            return None;
        }
        let own = mangle(&self.cur_ns, name);
        if self.globals.contains_key(&own) || self.sigs.contains_key(&own) {
            return Some(own);
        }
        // Project-global protocol or record-constructor name.
        if self.sigs.contains_key(name) {
            return Some(name.to_string());
        }
        if let Some(sym) = self.referred(name) {
            return Some(sym);
        }
        let core = mangle("clojure.core", name);
        if self.globals.contains_key(&core) || self.sigs.contains_key(&core) {
            return Some(core);
        }
        None
    }

    /// Lowers an eligible call to a native intrinsic when it resolves to a
    /// `clojure.core` function. Locals and non-core globals keep their
    /// ordinary calls.
    ///
    /// # Errors
    ///
    /// Propagates argument analysis failures.
    fn core_intrinsic_call(
        &mut self,
        ns: Option<&str>,
        name: &str,
        args: &[SForm],
    ) -> Result<Option<Ast>, Diagnostic> {
        let Some(prim) = core_intrinsic(name, args.len()) else {
            return Ok(None);
        };
        let local = ns.is_none() && self.resolve(name).is_some();
        let core = mangle("clojure.core", name);
        let other = self.resolve_top(ns, name).is_some_and(|sym| sym != core);
        if local || other {
            return Ok(None);
        }
        let args = self.analyze_seq(args)?;
        Ok(Some(Ast::Call {
            callee: Callee::Prim(prim),
            args,
        }))
    }

    /// Resolves calls to locals, namespace bindings, or core primitives.
    /// An explicitly core-qualified primitive bypasses unqualified bindings.
    pub(crate) fn resolve_call(
        &mut self,
        ns: Option<&str>,
        name: &str,
        args: &[SForm],
        span: Span,
    ) -> Result<Ast, Diagnostic> {
        if ns.is_none() || is_core(ns) {
            if let Some(call) = self.core_intrinsic_call(ns, name, args)? {
                return Ok(call);
            }
            if let Some(ast) = ns.is_none().then(|| self.resolve(name)).flatten() {
                return Ok(Ast::CallValue {
                    f: Box::new(ast),
                    args: self.analyze_seq(args)?,
                });
            }
            if let Some(prim) = prim_of(name).filter(|_| {
                ns.is_some()
                    || self
                        .resolve_top(ns, name)
                        .is_none_or(|sym| sym == mangle("clojure.core", name))
            }) {
                if let Some(form) = self.unchecked_math_call(name, args, span) {
                    return self.analyze(&form, false);
                }
                if let Some(form) = crate::prim_values::rewritten_call_form(prim, args, span) {
                    return self.analyze(&form, false);
                }
                if let Some(call) = self.comparison_call(prim, args, span)? {
                    return Ok(call);
                }
                check_prim_arity(prim, args.len(), span)?;
                return Ok(Ast::Call {
                    callee: Callee::Prim(prim),
                    args: self.analyze_seq(args)?,
                });
            }
        }
        if let Some(sym) = self.resolve_top(ns, name) {
            if let Some(&idx) = self.globals.get(&sym) {
                // A global holding a callable value is invoked indirectly.
                let a = self.analyze_seq(args)?;
                return Ok(Ast::CallValue {
                    f: Box::new(Ast::GlobalRef(idx)),
                    args: a,
                });
            }
            if let Some(arities) = self.sigs.get(&sym) {
                if !arity_accepts(arities, args.len()) {
                    return Err(Diagnostic::error(
                        "E0103",
                        format!("aridade errada ao chamar {name}: recebeu {}", args.len()),
                    )
                    .with_span(span));
                }
                let a = self.analyze_seq(args)?;
                return Ok(Ast::Call {
                    callee: Callee::Fn(sym),
                    args: a,
                });
            }
        }
        if let Some(lowered) = self.analyze_interop(ns, name, args, span) {
            return lowered;
        }
        Err(Diagnostic::error(
            "E0101",
            self.unresolved_message("função não resolvida", name),
        )
        .with_span(span)
        .with_help("defina-a com defn, use uma primitiva, um local ou um fn"))
    }

    /// Analyzes `forms` in order, none in tail position.
    pub(crate) fn analyze_seq(&mut self, forms: &[SForm]) -> Result<Vec<Ast>, Diagnostic> {
        forms.iter().map(|f| self.analyze(f, false)).collect()
    }

    /// `let`/`let*` with simple-symbol bindings, since patterns were expanded
    /// earlier. Each init is analyzed before its name gets a fresh slot; the slots
    /// are released after the body.
    pub(crate) fn analyze_let(
        &mut self,
        args: &[SForm],
        span: Span,
        tail: bool,
    ) -> Result<Ast, Diagnostic> {
        let bindings = match args.first().map(|f| f.node.strip_meta()) {
            Some(Form::Vector(b)) => b,
            _ => {
                return Err(
                    Diagnostic::error("E0104", "let requer vetor de bindings").with_span(span)
                )
            }
        };
        if bindings.len() % 2 != 0 {
            return Err(Diagnostic::error("E0104", "let: bindings em pares").with_span(span));
        }
        let saved = self.top().locals.len();
        let saved_next = self.top().next_slot;
        let mut slots = Vec::new();
        for pair in bindings.chunks_exact(2) {
            let name = match pair[0].node.strip_meta() {
                Form::Symbol(n) if n.ns.is_none() => n.name.clone(),
                _ => return Err(destructure::binding_error("let*", &pair[0])),
            };
            let val = self.analyze(&pair[1], false)?;
            let slot = self.push_let_binding(name, &pair[0]);
            slots.push((slot, val));
        }
        let body = self.analyze_body(&args[1..], span, tail)?;
        let fr = self.top();
        fr.locals.truncate(saved);
        fr.next_slot = saved_next;
        Ok(Ast::Let {
            slots,
            body: Box::new(body),
        })
    }

    /// `loop`/`loop*` as `analyze_let`. The body is a tail context for a `recur` of
    /// the loop's arity, whatever the position of the loop itself.
    pub(crate) fn analyze_loop(
        &mut self,
        args: &[SForm],
        span: Span,
        tail: bool,
    ) -> Result<Ast, Diagnostic> {
        let bindings = match args.first().map(|f| f.node.strip_meta()) {
            Some(Form::Vector(b)) => b,
            _ => {
                return Err(
                    Diagnostic::error("E0106", "loop requer vetor de bindings").with_span(span)
                )
            }
        };
        if bindings.len() % 2 != 0 {
            return Err(Diagnostic::error("E0106", "loop: bindings em pares").with_span(span));
        }
        let saved = self.top().locals.len();
        let saved_next = self.top().next_slot;
        let mut slots = Vec::new();
        for pair in bindings.chunks_exact(2) {
            let name = match pair[0].node.strip_meta() {
                Form::Symbol(n) if n.ns.is_none() => n.name.clone(),
                _ => return Err(destructure::binding_error("loop*", &pair[0])),
            };
            let val = self.analyze(&pair[1], false)?;
            let slot = self.push_local(name);
            slots.push((slot, val));
        }
        // A loop body is a tail context for its own recur regardless of whether
        // the loop expression itself occupies an outer tail position.
        let _ = tail;
        self.top().recur_arity.push(slots.len());
        let body = self.analyze_body(&args[1..], span, true);
        self.top().recur_arity.pop();
        let body = body?;
        let fr = self.top();
        fr.locals.truncate(saved);
        fr.next_slot = saved_next;
        // Auto-transient linearization is a whole-Program post-pass because it
        // requires summaries for every top-level function (ADR-0009/ADR-0010).
        Ok(Ast::Loop {
            slots,
            body: Box::new(body),
        })
    }

    /// `recur`: E0107 outside a loop or fn, E0108 outside tail position and E0109
    /// for an arity mismatch.
    pub(crate) fn analyze_recur(
        &mut self,
        args: &[SForm],
        span: Span,
        tail: bool,
    ) -> Result<Ast, Diagnostic> {
        let Some(&arity) = self.top().recur_arity.last() else {
            return Err(Diagnostic::error("E0107", "recur fora de loop/fn").with_span(span));
        };
        if !tail {
            return Err(
                Diagnostic::error("E0108", "recur não está em posição de cauda")
                    .with_span(span)
                    .with_help("recur só pode ser a última expressão de uma fn ou loop"),
            );
        }
        if args.len() != arity {
            return Err(Diagnostic::error(
                "E0109",
                format!("recur: esperava {arity} argumentos, recebeu {}", args.len()),
            )
            .with_span(span));
        }
        Ok(Ast::Recur(self.analyze_seq(args)?))
    }

    /// Analyzes function arities in a dedicated lexical frame.
    ///
    /// Returns methods, maximum slot count, and captures. All arities of a
    /// lambda share one capture layout.
    pub(crate) fn analyze_methods(
        &mut self,
        decls: &[MethodDecl],
        is_lambda: bool,
        span: Span,
    ) -> Result<(Vec<FnMethod>, u32, Vec<Ast>), Diagnostic> {
        self.analyze_methods_in_frame(decls, Frame::new(is_lambda), span)
    }

    /// Analyzes arities with the capture policy selected by the caller.
    fn analyze_methods_in_frame(
        &mut self,
        decls: &[MethodDecl],
        frame: Frame,
        span: Span,
    ) -> Result<(Vec<FnMethod>, u32, Vec<Ast>), Diagnostic> {
        self.frames.push(frame);
        let mut methods = Vec::new();
        let mut variadic_seen = false;
        for (params, rest, body_forms) in decls {
            if rest.is_some() {
                if variadic_seen {
                    self.frames.pop();
                    return Err(unsupported(
                        "fn: só uma aridade variádica é permitida",
                        span,
                    ));
                }
                variadic_seen = true;
            }
            // Each arity has its own slots but reuses the function's frame region.
            self.top().locals.clear();
            self.top().next_slot = 0;
            for p in params {
                self.push_local(p.clone());
            }
            if let Some(r) = rest {
                self.push_local(r.clone());
            }
            let arity = params.len() + rest.is_some() as usize;
            self.top().recur_arity.push(arity);
            let body = self.analyze_body(body_forms, span, true);
            self.top().recur_arity.pop();
            match body {
                Ok(body) => methods.push(FnMethod {
                    params: params.clone(),
                    rest: rest.clone(),
                    body,
                    optimization: MethodOptimization::default(),
                }),
                Err(d) => {
                    self.frames.pop();
                    return Err(d);
                }
            }
        }
        let fr = self.frames.pop().unwrap();
        Ok((methods, fr.max_slots, fr.captures))
    }

    /// Creates a single fixed-arity lambda and its explicit capture expression.
    ///
    /// A synthesized thunk preserves writable field bindings from its caller.
    pub(crate) fn make_lambda(
        &mut self,
        params: Vec<String>,
        body: Vec<SForm>,
        span: Span,
    ) -> Result<Ast, Diagnostic> {
        let arity = params.len();
        let decls = vec![(params, None, body)];
        let mut frame = Frame::new(true);
        frame.capture_field_cells = true;
        let (methods, lc, captures) = self.analyze_methods_in_frame(&decls, frame, span)?;
        let name = format!("__lambda_{}", self.lam);
        self.lam += 1;
        self.functions.push(Function {
            name: name.clone(),
            methods,
            local_count: lc,
            is_lambda: true,
            dispatch: Dispatch::None,
        });
        Ok(Ast::MakeFn {
            lambda: name,
            arity,
            captures,
        })
    }

    /// Lowers `try`, its `catch` clauses, and optional `finally` into thunks.
    ///
    /// Body, handler, and cleanup become capture-aware lambdas passed to
    /// [`Prim::Try`]. The clauses become one handler that selects by host class
    /// and rethrows when none matches (see [`catch_handler`]).
    pub(crate) fn analyze_try(&mut self, args: &[SForm], span: Span) -> Result<Ast, Diagnostic> {
        let parts = split_try(args, span)?;
        let java = |class: &str| self.java_class_name(class);
        let bridge = self
            .jvm_interop
            .then_some(&java as crate::interop::JavaNamer<'_>);
        let handler = catch_handler(
            &parts.catches,
            span,
            &|class| self.host_class(class),
            bridge,
        )?;
        let body_fn = self.make_lambda(vec![], parts.body, span)?;
        let catch_fn = match handler {
            Some((bind, forms)) => self.make_lambda(vec![bind], forms, span)?,
            None => Ast::Nil,
        };
        let finally_fn = match parts.finally {
            Some(forms) => self.make_lambda(vec![], forms, span)?,
            None => Ast::Nil,
        };
        Ok(Ast::Call {
            callee: Callee::Prim(Prim::Try),
            args: vec![body_fn, catch_fn, finally_fn],
        })
    }

    /// Lowers `with-open` to nested bindings and `try/finally` cleanup.
    ///
    /// Resources close in reverse acquisition order, including exceptional exit.
    pub(crate) fn analyze_with_open(
        &mut self,
        args: &[SForm],
        span: Span,
    ) -> Result<Ast, Diagnostic> {
        let first = args
            .first()
            .ok_or_else(|| unsupported("with-open requer vetor de bindings", span))?;
        let Form::Vector(binds) = first.node.strip_meta() else {
            return Err(unsupported("with-open requer vetor de bindings", span));
        };
        if binds.len() % 2 != 0 {
            return Err(unsupported("with-open: bindings em pares", span));
        }
        let mut pairs: Vec<(SForm, SForm)> = Vec::new();
        let mut i = 0;
        while i < binds.len() {
            let nf = &binds[i];
            if !matches!(nf.node.strip_meta(), Form::Symbol(_)) {
                return Err(unsupported("with-open: alvo deve ser um símbolo", nf.span));
            }
            pairs.push((nf.clone(), binds[i + 1].clone()));
            i += 2;
        }
        let sf = |f: Form| SForm::new(f, span);
        let cleanup = "__cljn-with-open-close";
        let closer = if self.sigs.contains_key(&mangle("clojure.core", cleanup)) {
            Form::Symbol(clojure_syntax::Name::qualified("clojure.core", cleanup))
        } else {
            Form::sym("close")
        };
        let mut acc: Vec<SForm> = args[1..].to_vec();
        for (name, res) in pairs.into_iter().rev() {
            let close_call = sf(Form::List(vec![sf(closer.clone()), name.clone()]));
            let finally = sf(Form::List(vec![sf(Form::sym("finally")), close_call]));
            let mut try_items = vec![sf(Form::sym("try"))];
            try_items.extend(acc);
            try_items.push(finally);
            let let_form = sf(Form::List(vec![
                sf(Form::sym("let*")),
                sf(Form::Vector(vec![name, res])),
                sf(Form::List(try_items)),
            ]));
            acc = vec![let_form];
        }
        match acc.len() {
            0 => Ok(Ast::Nil),
            1 => self.analyze(&acc[0], false),
            _ => self.analyze_body(&acc, span, false),
        }
    }

    /// Analyzes named, anonymous, single-, or multi-arity function syntax.
    ///
    /// The result is a generated lambda function plus [`Ast::MakeFn`] containing
    /// capture expressions evaluated in the enclosing frame.
    pub(crate) fn analyze_fn(&mut self, args: &[SForm], span: Span) -> Result<Ast, Diagnostic> {
        let mut idx = 0;
        if matches!(
            args.first().map(|f| f.node.strip_meta()),
            Some(Form::Symbol(_))
        ) {
            idx = 1; // Optional name; self-reference is not currently modeled.
        }
        let decls = parse_methods(&args[idx..])
            .ok_or_else(|| destructure::fn_form_error(&args[idx..], span))?;
        let (methods, lc, captures) = self.analyze_methods(&decls, true, span)?;
        let name = format!("__lambda_{}", self.lam);
        self.lam += 1;
        let arity = methods[0].params.len();
        self.functions.push(Function {
            name: name.clone(),
            methods,
            local_count: lc,
            is_lambda: true,
            dispatch: Dispatch::None,
        });
        Ok(Ast::MakeFn {
            lambda: name,
            arity,
            captures,
        })
    }
}

// ===== Automatic loop transients (ADR-0009 and ADR-0010) =================
//
// A loop slot initialized by a fresh vector may become transient when every use
// is linear: rooted conj/assoc updates, recognized reads, transfer through the
// same recur slot, or escape as the final result. Capturing, storing, aliasing,
// rebinding to another slot, or passing to an unknown function rejects the
// candidate. Accepted exits are frozen with persistent!.
//
// INVARIANT: the analysis is conservative. Any unrecognized use keeps the
// original persistent representation, so the transformation changes only
// internal cost, never source semantics.
