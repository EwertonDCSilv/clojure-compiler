//! Wrong-arity errors of generated function entries (#1064).
//!
//! When no declared arity of a generic entry accepts the argument count, the
//! entry throws the JVM's `clojure.lang.ArityException` through
//! `cljn_throw_arity`, naming the function as the JVM does:
//! `Wrong number of args (1) passed to: user/f`.
//!
//! ABI: `cljn_throw_arity` is defined in runtime/100_exceptions.c and declared
//! in [`crate::runtime_abi`].

use crate::{CValue, FnGen};

/// The name the JVM gives the function with linkage symbol `linkage` in an
/// arity error: `ns/name` for a mangled top-level name (`cljn_http__get` is
/// `cljn.http/get`, see the analyzer's `mangle`), `fn` for a compiler-generated
/// lambda or helper (a name starting with `__`), and the symbol itself
/// otherwise. A namespace segment that contained an underscore is printed with
/// a dot, since mangling does not keep the difference.
pub(crate) fn jvm_fn_name(linkage: &str) -> String {
    if linkage.starts_with("__") {
        return "fn".to_owned();
    }
    match linkage.split_once("__") {
        Some((ns, name)) if !ns.is_empty() && !name.is_empty() => {
            format!("{}/{}", ns.replace('_', "."), name)
        }
        _ => linkage.to_owned(),
    }
}

impl FnGen<'_> {
    /// Emits the throw of the ArityException for raw argument count `argc_v`
    /// passed to the function with linkage symbol `linkage`. The block falls
    /// through only if the runtime returns, which it does not.
    ///
    /// The runtime builds the name string from static bytes, so this cold path
    /// keeps one runtime call site. The text must be among the program strings
    /// collected by [`crate::constants::program_strings`].
    pub(crate) fn gen_arity_error(&mut self, linkage: &str, argc_v: CValue) {
        let (bytes, len_v) = self.str_bytes(&jvm_fn_name(linkage));
        self.call_void(self.rt.throw_arity, &[argc_v, bytes, len_v]);
    }
}

#[cfg(test)]
#[path = "../tests/unit/arity_error/mod.rs"]
mod tests;
