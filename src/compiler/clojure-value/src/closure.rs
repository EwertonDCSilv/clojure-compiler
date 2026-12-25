//! Interpreted functions: their arity methods and closures.
//!
//! The bootstrap interpreter builds a [`Closure`] for each evaluated `fn`
//! form; [`Closure::method_for`] selects the [`FnMethod`] a call runs. The
//! values live in this crate so that [`crate::Value::Fn`] can hold them.

use crate::Scope;
use clojure_syntax::SForm;
use std::rc::Rc;

/// One arity implementation of an interpreted function.
pub struct FnMethod {
    /// Fixed parameter names in binding order.
    pub params: Vec<String>,
    /// Optional rest parameter bound to arguments after the fixed parameters.
    pub rest: Option<String>,
    /// Function body evaluated in order.
    pub body: Vec<SForm>,
}

impl FnMethod {
    /// Returns whether this method accepts `n` arguments.
    pub fn arity_matches(&self, n: usize) -> bool {
        if self.rest.is_some() {
            n >= self.params.len()
        } else {
            n == self.params.len()
        }
    }
}

/// Interpreted function methods and their captured lexical environment.
pub struct Closure {
    /// Optional name used in printed representations and arity errors.
    pub name: Option<String>,
    /// The name that `(fn name ...)` binds to the function itself inside its
    /// body; `None` for an anonymous `fn` and for `defn`, whose body reaches
    /// the function through its Var, as on the JVM.
    pub local_name: Option<String>,
    /// Fixed and variadic arity implementations, shared by every closure
    /// one `fn` form creates.
    pub methods: Rc<[FnMethod]>,
    /// Lexical environment captured when the function was created.
    pub env: Option<Rc<Scope>>,
    /// The namespace that created the function, in which its body resolves
    /// unqualified globals; `None` resolves in the current namespace.
    pub ns: Option<Rc<str>>,
}

impl Closure {
    /// Selects the implementation for `n` arguments.
    ///
    /// Exact fixed arity takes precedence over a matching variadic method,
    /// independent of declaration order.
    pub fn method_for(&self, n: usize) -> Option<&FnMethod> {
        // Prefer exact fixed arity before a compatible variadic method.
        self.methods
            .iter()
            .find(|m| m.rest.is_none() && m.params.len() == n)
            .or_else(|| self.methods.iter().find(|m| m.arity_matches(n)))
    }
}
