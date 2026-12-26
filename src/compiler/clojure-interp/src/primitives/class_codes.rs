//! The runtime's `__cljn-class-code` (`runtime/105_class_hierarchy.c`),
//! which the compiled core's `biginteger`, `ratio?`, `decimal?` and the
//! emulated BigInteger members call (#1359).
//!
//! The code of a value is that of its JVM class name, as
//! [`crate::expansion_state::class_name`] gives it: the built-in codes of
//! `cljn_type_key` and `cljn_class_code` for the classes the interpreter
//! represents, and the class name symbol for any other class, as the runtime
//! gives for a host object. The interpreter has no ratios or BigDecimals, so
//! their codes never occur; a map keeps the array map code, as its `class`
//! names `PersistentArrayMap`, and a sorted map or set the map or set code,
//! as `cljn_type_key` gives (#1392).
//!
//! INVARIANT: the codes match `cljn_type_key` in
//! `runtime/60_records_and_dispatch.c` and `cljn_class_code`; a change there
//! must change [`BUILTIN_CODES`] too.

use super::install_fn;
use crate::Interp;
use clojure_syntax::Name;
use clojure_value::Value;

/// The class code of each JVM class name with a built-in code.
const BUILTIN_CODES: [(&str, i64); 27] = [
    ("java.lang.Long", 1000),
    ("java.lang.String", 1001),
    ("clojure.lang.PersistentList", 1002),
    ("clojure.lang.LazySeq", 1002),
    ("clojure.lang.Cons", 1002),
    ("clojure.lang.AFunction", 1003),
    ("clojure.lang.Keyword", 1004),
    ("clojure.lang.PersistentVector", 1005),
    ("clojure.lang.PersistentArrayMap", 1006),
    ("clojure.lang.PersistentHashSet", 1007),
    ("clojure.lang.PersistentTreeMap", 1006),
    ("clojure.lang.PersistentTreeSet", 1007),
    ("nil", 1010),
    ("java.lang.Boolean", 1011),
    ("clojure.lang.Symbol", 1012),
    ("java.lang.StringBuilder", 1013),
    ("java.io.ByteArrayInputStream", 1017),
    ("java.io.ByteArrayOutputStream", 1018),
    ("java.lang.Byte", 1019),
    ("clojure.lang.BigInt", 1021),
    ("java.math.BigInteger", 1022),
    ("java.io.StringWriter", 1025),
    ("java.lang.Character", 1026),
    ("java.lang.Double", 1028),
    ("clojure.lang.Atom", 1029),
    ("clojure.lang.Volatile", 1029),
    ("clojure.lang.Delay", 1029),
];

/// Installs `__cljn-class-code`.
pub(super) fn install(it: &mut Interp) {
    install_fn(it, "__cljn-class-code", |args| match args {
        [value] => Ok(class_code(value)),
        _ => Err("__cljn-class-code requer um argumento".to_string()),
    });
}

/// The class code of `value`: its built-in code, or its class name symbol.
fn class_code(value: &Value) -> Value {
    let class = crate::expansion_state::class_name(value);
    BUILTIN_CODES
        .iter()
        .find(|(name, _)| *name == class)
        .map_or_else(
            || Value::symbol(Name::simple(class.clone())),
            |(_, code)| Value::Int(*code),
        )
}

#[cfg(test)]
#[path = "../../tests/unit/class_codes/mod.rs"]
mod tests;
