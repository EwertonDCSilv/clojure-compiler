//! Forms that let a build-time macro inspect the build session (#874, #1071,
//! #1073, #1227): `resolve`, `ns-aliases`, `ns-resolve`, `eval`,
//! `macroexpand-1`, `macroexpand`, `instance?` and `class?`, and `require`
//! (#1233), which records aliases and referrals.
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
//! - `ns-resolve` and `resolve` return the global's value, since the bootstrap
//!   has no Var objects, the qualified symbol of a function only the compiled
//!   core defines ([`Interp::declare_compiled_core`]), or nil;
//! - `ns-aliases` returns the `:require ... :as` aliases of the namespace being
//!   expanded, whatever namespace it is given, as a map from alias symbol to
//!   namespace symbol, sorted by alias; namespaces are symbols here, so
//!   `ns-name` of a value returns it;
//! - `require` records the `:as` alias and the `:refer` names of each
//!   evaluated libspec, as an `ns` form's `:require` clause does (see
//!   [`Interp::sf_require`]);
//! - `instance?` and `class?` take a class name written as a symbol, from the
//!   classes in [`classes`], because the interpreter has no class values.

use crate::{form_to_value, value_to_form, Control, EvalError, Interp, E};
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use clojure_value::{NativeFn, Scope, Value};
use std::collections::HashSet;
use std::rc::Rc;

#[path = "classes.rs"]
mod classes;

/// The names this module dispatches, unqualified or as `clojure.core/...`.
const REFLECTIVE: [&str; 10] = [
    "resolve",
    "require",
    "alias",
    "ns-aliases",
    "ns-resolve",
    "eval",
    "macroexpand-1",
    "macroexpand",
    "instance?",
    "class?",
];

/// Whether `name` is one of the reflective forms of this module.
pub(crate) fn reflective(name: &str) -> bool {
    REFLECTIVE.contains(&name)
}

/// Installs the type tests of the protocol helpers (#1224):
/// `(__instance-of? type-name x)`, `(__class-name x)` and
/// `(__class-depth type-name)`.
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
        Value::Native(NativeFn::new("__instance-of?", instance_of)),
    );
    it.define(
        "__class-name",
        Value::Native(NativeFn::new("__class-name", class_name)),
    );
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
        Ok(Value::Map(Rc::new(entries)))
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
            "require" => self.sf_require(args, env, span),
            "alias" => self.sf_alias(args, env, span),
            "ns-aliases" => self.ns_aliases(args, env, span),
            "ns-resolve" => self.ns_resolve(args, env, span),
            "eval" => {
                let form = self.data_form(one_arg(name, args, span)?, env, span)?;
                self.eval(&form, &None)
            }
            "macroexpand-1" => {
                let form = self.data_form(one_arg(name, args, span)?, env, span)?;
                Ok(form_to_value(
                    &self.expand_once(&form, span)?.unwrap_or(form),
                ))
            }
            "macroexpand" => {
                let mut form = self.data_form(one_arg(name, args, span)?, env, span)?;
                while let Some(expanded) = self.expand_once(&form, span)? {
                    form = expanded;
                }
                Ok(form_to_value(&form))
            }
            "instance?" => self.instance(args, env, span),
            _ => self.class_p(one_arg(name, args, span)?, env),
        }
    }

    /// `(ns-resolve ns sym)`: the global `sym` names in namespace `ns`, a
    /// symbol as `*ns*` is here, else its unqualified global, else nil.
    fn ns_resolve(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let [ns, sym] = args else {
            return Err(EvalError::at("ns-resolve requer namespace e símbolo", span).into());
        };
        let (Value::Symbol(ns), Value::Symbol(sym)) = (
            self.eval(ns, env)?.unmeta().clone(),
            self.eval(sym, env)?.unmeta().clone(),
        ) else {
            return Err(EvalError::at("ns-resolve requer dois símbolos", span).into());
        };
        let found = match sym.ns {
            Some(_) => self.qualified_global(&sym),
            None => self
                .globals
                .get(&format!("{}/{}", ns.name, sym.name))
                .or_else(|| self.globals.get(&sym.name)),
        };
        Ok(found
            .cloned()
            .or_else(|| self.compiled_core_symbol(&sym))
            .unwrap_or(Value::Nil))
    }

    /// Declares the functions the compiled core defines (#874). The build
    /// interpreter does not define every one, such as `hash-unordered-coll`,
    /// but the program being compiled can call them, so `resolve` and
    /// `ns-resolve` must find them, as `compile-if` macros test.
    pub fn declare_compiled_core(&mut self, names: impl Into<Rc<HashSet<String>>>) {
        self.compiled_core = names.into();
    }

    /// `clojure.core/name` when `name`, unqualified or qualified by
    /// `clojure.core` or an alias of it, is a declared compiled-core function.
    /// The bootstrap has no Var objects, so the symbol stands for the Var.
    pub(crate) fn compiled_core_symbol(&self, name: &Name) -> Option<Value> {
        let in_core = match name.ns.as_deref() {
            None => true,
            Some(qualifier) => {
                self.aliases
                    .get(qualifier)
                    .map_or(qualifier, String::as_str)
                    == "clojure.core"
            }
        };
        (in_core && self.compiled_core.contains(&name.name))
            .then(|| Value::symbol(Name::qualified("clojure.core", name.name.clone())))
    }

    /// The form that evaluating `arg` produces as data.
    fn data_form(
        &mut self,
        arg: &SForm,
        env: &Option<Rc<Scope>>,
        span: Span,
    ) -> Result<SForm, Control> {
        let value = self.eval(arg, env)?;
        value_to_form(&value, span).map_err(|msg| EvalError::at(msg, span).into())
    }

    /// Registers `function`, a macro taking `&form`, `&env` and its argument
    /// forms, under `key`, a simple name or `ns/name`, so `macroexpand` and
    /// `macroexpand-1` expand calls whose head names it (#1114).
    pub fn define_macro(&mut self, key: impl Into<String>, function: Value) {
        self.user_macros.insert(key.into(), function);
    }

    /// The user macro `head` names: by its qualifier, resolved through the
    /// current aliases, or unqualified by its simple name, then through the
    /// current `ns` form's referrals.
    fn user_macro(&self, head: &Name) -> Option<Value> {
        let found = match head.ns.as_deref() {
            Some(qualifier) => {
                let ns = self
                    .aliases
                    .get(qualifier)
                    .map_or(qualifier, String::as_str);
                self.user_macros.get(&format!("{ns}/{}", head.name))
            }
            None => self.user_macros.get(&head.name).or_else(|| {
                self.referrals
                    .targets(&head.name)
                    .find_map(|target| self.user_macros.get(&target))
            }),
        };
        found.cloned()
    }

    /// One expansion of the user macro call `form` with `macro_fn`, which
    /// receives `&form`, a nil `&env` and the argument forms as data.
    fn expand_user(
        &mut self,
        macro_fn: &Value,
        form: &SForm,
        span: Span,
    ) -> Result<SForm, Control> {
        let Form::List(items) = form.node.strip_meta() else {
            return Ok(form.clone());
        };
        let mut args = vec![form_to_value(form), Value::Nil];
        args.extend(items[1..].iter().map(form_to_value));
        let value = self.invoke(macro_fn, args, Some(span))?;
        value_to_form(&value, span).map_err(|msg| EvalError::at(msg, span).into())
    }

    /// One expansion of `form` when it calls a user macro or a bootstrap
    /// macro, the user's first, else `None`.
    fn expand_once(&mut self, form: &SForm, span: Span) -> Result<Option<SForm>, Control> {
        let Form::List(items) = form.node.strip_meta() else {
            return Ok(None);
        };
        let Some(Form::Symbol(head)) = items.first().map(|head| head.node.strip_meta()) else {
            return Ok(None);
        };
        if let Some(macro_fn) = self.user_macro(head) {
            return self.expand_user(&macro_fn, form, span).map(Some);
        }
        let Some(builtin) = clojure_expand::builtin_name(head) else {
            return Ok(None);
        };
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

    /// `(instance? Class x)`: whether `x` is an instance of the named class.
    fn instance(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let [class, value] = args else {
            return Err(EvalError::at("instance? requer classe e valor", span).into());
        };
        let Form::Symbol(class) = class.node.strip_meta() else {
            return Err(EvalError::at("instance? requer o nome de uma classe", span).into());
        };
        let value = self.eval(value, env)?;
        classes::instance(&class.to_string(), value.unmeta())
            .map(Value::Bool)
            .ok_or_else(|| {
                EvalError::at(
                    format!("instance?: classe desconhecida no bootstrap: {class}"),
                    span,
                )
                .into()
            })
    }

    /// `(class? x)`: true for a known class name written as a symbol; any
    /// other argument is evaluated, and no interpreter value is a class.
    fn class_p(&mut self, arg: &SForm, env: &Option<Rc<Scope>>) -> E {
        if let Form::Symbol(name) = arg.node.strip_meta() {
            if classes::known(&name.to_string()) {
                return Ok(Value::Bool(true));
            }
        }
        self.eval(arg, env).map(|_| Value::Bool(false))
    }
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
