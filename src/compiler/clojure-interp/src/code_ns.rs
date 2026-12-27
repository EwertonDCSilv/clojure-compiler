//! The namespace of the code the bootstrap interpreter evaluates, and the
//! resolution of unqualified globals through it (#1197).
//!
//! The JVM resolves a symbol when it compiles a form, in the namespace that
//! form belongs to. The interpreter resolves at evaluation time instead, so
//! every [`Closure`] records the namespace that created it and its body
//! resolves there, whichever namespace is current when it is called. Top-level
//! forms, `eval` and loaded files resolve in the current namespace, and an
//! `ns` form evaluated in a function body makes its namespace that of the
//! rest of the body.
//!
//! An unqualified global resolves, after the lexical scope, to the code
//! namespace's own `ns/name` entry, then to a name it refers from another
//! namespace, then to `clojure.core/name` unless the namespace excludes it
//! with `:refer-clojure`, and finally to the simple entry of the flat table,
//! which the namespace that defined the name last owns. A core function such
//! as `reduce-kv` therefore keeps calling `clojure.core/reduce` after
//! another namespace, such as `clojure.core.reducers`, defines its own `reduce`.
//!
//! INVARIANT: every write of a simple core name after the core is loaded
//! also writes its `clojure.core/` entry ([`Interp::define`]), so the
//! qualified entry this resolution prefers is never stale.

use crate::fn_method::bind_params;
use crate::namespace::Referrals;
use crate::{Control, EvalError, Interp, E};
use clojure_expand::NsEnv;
use clojure_span::Span;
use clojure_value::{Closure, Scope, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

/// The namespace of the core, whose entries an unqualified name falls back to.
const CORE_NS: &str = "clojure.core";

/// Which namespace the evaluated code belongs to, and the referrals of each
/// namespace for the functions it created.
#[derive(Default)]
pub(crate) struct CodeNamespaces {
    /// The current namespace, shared by the closures top-level forms create;
    /// `None` before the first [`Interp::set_namespace`].
    current: Option<Rc<str>>,
    /// The namespace of the closure being called, `None` at the top level.
    active: Option<Rc<str>>,
    /// The referrals of every namespace an `ns` form or `require` declared.
    referrals: HashMap<String, Referrals>,
    /// The reused buffer of the `ns/name` key a lookup builds, so resolving
    /// a global does not allocate (#1362).
    key: RefCell<String>,
}

impl Interp {
    /// The name of the namespace the evaluated code resolves its names in.
    pub(crate) fn code_ns(&self) -> &str {
        self.code_namespaces
            .active
            .as_deref()
            .unwrap_or(&self.current_ns)
    }

    /// The namespace a closure created now records: the calling closure's,
    /// else the current one.
    pub(crate) fn closure_ns(&self) -> Rc<str> {
        let namespaces = &self.code_namespaces;
        namespaces
            .active
            .as_ref()
            .or(namespaces.current.as_ref())
            .map_or_else(|| Rc::from(self.current_ns.as_str()), Rc::clone)
    }

    /// Makes `ns` the namespace that top-level code resolves in.
    pub(crate) fn enter_code_ns(&mut self, ns: &str) {
        self.code_namespaces.current = Some(Rc::from(ns));
    }

    /// Makes the namespace an `ns` form entered the code namespace of the
    /// rest of the function evaluating that form, whose later definitions
    /// then resolve there, as the later top-level forms of a file do.
    pub(crate) fn follow_ns_form(&mut self) {
        if self.code_namespaces.active.is_some() {
            self.code_namespaces.active = self.code_namespaces.current.clone();
        }
    }

    /// Runs `evaluate` as top-level code, which resolves in the current
    /// namespace, then restores the code namespace of the caller.
    pub(crate) fn as_top_level<T>(&mut self, evaluate: impl FnOnce(&mut Self) -> T) -> T {
        let caller = self.code_namespaces.active.take();
        let result = evaluate(self);
        self.code_namespaces.active = caller;
        result
    }

    /// Records the current namespace's referrals, so its functions resolve
    /// the names it refers when another namespace is current.
    pub(crate) fn record_referrals(&mut self) {
        self.code_namespaces
            .referrals
            .insert(self.current_ns.clone(), self.referrals.clone());
    }

    /// The referrals of namespace `ns`, if it declared any. `clojure.core`
    /// declares none: entering it to load core definitions keeps the
    /// caller's referrals current, which must not hide its `defn` or `fn`
    /// (#1349).
    pub(crate) fn referrals_of(&self, ns: &str) -> Option<&Referrals> {
        if ns == CORE_NS {
            return None;
        }
        if ns == self.current_ns {
            return Some(&self.referrals);
        }
        self.code_namespaces.referrals.get(ns)
    }

    /// Removes one symbol mapping from a namespace's referrals and imports.
    pub(crate) fn unmap_referral(&mut self, ns: &str, name: &str) {
        let referrals = if ns == self.current_ns {
            &mut self.referrals
        } else {
            self.code_namespaces
                .referrals
                .entry(ns.to_owned())
                .or_default()
        };
        referrals.imports.remove(name);
        referrals.core.define(name);
        referrals.unmapped.insert(name.to_owned());
        if ns == self.current_ns {
            self.record_referrals();
        }
    }

    /// The referrals of the current namespace, then of every other declared
    /// one, the current one possibly twice.
    pub(crate) fn all_referrals(&self) -> impl Iterator<Item = &Referrals> {
        std::iter::once(&self.referrals).chain(self.code_namespaces.referrals.values())
    }

    /// Runs `body` with no calling closure's namespace active, so the
    /// functions it defines belong to the current namespace, then restores
    /// the caller's.
    pub(crate) fn outside_closures<T>(&mut self, body: impl FnOnce(&mut Self) -> T) -> T {
        let caller = self.code_namespaces.active.take();
        let result = body(self);
        self.code_namespaces.active = caller;
        result
    }

    /// Whether `(:refer-clojure ...)` hides core name `name` in the code
    /// namespace.
    pub(crate) fn code_shadows_core(&self, name: &str) -> bool {
        self.referrals_of(self.code_ns())
            .is_some_and(|r| r.core.shadows_core(name))
    }

    /// The `:refer-clojure` mappings of the code namespace, which decide
    /// whether an unqualified operator names a core form there; none for a
    /// namespace without referrals, such as `clojure.core`. A core function
    /// called while a namespace that excludes `and` is current still expands
    /// `and` (#1255).
    pub(crate) fn code_core_env(&self) -> &NsEnv {
        static NONE: OnceLock<NsEnv> = OnceLock::new();
        self.referrals_of(self.code_ns())
            .map_or_else(|| NONE.get_or_init(NsEnv::default), |r| &r.core)
    }

    /// The fully qualified class the short name `class` stands for through an
    /// `:import` of the code namespace (#1235).
    pub(crate) fn imported_class(&self, class: &str) -> Option<&str> {
        self.referrals_of(self.code_ns())?
            .imports
            .get(class)
            .map(String::as_str)
    }

    /// The global the unqualified `name` denotes in the code namespace, in
    /// the order the module documentation gives.
    pub(crate) fn unqualified_global(&self, name: &str) -> Option<&Value> {
        let ns = self.code_ns();
        let referrals = self.referrals_of(ns);
        let excluded = referrals.is_some_and(|r| r.core.shadows_core(name));
        let own = self.global_entry(ns, name);
        if referrals.is_some_and(|r| r.unmapped.contains(name)) {
            return own;
        }
        own.or_else(|| referrals.and_then(|r| r.targets(name).find_map(|t| self.globals.get(&t))))
            .or_else(|| (!excluded).then(|| self.global_entry(CORE_NS, name))?)
            .or_else(|| self.globals.get(name))
    }

    /// The global entry `ns/name`, looked up through the reused key buffer.
    pub(crate) fn global_entry(&self, ns: &str, name: &str) -> Option<&Value> {
        let mut key = self.code_namespaces.key.borrow_mut();
        key.clear();
        key.push_str(ns);
        key.push('/');
        key.push_str(name);
        self.globals.get(key.as_str())
    }

    /// Calls `closure` with `args` in the namespace that created it: the
    /// method of that arity, with `recur` looping in it.
    ///
    /// # Errors
    ///
    /// Returns an arity error, a `recur` of another arity, or the failure of
    /// the body.
    pub(crate) fn invoke_closure(
        &mut self,
        closure: &Rc<Closure>,
        args: Vec<Value>,
        span: Option<Span>,
    ) -> E {
        let caller = std::mem::replace(&mut self.code_namespaces.active, closure.ns.clone());
        let result = self.run_method(closure, args, span);
        self.code_namespaces.active = caller;
        result
    }

    /// Evaluates the body of the method of `closure` that accepts `args`,
    /// rebinding the parameters on each `recur`.
    /// A `(fn name ...)` closure sees itself under `name`, which its
    /// parameters shadow.
    fn run_method(&mut self, closure: &Rc<Closure>, mut args: Vec<Value>, span: Option<Span>) -> E {
        let Some(method) = closure.method_for(args.len()) else {
            return Err(self.closure_arity_failure(closure, args.len(), span));
        };
        let outer = match &closure.local_name {
            Some(local) => {
                let itself = vec![(local.clone(), Value::Fn(Rc::clone(closure)))];
                Some(Scope::child(closure.env.clone(), itself))
            }
            None => closure.env.clone(),
        };
        loop {
            let bindings = bind_params(method, &args).map_err(Control::Err)?;
            let call_env = Some(Scope::child(outer.clone(), bindings));
            match self.eval_body(&method.body, &call_env)? {
                Ok(last) => return Ok(last),
                Err(new) => args = new,
            }
            // INVARIANT: recur stays in this method; another count cannot
            // select another overload.
            if !method.arity_matches(args.len()) {
                let msg = format!("recur com aridade incompatível: {} args", args.len());
                return Err(EvalError { msg, span }.into());
            }
        }
    }

    /// Evaluates `body` in order: `Ok` holds the last value, `Err` the
    /// arguments of a `recur` that ended it.
    fn eval_body(
        &mut self,
        body: &[clojure_syntax::SForm],
        env: &Option<Rc<Scope>>,
    ) -> Result<Result<Value, Vec<Value>>, Control> {
        let mut last = Value::Nil;
        for form in body {
            match self.eval(form, env) {
                Ok(value) => last = value,
                Err(Control::Recur(args)) => return Ok(Err(args)),
                Err(error) => return Err(error),
            }
        }
        Ok(Ok(last))
    }
}

#[cfg(test)]
#[path = "../tests/unit/code_ns/mod.rs"]
mod tests;
