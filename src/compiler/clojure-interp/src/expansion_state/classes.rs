//! The JVM classes that build-time `instance?` and `class?` know (#1071).
//!
//! Each class maps to the interpreter values that would be its instances on
//! the JVM. A `java.lang` class may be written by its simple name, as Clojure
//! imports the package; exception classes come from [`crate::exceptions`]. A
//! seq here is always a list, so it is an `IPersistentList` as well, where the
//! JVM's `(seq [1])` is not.

use crate::exceptions;
use clojure_value::Value;

/// Whether `class`, a simple `java.lang` or fully qualified name, is known.
pub(super) fn known(class: &str) -> bool {
    instance(class, &Value::Nil).is_some()
}

/// Whether `value` is an instance of `class`, or `None` for an unknown class.
pub(super) fn instance(class: &str, value: &Value) -> Option<bool> {
    let qualified = match class.contains('.') {
        true => class.to_string(),
        false => format!("java.lang.{class}"),
    };
    if let Some(throwable) = exceptions::resolve_class(class) {
        return Some(matches!(value, Value::Exception(e) if exceptions::is_a(&e.class, throwable)));
    }
    value_instance(&qualified, value)
}

/// Whether `value` is an instance of the non-exception class `class`.
fn value_instance(class: &str, value: &Value) -> Option<bool> {
    use Value as V;
    Some(match class {
        "java.lang.Object" => !matches!(value, V::Nil),
        "java.lang.String" | "java.lang.CharSequence" => matches!(value, V::Str(_)),
        "java.lang.Number" => matches!(value, V::Int(_) | V::BigInt(_) | V::Float(_)),
        "java.lang.Long" => matches!(value, V::Int(_)),
        "java.lang.Double" => matches!(value, V::Float(_)),
        "clojure.lang.BigInt" => matches!(value, V::BigInt(_)),
        "java.lang.Boolean" => matches!(value, V::Bool(_)),
        "java.lang.Character" => matches!(value, V::Char(_)),
        "clojure.lang.Keyword" => matches!(value, V::Keyword(_)),
        "clojure.lang.Symbol" => matches!(value, V::Symbol(_)),
        "clojure.lang.Named" => matches!(value, V::Keyword(_) | V::Symbol(_)),
        "java.util.regex.Pattern" => matches!(value, V::Regex(_)),
        "clojure.lang.Atom" | "clojure.lang.IAtom" | "clojure.lang.IDeref" => {
            matches!(value, V::Atom(_))
        }
        "clojure.lang.Fn" => matches!(value, V::Fn(_) | V::Native(_)),
        _ => return collection_instance(class, value),
    })
}

/// Whether `value` is an instance of the collection or function interface
/// `class`, or `None` for an unknown class.
fn collection_instance(class: &str, value: &Value) -> Option<bool> {
    use Value as V;
    Some(match class {
        "clojure.lang.IPersistentVector" => matches!(value, V::Vector(_)),
        "clojure.lang.IPersistentMap" | "java.util.Map" => matches!(value, V::Map(_)),
        "clojure.lang.IPersistentSet" | "java.util.Set" => matches!(value, V::Set(_)),
        "clojure.lang.IPersistentList" | "clojure.lang.ISeq" => matches!(value, V::List(_)),
        "clojure.lang.Sequential" | "java.util.List" => matches!(value, V::List(_) | V::Vector(_)),
        "java.util.Collection" => matches!(value, V::List(_) | V::Vector(_) | V::Set(_)),
        "clojure.lang.IPersistentCollection" => {
            matches!(value, V::List(_) | V::Vector(_) | V::Map(_) | V::Set(_))
        }
        "clojure.lang.IFn" => matches!(
            value,
            V::Fn(_)
                | V::Native(_)
                | V::Keyword(_)
                | V::Symbol(_)
                | V::Map(_)
                | V::Set(_)
                | V::Vector(_)
        ),
        "clojure.lang.IObj" | "clojure.lang.IMeta" => matches!(
            value,
            V::Symbol(_)
                | V::List(_)
                | V::Vector(_)
                | V::Map(_)
                | V::Set(_)
                | V::Fn(_)
                | V::Native(_)
        ),
        _ => return None,
    })
}

#[cfg(test)]
#[path = "../../tests/unit/classes/mod.rs"]
mod tests;
