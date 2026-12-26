//! The macros, build-time helpers and interpreter of one namespace.
//!
//! Each namespace that defines macros owns one bootstrap [`Interp`]; its macros
//! are interpreted closures that must run in that interpreter, so they keep
//! seeing the namespace's own helpers when another namespace calls them. A
//! namespace whose functions a macro body calls gets one too (#923).
//!
//! Another namespace's interpreter calls these functions through natives that
//! [`NamespaceMacros::export_to`] installs: each native runs the function in
//! the interpreter that defined it, where its own references resolve. Data
//! definitions are shared as values instead (#1113).

use super::caller_classes::SharedCaller;
use super::definition::{defined_var, definition_body, head_is, protocol_vars};
use crate::session::BuildSession;
use clojure_interp::Interp;
use clojure_syntax::{Form, SForm};
use clojure_value::{NativeFn, Value};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// The interpreter state and macro table of one namespace.
pub(super) struct NamespaceMacros {
    /// Shared with the natives that other namespaces call it through.
    interp: Rc<RefCell<Interp>>,
    /// The build's calling namespace and its classes, declared here before
    /// a macro or forwarded function runs (#1259).
    caller: SharedCaller,
    macros: HashMap<String, Value>,
    private: HashSet<String>,
    /// Definitions evaluated so far, each with whether it is private.
    definitions: Vec<(String, bool)>,
    /// Definitions the interpreter could not evaluate, each with its reason,
    /// reported on failures.
    skipped: Vec<String>,
    /// Names this namespace defined with `defmulti` (#1091).
    multimethods: HashSet<String>,
    /// Methods evaluated here for another namespace's multimethod, which
    /// numbers their hidden globals.
    foreign_methods: usize,
    /// Macros of this namespace that stand for another namespace's macro,
    /// by name, with that namespace and macro name (#1308).
    aliases: HashMap<String, (String, String)>,
}

impl NamespaceMacros {
    /// Creates the interpreter with its bootstrap core from the build's
    /// `session`, which shares its generated names and compiled-core names.
    ///
    /// # Errors
    ///
    /// Returns the core's evaluation failure message.
    pub(super) fn new(session: &BuildSession) -> Result<Self, String> {
        Ok(Self {
            interp: Rc::new(RefCell::new(session.interpreter()?)),
            caller: session.caller(),
            macros: HashMap::new(),
            private: HashSet::new(),
            definitions: Vec::new(),
            skipped: Vec::new(),
            multimethods: HashSet::new(),
            foreign_methods: 0,
            aliases: HashMap::new(),
        })
    }

    /// Evaluates a macro's `fn` form and registers it under `name`, also in
    /// the interpreter under `name` and `namespace/name`, so this namespace's
    /// macro bodies can `macroexpand` its calls (#1114).
    ///
    /// # Errors
    ///
    /// Returns the interpreter's message when the function cannot be built.
    pub(super) fn install(
        &mut self,
        namespace: &str,
        name: &str,
        private: bool,
        function: &SForm,
    ) -> Result<(), String> {
        let value = self
            .interp
            .borrow_mut()
            .eval_top_with_aliases(function)
            .map_err(|error| error.msg)?;
        self.install_value(namespace, name, value);
        if private {
            self.private.insert(name.to_owned());
        }
        Ok(())
    }

    /// Registers macro function `value` under `name`, also in the
    /// interpreter under `name` and `namespace/name`, as [`Self::install`]
    /// does for an evaluated `fn` form.
    pub(super) fn install_value(&mut self, namespace: &str, name: &str, value: Value) {
        let mut interp = self.interp.borrow_mut();
        interp.define_macro(name, value.clone());
        interp.define_macro(format!("{namespace}/{name}"), value.clone());
        drop(interp);
        self.macros.insert(name.to_owned(), value);
    }

    /// Makes `name` a macro of this namespace that stands for macro
    /// `target` of namespace `owner` (#1308): calls of it run there, where
    /// `*ns*` and `*file*` are set up, and this interpreter sees `forwarded`,
    /// its forwarding native, for `macroexpand` in macro bodies.
    pub(super) fn install_alias(
        &mut self,
        namespace: &str,
        name: &str,
        (owner, target): (String, String),
        forwarded: Value,
    ) {
        self.install_value(namespace, name, forwarded);
        self.aliases.insert(name.to_owned(), (owner, target));
    }

    /// The namespace and name of the macro that this namespace's macro
    /// `name` stands for, or `None` when it is no alias.
    pub(super) fn alias_target(&self, name: &str) -> Option<(String, String)> {
        self.aliases.get(name).cloned()
    }

    /// The function of this namespace's macro `name`, or `None`.
    pub(super) fn own_macro(&self, name: &str) -> Option<Value> {
        self.macros.get(name).cloned()
    }

    /// The function of this namespace's public macro `name` as another
    /// namespace's table calls it: a native, qualified as `namespace/name`,
    /// that runs it in this namespace's interpreter, where its helpers
    /// resolve. `None` for a missing or private macro.
    pub(super) fn forwarded_macro(&self, namespace: &str, name: &str) -> Option<Value> {
        let function = self
            .own_macro(name)
            .filter(|_| !self.private.contains(name))?;
        let qualified = format!("{namespace}/{name}");
        Some(forwarding_call(
            &qualified,
            &self.interp,
            &self.caller,
            function,
        ))
    }

    /// Whether `name` is a macro of this namespace.
    pub(super) fn has(&self, name: &str) -> bool {
        self.macros.contains_key(name)
    }

    /// Whether the macro `name` is private to this namespace.
    pub(super) fn is_private(&self, name: &str) -> bool {
        self.private.contains(name)
    }

    /// Calls the macro `name` with `&form`, `&env` and argument values while
    /// `*ns*` names `caller`, the namespace being compiled, and `*file*` the
    /// `file` that contains the call, as on the JVM (#1065).
    ///
    /// # Errors
    ///
    /// Returns the interpreter's message for a missing macro or a failing call.
    pub(super) fn invoke(
        &mut self,
        name: &str,
        caller: &str,
        file: &str,
        args: Vec<Value>,
    ) -> Result<Value, String> {
        let function = self
            .macros
            .get(name)
            .cloned()
            .ok_or_else(|| format!("macro {name} não definida"))?;
        let mut interp = self.interp.borrow_mut();
        interp.set_namespace(caller);
        self.caller.borrow().declare_in(&mut interp);
        interp.define("*file*", Value::str(file));
        interp
            .invoke_pub(&function, args)
            .map_err(|error| error.msg)
    }

    /// Evaluates the group's `ns` form, so build-time definitions resolve its
    /// `:require … :as` aliases (`str/replace`, #429).
    pub(super) fn enter_namespace(&mut self, form: &SForm) {
        // An `ns` form only records names; the interpreter never rejects it.
        let _ = self.interp.borrow_mut().eval_top(form);
    }

    /// Evaluates a top-level definition so later macro bodies can call it.
    ///
    /// A definition the interpreter rejects is recorded with the reason
    /// instead of failing the build; the compiled program still receives it.
    pub(super) fn remember(&mut self, form: &SForm, name: String) {
        let evaluated = self.interp.borrow_mut().eval_top_with_aliases(form);
        match evaluated {
            Ok(_) => self.record_definitions(form),
            Err(error) => self.skipped.push(format!("{name} ({})", error.msg)),
        }
    }

    /// Records the Vars of a successful definition or wrapper.
    fn record_definitions(&mut self, form: &SForm) {
        if let Some((name, private)) = defined_var(form) {
            if self.interp.borrow().get_global(&name).is_some() {
                if head_is(form, &["defmulti"]) {
                    self.multimethods.insert(name.clone());
                }
                self.definitions.push((name, private));
            }
        }
        self.definitions.extend(protocol_vars(form));
        for body in definition_body(form) {
            self.record_definitions(body);
        }
    }

    /// Declares the aliases a top-level `(alias 'a 'ns)` call `form` makes,
    /// so later macro bodies resolve `a/name` (#1255).
    pub(super) fn declare_aliases(&mut self, form: &SForm) {
        for (alias, ns) in clojure_reader::top_level_aliases(form) {
            self.interp.borrow_mut().declare_alias(&alias, &ns);
        }
    }

    /// Declares the class of a top-level `defrecord` or `deftype` form, so
    /// `resolve`, `class?` and `instance?` in later macro bodies see its name
    /// (#1258), even when the interpreter cannot evaluate the definition,
    /// which [`Self::remember`] does to build its instances (#1267).
    pub(super) fn declare_type(&mut self, form: &SForm) {
        let Form::List(items) = form.node.strip_meta() else {
            return;
        };
        if let Some(Form::Symbol(name)) = items.get(1).map(|name| name.node.strip_meta()) {
            self.interp.borrow_mut().declare_type_class(&name.name);
        }
    }

    /// Makes the definitions of this namespace, `namespace`, callable from
    /// `target`'s interpreter under `namespace/name`, and also under their
    /// simple name when `referred` accepts it.
    ///
    /// A public definition runs here when called. A private one is installed
    /// only under its qualified name, as a native that fails with the JVM's
    /// `var: #'ns/name is not public`, and is never referred. A name `target`
    /// already defines, such as a native `clojure.string/join` or a core
    /// function, is kept.
    pub(super) fn export_to(
        &self,
        namespace: &str,
        target: &mut NamespaceMacros,
        referred: impl Fn(&str) -> bool,
    ) {
        let mut into = target.interp.borrow_mut();
        let mut define = |name: &str, value: Value| {
            if into.get_global(name).is_none() {
                into.define(name, value);
            }
        };
        for (name, private) in &self.definitions {
            let qualified = format!("{namespace}/{name}");
            if *private {
                let message = format!("var: #'{qualified} is not public");
                define(&qualified, failing_native(&qualified, message));
                continue;
            }
            let native = self.exported_value(&qualified, name);
            if referred(name) {
                define(name, native.clone());
            }
            define(&qualified, native);
        }
        drop(into);
        self.export_macros_to(namespace, target, &referred);
    }

    /// Registers this namespace's public macros in `target`'s interpreter
    /// under `namespace/name`, and under the simple name when `referred`
    /// accepts it, as natives that run them here, so `target`'s macro bodies
    /// can `macroexpand` their calls (#1114).
    fn export_macros_to(
        &self,
        namespace: &str,
        target: &mut NamespaceMacros,
        referred: &impl Fn(&str) -> bool,
    ) {
        let mut into = target.interp.borrow_mut();
        let public = self
            .macros
            .iter()
            .filter(|(name, _)| !self.private.contains(*name));
        for (name, function) in public {
            let qualified = format!("{namespace}/{name}");
            let native = forwarding_call(&qualified, &self.interp, &self.caller, function.clone());
            if referred(name) {
                into.define_macro(name.as_str(), native.clone());
            }
            into.define_macro(qualified, native);
        }
    }

    /// The value another interpreter sees for the public definition `name`,
    /// qualified as `qualified`: a function, which must run here where its
    /// references resolve, becomes a forwarding native; data, such as a map
    /// or a `defonce` atom used as a build-time registry, is shared as is, so
    /// a swap in any interpreter is seen by all (#1113).
    fn exported_value(&self, qualified: &str, name: &str) -> Value {
        match self.interp.borrow().get_global(name) {
            Some(value) if !matches!(value.unmeta(), Value::Fn(_) | Value::Native(_)) => {
                value.clone()
            }
            _ => forwarding_native(qualified, &self.interp, &self.caller, name),
        }
    }

    /// Whether this namespace defined `name` with `defmulti`.
    pub(super) fn is_multimethod(&self, name: &str) -> bool {
        self.multimethods.contains(name)
    }

    /// Evaluates here the `dispatch` value and the `method` fn of a
    /// `defmethod` that this namespace makes for another namespace's
    /// multimethod, and returns the value with a native named `label` that
    /// runs the method here, where its helpers resolve (#1091).
    ///
    /// # Errors
    ///
    /// Returns the interpreter's message when either form fails.
    pub(super) fn foreign_method(
        &mut self,
        dispatch: &SForm,
        method: &SForm,
        label: &str,
    ) -> Result<(Value, Value), String> {
        let hidden = format!("__foreign-method-{}", self.foreign_methods);
        self.foreign_methods += 1;
        let mut interp = self.interp.borrow_mut();
        let value = interp.eval_top(dispatch).map_err(|error| error.msg)?;
        let function = interp.eval_top(method).map_err(|error| error.msg)?;
        interp.define(hidden.as_str(), function);
        drop(interp);
        Ok((
            value,
            forwarding_native(label, &self.interp, &self.caller, &hidden),
        ))
    }

    /// Adds `method` for `dispatch` to this namespace's multimethod `name`,
    /// as a `defmethod` evaluated here would.
    ///
    /// # Errors
    ///
    /// Returns the interpreter's message when the multimethod rejects it.
    pub(super) fn add_method(
        &mut self,
        name: &str,
        dispatch: Value,
        method: Value,
    ) -> Result<(), String> {
        let mut interp = self.interp.borrow_mut();
        let multi = interp.get_global(name).cloned();
        let add = interp.get_global("__add-method").cloned();
        let (Some(multi), Some(add)) = (multi, add) else {
            return Err(format!("multimethod {name} não definido em build-time"));
        };
        interp
            .invoke_pub(&add, vec![multi, dispatch, method])
            .map(|_| ())
            .map_err(|error| error.msg)
    }

    /// Names of definitions that could not be evaluated, if any.
    pub(super) fn skipped_note(&self) -> Option<String> {
        (!self.skipped.is_empty()).then(|| {
            format!(
                "definições não avaliadas em build-time: {}",
                self.skipped.join(", ")
            )
        })
    }
}

/// A native named `qualified` that calls the global `name` of `interp` with
/// its arguments unchanged, metadata included.
///
/// # Errors
///
/// The native fails with the function's message, or when `interp` is already
/// running, which acyclic requires rule out.
fn forwarding_native(
    qualified: &str,
    interp: &Rc<RefCell<Interp>>,
    caller: &SharedCaller,
    name: &str,
) -> Value {
    let interp = Rc::clone(interp);
    let caller = Rc::clone(caller);
    let name = name.to_owned();
    let namespace = qualified
        .strip_suffix(&format!("/{name}"))
        .unwrap_or_default()
        .to_owned();
    let call = move |args: &[Value]| {
        let mut interp = interp
            .try_borrow_mut()
            .map_err(|_| format!("chamada reentrante de {name} em build-time"))?;
        caller.borrow().declare_in(&mut interp);
        let function = interp
            .get_global(&name)
            .cloned()
            .ok_or_else(|| format!("símbolo não resolvido: {name}"))?;
        let args = own_functions(&interp, &namespace, args);
        interp
            .invoke_pub(&function, args)
            .map_err(|error| error.msg)
    };
    Value::Native(Rc::new(NativeFn {
        name: qualified.to_owned(),
        f: Box::new(call),
        keeps_meta: true,
    }))
}

/// `args` with each forwarding native of a function of `namespace`, the
/// namespace `interp` evaluates, replaced by that function itself, also when
/// a Var holds the native.
///
/// A macro namespace may resolve a helper of `namespace` and pass it back to
/// another helper there, as camel-snake-kebab's `(convert-case (resolve
/// first-fn) ...)` does; `resolve` gives the Var (#1194). Calling the
/// forwarding native from inside `namespace` would enter its running
/// interpreter again (#1193); the function itself runs there directly.
fn own_functions(interp: &Interp, namespace: &str, args: &[Value]) -> Vec<Value> {
    let prefix = format!("{namespace}/");
    let own = |arg: &Value| {
        let native = match arg.unmeta() {
            Value::Native(native) => Rc::clone(native),
            Value::Var(var) => match var.root.borrow().as_ref().map(Value::unmeta) {
                Some(Value::Native(native)) => Rc::clone(native),
                _ => return None,
            },
            _ => return None,
        };
        let name = native.name.strip_prefix(&prefix)?;
        let function = interp.get_global(name)?;
        matches!(function.unmeta(), Value::Fn(_)).then(|| function.clone())
    };
    args.iter()
        .map(|arg| own(arg).unwrap_or_else(|| arg.clone()))
        .collect()
}

/// A native named `qualified` that calls `function` in `interp`, where its
/// references resolve, with its arguments unchanged.
///
/// # Errors
///
/// The native fails with the function's message, or when `interp` is already
/// running, which acyclic requires rule out.
fn forwarding_call(
    qualified: &str,
    interp: &Rc<RefCell<Interp>>,
    caller: &SharedCaller,
    function: Value,
) -> Value {
    let interp = Rc::clone(interp);
    let caller = Rc::clone(caller);
    let name = qualified.to_owned();
    let call = move |args: &[Value]| {
        let mut interp = interp
            .try_borrow_mut()
            .map_err(|_| format!("chamada reentrante de {name} em build-time"))?;
        caller.borrow().declare_in(&mut interp);
        interp
            .invoke_pub(&function, args.to_vec())
            .map_err(|error| error.msg)
    };
    Value::Native(Rc::new(NativeFn {
        name: qualified.to_owned(),
        f: Box::new(call),
        keeps_meta: true,
    }))
}

/// A native named `qualified` that always fails with `message`.
fn failing_native(qualified: &str, message: String) -> Value {
    Value::Native(NativeFn::new(qualified, move |_: &[Value]| {
        Err(message.clone())
    }))
}
