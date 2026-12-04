//! Current-namespace state of the bootstrap interpreter (`*ns*`, issue #256).
//!
//! `ns` forms and the CLI's macro expander set the current namespace. As on the
//! JVM, the expander makes `*ns*` name the namespace being compiled while a macro
//! expands, so a macro such as `io.pedestal.log/debug` sees its caller.
//! Interpreter namespaces are names only: `*ns*` is the namespace's symbol rather
//! than a namespace object, and `ns-name` returns that symbol.

use crate::Interp;
use clojure_syntax::Name;
use clojure_value::Value;

impl Interp {
    /// Makes `ns` the current namespace: `*ns*` evaluates to its symbol.
    ///
    /// `str`, `name` of `ns-name` and printing give the name as on the JVM.
    pub fn set_namespace(&mut self, ns: &str) {
        self.current_ns = ns.to_string();
        self.define("*ns*", Value::symbol(Name::simple(ns)));
    }
}
