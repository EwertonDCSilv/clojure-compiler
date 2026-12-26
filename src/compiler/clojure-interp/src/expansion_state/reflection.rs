//! Forms that let a build-time macro inspect the build session (#874, #1071,
//! #1073, #1227): `resolve`, `ns-aliases`, `ns-resolve`, `eval`,
//! `macroexpand-1`, `macroexpand`, `instance?` and `class?`, `require`
//! (#1233), which records aliases and referrals, `alias` (#1193), and
//! `alter-var-root`, `find-ns`, `the-ns` and `requiring-resolve` (#1194).
//!
//! On the JVM these are functions. The interpreter dispatches them as special
//! forms, because they read the interpreter's globals and bootstrap macros,
//! which a Rust native cannot reach; they therefore work only in operator
//! position. Their limits:
//!
//! - `eval` evaluates a data form in the session's global environment, without
//!   the namespace's user macros; compiled programs have no `eval` (#539);
//! - `macroexpand-1` and `macroexpand` expand the user macros the embedder
//!   registered with [`Interp::define_macro`] (#1114), by simple name, alias
//!   or full namespace, and the interpreter's bootstrap macros, whose
//!   expansion can differ from the JVM's (`defn`, `if-not`, `cond`); any other
//!   form returns unchanged;
//! - `ns-resolve`, `resolve` and `requiring-resolve` return the Var the
//!   symbol names ([`crate::vars`]), an unbound Var for a function only the
//!   compiled core defines ([`Interp::declare_compiled_core`]), or nil;
//!   `find-ns` returns a namespace object, or nil for an unknown namespace;
//! - `ns-aliases` returns the `:require ... :as` aliases of the namespace being
//!   expanded, whatever namespace it is given, as a map from alias symbol to
//!   namespace symbol, sorted by alias; namespaces are symbols here, so
//!   `ns-name` of a value returns it;
//! - `require` records the `:as` alias and the `:refer` names of each
//!   evaluated libspec, as an `ns` form's `:require` clause does (see
//!   [`Interp::sf_require`]);
//! - `instance?` and `class?` take a class name written as a symbol, from the
//!   classes in [`classes`], because the interpreter has no class values.

use crate::{form_to_value, Control, EvalError, Interp, E};
use clojure_expand::class_values::qualified_class;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use clojure_value::{NativeFn, Scope, Value};
use std::collections::HashSet;
use std::rc::Rc;

/// The interface whose instances the compiled core's
/// `__cljn-closeable-instance?` tells, as compiled `instance?` calls it
/// (`clojure_expand::class_values::type_predicate`, #1363).
const CLOSEABLE: &str = "java.io.Closeable";

/// `(__cljn-closeable-instance? value)`, the compiled core's test of
/// `instance? java.io.Closeable`, which knows the native streams, the
/// stream views and deftypes with a Closeable method.
fn closeable_test(value: &SForm, span: Span) -> SForm {
    let predicate = Spanned::new(
        Form::Symbol(Name::simple("__cljn-closeable-instance?")),
        span,
    );
    Spanned::new(Form::List(vec![predicate, value.clone()]), span)
}

#[path = "classes.rs"]
mod classes;
pub(crate) use classes::class_name;

/// The names this module dispatches, unqualified or as `clojure.core/...`.
const REFLECTIVE: [&str; 22] = [
    "resolve",
    "alter-meta!",
    "binding",
    "with-bindings",
    "with-bindings*",
    "with-local-vars",
    "push-thread-bindings",
    "pop-thread-bindings",
    "var-set",
    "require",
    "alias",
    "alter-var-root",
    "find-ns",
    "the-ns",
    "requiring-resolve",
    "ns-aliases",
    "ns-resolve",
    "eval",
    "macroexpand-1",
    "macroexpand",
    "instance?",
    "class?",
];

/// The name of namespace designator `value`: a symbol or a namespace object.
fn namespace_name(value: &Value) -> Option<String> {
    match value.unmeta() {
        Value::Symbol(sym) => Some(sym.name.clone()),
        Value::Namespace(ns) => Some(ns.name.to_string()),
        _ => None,
    }
}

/// Whether `name` is one of the reflective forms of this module.
pub(crate) fn reflective(name: &str) -> bool {
    REFLECTIVE.contains(&name)
}

/// Installs the type tests of the protocol helpers (#1224):
/// `(__instance-of? type-name x)`, `(__class-name x)` and
/// `(__class-depth type-name)`, and `class` and `type` (#1267). They see
/// the metadata of their argument, so a record is of its record class.
pub(super) fn install_type_natives(it: &mut Interp) {
    let instance_of = |args: &[Value]| match args {
        [Value::Str(type_name), value] => {
            Ok(Value::Bool(classes::extension_applies(type_name, value)))
        }
        _ => Err("__instance-of? requer o nome do tipo e um valor".to_string()),
    };
    let class_name = |args: &[Value]| match args {
        [value] => Ok(Value::str(classes::class_name(value))),
        _ => Err("__class-name requer 1 argumento".to_string()),
    };
    it.define(
        "__instance-of?",
        Value::Native(NativeFn::keeping_meta("__instance-of?", instance_of)),
    );
    it.define(
        "__class-name",
        Value::Native(NativeFn::keeping_meta("__class-name", class_name)),
    );
    let one = |name: &'static str, f: fn(&Value) -> Value| {
        let call = move |args: &[Value]| match args {
            [value] => Ok(f(value)),
            _ => Err(format!("{name} requer 1 argumento")),
        };
        Value::Native(NativeFn::keeping_meta(name, call))
    };
    it.define("class", one("class", classes::class_value));
    // `(__cljn-class-isa? child ancestor)` of the compiled core's `isa?`.
    let class_isa = |args: &[Value]| match args {
        [Value::Symbol(child), Value::Symbol(ancestor)] => Ok(Value::Bool(classes::class_isa(
            &child.to_string(),
            &ancestor.to_string(),
        ))),
        [_, _] => Ok(Value::Bool(false)),
        _ => Err("__cljn-class-isa? requer 2 argumentos".to_string()),
    };
    it.define(
        "__cljn-class-isa?",
        Value::Native(NativeFn::new("__cljn-class-isa?", class_isa)),
    );
    it.define("type", one("type", classes::type_value));
    let class_depth = |args: &[Value]| match args {
        [Value::Str(type_name)] => Ok(Value::Int(classes::extension_depth(type_name) as i64)),
        _ => Err("__class-depth requer o nome do tipo".to_string()),
    };
    it.define(
        "__class-depth",
        Value::Native(NativeFn::new("__class-depth", class_depth)),
    );
}

impl Interp {
    /// `(ns-aliases ns)`: the current namespace's require aliases, alias
    /// symbol to namespace symbol, sorted by alias. `ns` is evaluated and
    /// otherwise ignored: macros pass `*ns*`, the namespace being expanded.
    fn ns_aliases(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        self.eval(one_arg("ns-aliases", args, span)?, env)?;
        let mut aliases: Vec<(&String, &String)> = self.aliases.iter().collect();
        aliases.sort();
        let entries = aliases
            .into_iter()
            .map(|(alias, ns)| {
                let symbol = |name: &str| Value::symbol(Name::simple(name.to_string()));
                (symbol(alias), symbol(ns))
            })
            .collect();
        Ok(Value::Map(clojure_value::PMap::from_pairs(entries)))
    }

    /// Evaluates the reflective form `name` with its unevaluated `args`.
    ///
    /// # Errors
    ///
    /// Returns an arity or argument-type error, an unknown class, or the
    /// failure of an evaluated argument or form.
    pub(crate) fn reflect(
        &mut self,
        name: &str,
        args: &[SForm],
        env: &Option<Rc<Scope>>,
        span: Span,
    ) -> E {
        match name {
            "resolve" => self.sf_resolve(args, env, span),
            "alter-meta!" => self.sf_alter_meta(args, env, span),
            "binding" => self.sf_binding(args, env, span),
            "with-bindings" => self.sf_with_bindings(args, env, span),
            "with-bindings*" => self.sf_with_bindings_call(args, env, span),
            "with-local-vars" => self.sf_with_local_vars(args, env, span),
            "push-thread-bindings" | "pop-thread-bindings" => {
                self.sf_thread_bindings(name, args, env, span)
            }
            "var-set" => self.sf_var_set(args, env, span),
            "require" => self.sf_require(args, env, span),
            "alias" => self.sf_alias(args, env, span),
            "alter-var-root" => self.sf_alter_var_root(args, env, span),
            "find-ns" | "the-ns" => self.sf_find_ns(name, args, env, span),
            "requiring-resolve" => self.sf_requiring_resolve(args, env, span),
            "ns-aliases" => self.ns_aliases(args, env, span),
            "ns-resolve" => self.ns_resolve(args, env, span),
            "eval" => {
                let form = self.data_form(one_arg(name, args, span)?, env, span)?;
                self.as_top_level(|it| it.eval(&form, &None))
            }
            "macroexpand-1" => {
                self.macroexpand(Expansion::Once, one_arg(name, args, span)?, env, span)
            }
            "macroexpand" => {
                self.macroexpand(Expansion::Fully, one_arg(name, args, span)?, env, span)
            }
            "instance?" => self.instance(args, env, span),
            _ => self.class_p(one_arg(name, args, span)?, env),
        }
    }

    /// `(macroexpand-1 form)`, or `(macroexpand form)` for
    /// [`Expansion::Fully`]: the expansion of the evaluated `arg`, or that
    /// value itself, `identical?` to it, when its head names no macro, as
    /// tools.macro and algo.monads detect the fixed point (#1265).
    fn macroexpand(
        &mut self,
        steps: Expansion,
        arg: &SForm,
        env: &Option<Rc<Scope>>,
        span: Span,
    ) -> E {
        let value = self.eval(arg, env)?;
        let data = self.form_of(&value, span)?;
        let Some(mut form) = self.expand_once(&data, span)? else {
            return Ok(value);
        };
        if steps == Expansion::Fully {
            while let Some(expanded) = self.expand_once(&form, span)? {
                form = expanded;
            }
        }
        Ok(form_to_value(&form))
    }

    /// `(ns-resolve ns sym)`: the Var `sym` names in namespace `ns`, a symbol
    /// or a namespace object, or nil (see [`crate::vars`]). With an
    /// environment, `(ns-resolve ns env sym)` is nil when map `env` holds
    /// `sym`, as on the JVM (#1300).
    ///
    /// # Errors
    ///
    /// Returns an arity error, an error for arguments of other types, or the
    /// failure of an argument.
    fn ns_resolve(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let (ns, locals, sym) = match args {
            [ns, sym] => (ns, None, sym),
            [ns, locals, sym] => (ns, Some(locals), sym),
            _ => return Err(EvalError::at("ns-resolve requer namespace e símbolo", span).into()),
        };
        let ns = self.eval(ns, env)?;
        let locals = locals.map(|form| self.eval(form, env)).transpose()?;
        let sym = self.eval(sym, env)?;
        if locals.is_some_and(|locals| crate::primitives::contains(&locals, &sym)) {
            return Ok(Value::Nil);
        }
        let (Some(ns), Value::Symbol(sym)) = (namespace_name(&ns), sym.unmeta()) else {
            return Err(EvalError::at("ns-resolve requer dois símbolos", span).into());
        };
        Ok(self.resolve_var_in(&ns, sym).map_or(Value::Nil, Value::Var))
    }

    /// `(find-ns sym)`: the namespace object `sym` names, or nil when the
    /// namespace is unknown; `(the-ns x)` throws instead of returning nil,
    /// and also accepts a namespace object.
    ///
    /// # Errors
    ///
    /// Returns an arity or argument-type error, the failure of the argument,
    /// or, for `the-ns`, the JVM's `No namespace: x found`.
    fn sf_find_ns(&mut self, name: &str, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let value = self.eval(one_arg(name, args, span)?, env)?;
        let found = match (name, value.unmeta()) {
            ("the-ns", Value::Namespace(ns)) => Some(Rc::clone(ns)),
            (_, Value::Symbol(sym)) => self.find_namespace(&sym.name),
            _ => return Err(EvalError::at(format!("{name} requer um símbolo"), span).into()),
        };
        match (found, name) {
            (Some(ns), _) => Ok(Value::Namespace(ns)),
            (None, "the-ns") => Err(EvalError::at(
                format!("No namespace: {} found", clojure_value::pr_str(&value)),
                span,
            )
            .into()),
            (None, _) => Ok(Value::Nil),
        }
    }

    /// `(requiring-resolve sym)`: requires the namespace of the qualified
    /// `sym`, then returns the Var it names, or nil.
    ///
    /// # Errors
    ///
    /// Fails for a symbol without namespace, and with the failure of loading
    /// the namespace.
    fn sf_requiring_resolve(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let value = self.eval(one_arg("requiring-resolve", args, span)?, env)?;
        let Value::Symbol(sym) = value.unmeta() else {
            return Err(EvalError::at("requiring-resolve requer um símbolo", span).into());
        };
        let Some(ns) = sym.ns.clone() else {
            let message = format!("Not a qualified symbol: {sym}");
            return Err(EvalError::at(message, span).into());
        };
        let spec = clojure_expand::namespace_decl::Libspec {
            lib: ns,
            clause: clojure_expand::namespace_decl::Clause::Require,
            aliases: Vec::new(),
            refers: Default::default(),
        };
        self.load_libs(std::slice::from_ref(&spec))?;
        Ok(self.resolve_var(sym).map_or(Value::Nil, Value::Var))
    }

    /// Declares the functions the compiled core defines (#874). The build
    /// interpreter does not define every one, such as `hash-unordered-coll`,
    /// but the program being compiled can call them, so `resolve` and
    /// `ns-resolve` must find them, as `compile-if` macros test.
    pub fn declare_compiled_core(&mut self, names: impl Into<Rc<HashSet<String>>>) {
        self.compiled_core = names.into();
    }

    /// The form that evaluating `arg` produces as data.
    fn data_form(
        &mut self,
        arg: &SForm,
        env: &Option<Rc<Scope>>,
        span: Span,
    ) -> Result<SForm, Control> {
        let value = self.eval(arg, env)?;
        self.form_of(&value, span)
    }

    /// Registers `function`, a macro taking `&form`, `&env` and its argument
    /// forms, under `key`, a simple name or `ns/name`, so `macroexpand` and
    /// `macroexpand-1` expand calls whose head names it (#1114).
    pub fn define_macro(&mut self, key: impl Into<String>, function: Value) {
        self.user_macros.insert(key.into(), function);
    }

    /// The user macro `head` names: by its qualifier, resolved through the
    /// current aliases; unqualified, the one of the code namespace, then one
    /// the current `ns` form refers, then any by its simple name, except a
    /// name of a core macro or of a head the interpreter evaluates, which
    /// another namespace's macro does not capture (#1307, #1349).
    pub(crate) fn user_macro(&self, head: &Name) -> Option<Value> {
        let found = match head.ns.as_deref() {
            Some(qualifier) => {
                let ns = self
                    .aliases
                    .get(qualifier)
                    .map_or(qualifier, String::as_str);
                self.user_macros.get(&format!("{ns}/{}", head.name))
            }
            None => self
                .user_macros
                .get(&format!("{}/{}", self.code_ns(), head.name))
                .or_else(|| {
                    self.referrals
                        .targets(&head.name)
                        .find_map(|target| self.user_macros.get(&target))
                })
                .or_else(|| {
                    let name = head.name.as_str();
                    // A head the interpreter evaluates itself, such as `fn`,
                    // is not captured either (#1349).
                    let core = self.macros.contains(name)
                        || clojure_expand::macros::CORE_MACROS.contains(&name)
                        || self.support(name) == crate::inventory::Support::Head;
                    (!core).then(|| self.user_macros.get(&head.name))?
                }),
        };
        found.cloned()
    }

    /// One expansion of the user macro call `form` with `macro_fn`, which
    /// receives `&form`, `env` as `&env` and the argument forms as data.
    pub(crate) fn expand_user(
        &mut self,
        macro_fn: &Value,
        form: &SForm,
        env: Value,
        span: Span,
    ) -> Result<SForm, Control> {
        let Form::List(items) = form.node.strip_meta() else {
            return Ok(form.clone());
        };
        let mut args = vec![form_to_value(form), env];
        args.extend(items[1..].iter().map(form_to_value));
        let value = self.invoke(macro_fn, args, Some(span))?;
        self.form_of(&value, span)
    }

    /// One expansion of `form` when it calls a user macro or a bootstrap
    /// macro, the user's first, else `None`. A special form, such as
    /// `case*` or `letfn*`, has no expansion, although the interpreter
    /// evaluates it through the shared lowering (#1251).
    pub(crate) fn expand_once(
        &mut self,
        form: &SForm,
        span: Span,
    ) -> Result<Option<SForm>, Control> {
        let Form::List(items) = form.node.strip_meta() else {
            return Ok(None);
        };
        let Some(Form::Symbol(head)) = items.first().map(|head| head.node.strip_meta()) else {
            return Ok(None);
        };
        if let Some(macro_fn) = self.user_macro(head) {
            return self
                .expand_user(&macro_fn, form, Value::Nil, span)
                .map(Some);
        }
        let Some(builtin) = clojure_expand::builtin_name(head) else {
            return Ok(None);
        };
        if clojure_expand::SpecialForm::named(builtin).is_some() {
            return Ok(None);
        }
        let name = builtin.to_owned();
        if let Some(expanded) = self.expand_destructuring(&name, &items[1..], span)? {
            return Ok(Some(expanded));
        }
        if let Some(star) = star_form(&name, items, span) {
            return Ok(Some(star));
        }
        if !self.macros.contains(name.as_str()) {
            return Ok(None);
        }
        self.expand_macro(&name, &items[1..], span).map(Some)
    }

    /// `(instance? Class x)`: whether `x` is an instance of the named class,
    /// or of the class value of a local or an expression (#1267).
    fn instance(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let [class, value] = args else {
            return Err(EvalError::at("instance? requer classe e valor", span).into());
        };
        let class = self.class_operand(class, env, span)?;
        // A short name an `:import` names stands for its class (#1247).
        let class = self
            .imported_class(&class)
            .map(str::to_owned)
            .or_else(|| self.local_interface_class(&class, span))
            .unwrap_or(class);
        if class == CLOSEABLE {
            return self.eval(&closeable_test(value, span), env);
        }
        let value = self.eval(value, env)?;
        // A record or type a namespace declares is a class too (#1267).
        crate::reified::instance(&value, &class)
            .or_else(|| classes::instance(&class, &value))
            .or_else(|| crate::reified::implements_protocol(&value, &class).then_some(true))
            .or_else(|| self.protocol_instance(&classes::class_name(&value), &class))
            .or_else(|| (class == "clojure.lang.IType").then(|| self.is_type_instance(&value)))
            .or_else(|| self.declares_class(&class).then_some(false))
            .map(Value::Bool)
            .ok_or_else(|| {
                EvalError::at(
                    format!("instance?: classe desconhecida no bootstrap: {class}"),
                    span,
                )
                .into()
            })
    }

    /// The class name `instance?` tests for operand `class`: the symbol as
    /// written, or the class value a local of that name or another form
    /// evaluates to.
    fn class_operand(
        &mut self,
        class: &SForm,
        env: &Option<Rc<Scope>>,
        span: Span,
    ) -> Result<String, Control> {
        if let Form::Symbol(name) = class.node.strip_meta() {
            let local = name.ns.is_none()
                && env
                    .as_ref()
                    .is_some_and(|scope| scope.lookup(&name.name).is_some());
            if !local {
                return Ok(name.to_string());
            }
        }
        match self.eval(class, env)?.unmeta() {
            Value::Symbol(name) => Ok(name.to_string()),
            _ => Err(EvalError::at("instance? requer o nome de uma classe", span).into()),
        }
    }

    /// `(class? x)`: true for a known class name written as a symbol, and
    /// for a value that is a class value: the name symbol of a known class
    /// or of a record or type of the code's namespace, as `resolve` and
    /// `class` return it (#1258). As in compiled code, a quoted class name
    /// counts too, unlike the JVM.
    fn class_p(&mut self, arg: &SForm, env: &Option<Rc<Scope>>) -> E {
        if let Form::Symbol(name) = arg.node.strip_meta() {
            if classes::known(&name.to_string()) {
                return Ok(Value::Bool(true));
            }
        }
        let value = self.eval(arg, env)?;
        let class = match value.unmeta() {
            // Class values are fully qualified, so `'Long` is not one.
            Value::Symbol(name) if name.ns.is_none() && name.name.contains('.') => {
                classes::known(&name.name) || self.declares_class(&name.name)
            }
            _ => false,
        };
        Ok(Value::Bool(class))
    }

    /// The class value the unqualified `name` denotes for `resolve`, the
    /// qualified name symbol compiled code uses
    /// ([`clojure_expand::class_values`]): a record or type of the current
    /// namespace or one of its `:import`s, as `(ns-resolve *ns* name)` finds
    /// it, else a known class, else the fully qualified name of a record or
    /// type any namespace declares (#1354); `None` for any other name (#1258,
    /// #1259).
    pub(crate) fn class_named(&self, name: &Name) -> Option<Value> {
        if name.ns.is_some() {
            return None;
        }
        let imported = self.referrals.imports.get(&name.name);
        let full = match imported {
            Some(full) => full.clone(),
            None if classes::known(&name.name) => qualified_class(&name.name),
            None if self.declares_class(&name.name) => name.name.clone(),
            None => return None,
        };
        Some(Value::symbol(Name::simple(&full)))
    }

    /// Whether `class`, a fully qualified name, is a record or type that a
    /// namespace declares or a class it imports: a class exists whichever
    /// namespace asks.
    fn declares_class(&self, class: &str) -> bool {
        self.all_referrals()
            .any(|referrals| referrals.imports.values().any(|full| full == class))
    }

    /// Whether `value` is an instance of a `deftype` a namespace declares,
    /// so a `clojure.lang.IType`; a record is a map, not such an instance.
    fn is_type_instance(&self, value: &Value) -> bool {
        matches!(value, Value::Host(object) if self.declares_class(&object.class))
    }
}

/// How far `macroexpand-1` and `macroexpand` expand a form.
#[derive(Clone, Copy, PartialEq)]
enum Expansion {
    /// One step, as `macroexpand-1`.
    Once,
    /// Until the head names no macro, as `macroexpand`.
    Fully,
}

/// The single argument of reflective form `name`.
fn one_arg<'a>(name: &str, args: &'a [SForm], span: Span) -> Result<&'a SForm, Control> {
    match args {
        [arg] => Ok(arg),
        _ => Err(EvalError::at(format!("{name} requer 1 argumento"), span).into()),
    }
}

/// `(let* ...)`, `(loop* ...)` or `(fn* ...)` for a `let`, `loop` or `fn`
/// that binds only simple symbols, as the JVM's macros expand them; `None`
/// for other names. A single-arity `fn` gets its arity wrapped in a list.
fn star_form(name: &str, items: &[SForm], span: Span) -> Option<SForm> {
    let star = match name {
        "let" => "let*",
        "loop" => "loop*",
        "fn" => "fn*",
        _ => return None,
    };
    let mut expanded = vec![Spanned::new(Form::sym(star), span)];
    let operands = &items[1..];
    if name != "fn" {
        expanded.extend(operands.iter().cloned());
        return Some(Spanned::new(Form::List(expanded), span));
    }
    let named = matches!(
        operands.first().map(|f| f.node.strip_meta()),
        Some(Form::Symbol(_))
    );
    let (fn_name, arities) = operands.split_at(usize::from(named));
    expanded.extend(fn_name.iter().cloned());
    match arities.first().map(|f| f.node.strip_meta()) {
        Some(Form::Vector(_)) => expanded.push(Spanned::new(Form::List(arities.to_vec()), span)),
        _ => expanded.extend(arities.iter().cloned()),
    }
    Some(Spanned::new(Form::List(expanded), span))
}

#[cfg(test)]
#[path = "../../tests/unit/reflection/mod.rs"]
mod tests;
