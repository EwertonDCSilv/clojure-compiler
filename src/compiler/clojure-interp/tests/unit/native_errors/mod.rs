//! Unit tests for native_errors.rs: the JVM type error of a failed native.

use super::*;
use clojure_syntax::Name;

fn kw(name: &str) -> Value {
    Value::keyword(Name::simple(name))
}

fn cast_to(detail: &'static str, value: Value) -> Option<NativeError> {
    Some(NativeError::Cast { detail, value })
}

#[test]
fn substrings_cast_the_text_then_each_bound() {
    let text = Value::str("abc");
    let sub = |args: &[Value]| native_error("__cljn-str-sub", args);
    assert_eq!(
        sub(&[Value::Int(1), Value::Int(0), Value::Nil]),
        cast_to(STRING, Value::Int(1))
    );
    assert_eq!(
        sub(&[Value::Nil, Value::Int(0), Value::Nil]),
        cast_to(SUBSTRING_FROM_NPE, Value::Nil)
    );
    assert_eq!(
        sub(&[Value::Nil, Value::Int(0), Value::Int(1)]),
        cast_to(SUBSTRING_RANGE_NPE, Value::Nil)
    );
    assert_eq!(
        sub(&[text.clone(), kw("a"), Value::Int(3)]),
        cast_to(NUMBER, kw("a"))
    );
    assert_eq!(
        sub(&[text.clone(), Value::Nil, Value::Int(3)]),
        cast_to(CHAR_VALUE_NPE, Value::Nil)
    );
    assert_eq!(sub(&[text, Value::Int(9), Value::Int(3)]), None);
}

#[test]
fn collections_reject_scalars_with_the_jvm_class() {
    let vector = Value::Vector(clojure_value::PVec::from(vec![Value::Int(1)]));
    let map = Value::Map(clojure_value::PMap::from_pairs(vec![]));
    assert_eq!(
        native_error("dissoc", &[vector.clone(), Value::Int(0)]),
        cast_to(PERSISTENT_MAP, vector.clone())
    );
    assert_eq!(native_error("dissoc", &[Value::Nil, kw("a")]), None);
    assert_eq!(
        native_error("assoc", &[Value::str("s"), Value::Int(0)]),
        cast_to(ASSOCIATIVE, Value::str("s"))
    );
    assert_eq!(
        native_error("assoc", &[vector.clone(), Value::Int(5)]),
        None
    );
    assert_eq!(
        native_error("conj", &[kw("k"), Value::Int(1)]),
        cast_to(PERSISTENT_COLLECTION, kw("k"))
    );
    assert_eq!(
        native_error("conj", &[map.clone(), Value::Int(1)]),
        Some(NativeError::NoMethod {
            missing: NOT_SEQABLE,
            value: Value::Int(1)
        })
    );
    assert_eq!(native_error("conj", &[map, vector.clone()]), None);
    assert_eq!(
        native_error("count", &[Value::Bool(true)]),
        Some(NativeError::NoMethod {
            missing: COUNT_UNSUPPORTED,
            value: Value::Bool(true)
        })
    );
    assert_eq!(native_error("keys", &[vector]), None);
}

#[test]
fn names_cast_to_named_and_their_parts_to_string() {
    assert_eq!(
        native_error("name", &[Value::Nil]),
        cast_to(GET_NAME_NPE, Value::Nil)
    );
    assert_eq!(native_error("name", &[Value::str("s")]), None);
    assert_eq!(
        native_error("namespace", &[Value::Int(1)]),
        cast_to(NAMED, Value::Int(1))
    );
    assert_eq!(
        native_error("symbol", &[Value::Nil]),
        Some(NativeError::NoMethod {
            missing: NO_SYMBOL_CONVERSION,
            value: Value::Nil
        })
    );
    assert_eq!(
        native_error("symbol", &[Value::str("a"), Value::Int(1)]),
        cast_to(STRING, Value::Int(1))
    );
    assert_eq!(
        native_error("keyword", &[Value::Int(1), Value::Int(2)]),
        cast_to(STRING, Value::Int(1))
    );
    assert_eq!(
        native_error("keyword", &[Value::str("a"), Value::Nil]),
        None
    );
    assert_eq!(
        native_error("char", &[Value::Nil]),
        cast_to(LONG_VALUE_NPE, Value::Nil)
    );
}

#[test]
fn other_natives_and_hooks() {
    assert_eq!(native_error("str", &[Value::Int(1)]), None);
    assert_eq!(native_error("count", &[]), None);
    let cast = NativeError::Cast {
        detail: STRING,
        value: Value::Nil,
    };
    assert_eq!(
        cast.throw(),
        Throw::Call(CAST_HOOK, vec![Value::str(STRING), Value::Nil])
    );
    let plain = NativeError::Plain {
        class: ARITHMETIC,
        message: Some(INT_OVERFLOW.to_string()),
    };
    assert_eq!(
        plain.throw(),
        Throw::Exception(ARITHMETIC, Some(INT_OVERFLOW.to_string()))
    );
}

#[test]
fn numbers_bits_ints_and_patterns() {
    let core = |function, value| Some(NativeError::Core { function, value });
    assert_eq!(
        native_error("/", &[Value::Int(2), Value::Char('a')]),
        cast_to(NUMBER, Value::Char('a'))
    );
    assert_eq!(native_error("/", &[Value::Int(2), Value::Int(0)]), None);
    assert_eq!(
        native_error("+", &[Value::Int(2), Value::Nil]),
        cast_to(GET_CLASS_NPE, Value::Nil)
    );
    assert_eq!(
        native_error("odd?", &[Value::Float(1.5)]),
        Some(plain(ILLEGAL_ARGUMENT, "Argument must be an integer: 1.5"))
    );
    assert_eq!(native_error("even?", &[Value::BigInt(2)]), None);
    assert_eq!(
        native_error("bit-and", &[Value::Float(2.0), Value::Int(3)]),
        core(BIT_OPERAND, Value::Float(2.0))
    );
    assert_eq!(
        native_error(
            "unsigned-bit-shift-right",
            &[Value::Int(3), Value::str("x")]
        ),
        core(BIT_OPERAND, Value::str("x"))
    );
    assert_eq!(native_error("bit-or", &[Value::Nil, Value::Int(3)]), None);
    assert_eq!(
        native_error("int", &[Value::Int(2_147_483_648)]),
        Some(plain(ARITHMETIC, INT_OVERFLOW))
    );
    assert_eq!(native_error("int", &[Value::Int(-2_147_483_648)]), None);
    assert_eq!(
        native_error("re-pattern", &[Value::str("(a")]),
        core(COMPILE_PATTERN, Value::str("(a"))
    );
    assert_eq!(native_error("re-pattern", &[Value::Int(1)]), None);
}

#[test]
fn replacements_fail_as_append_replacement() {
    let expand = |groups: usize, replacement: &str| {
        let groups = Value::Vector(clojure_value::PVec::from(vec![Value::Nil; groups]));
        native_error("__regex-expand", &[groups, Value::str(replacement)])
    };
    let illegal = |message: &str| Some(plain(ILLEGAL_ARGUMENT, message));
    assert_eq!(
        expand(1, "$"),
        illegal("Illegal group reference: group index is missing")
    );
    assert_eq!(
        expand(1, "\\"),
        illegal("character to be escaped is missing")
    );
    assert_eq!(expand(1, "$x"), illegal("Illegal group reference"));
    assert_eq!(expand(1, "${n}"), illegal("No group with name"));
    assert_eq!(expand(1, "$2"), Some(plain(OUT_OF_BOUNDS, "No group 2")));
    assert_eq!(expand(2, "\\$ $1$0"), None);
}

#[test]
fn nth_past_the_bounds_throws_the_runtime_exception() {
    let vector = Value::Vector(clojure_value::PVec::from(vec![Value::Int(1)]));
    assert_eq!(
        native_error("nth", &[Value::str("a😀"), Value::Int(3)]),
        Some(plain(
            STRING_OUT_OF_BOUNDS,
            "Index 3 out of bounds for length 3"
        ))
    );
    assert_eq!(
        native_error("nth", &[vector.clone(), Value::Int(-1)]),
        Some(NativeError::Plain {
            class: OUT_OF_BOUNDS,
            message: None
        })
    );
    assert_eq!(native_error("nth", &[vector.clone(), Value::Int(0)]), None);
    assert_eq!(
        native_error("nth", &[vector, Value::Int(5), Value::Nil]),
        None
    );
    assert_eq!(native_error("nth", &[Value::Int(1), Value::Int(0)]), None);
}

#[test]
fn sorted_map_names_a_key_without_a_value() {
    let pairs = [kw("a"), Value::Int(1), kw("b")];
    assert_eq!(
        native_error("sorted-map", &pairs),
        Some(plain(ILLEGAL_ARGUMENT, "No value supplied for key: :b"))
    );
    assert_eq!(
        native_error("sorted-map", &[Value::Nil]),
        Some(plain(ILLEGAL_ARGUMENT, "No value supplied for key: null"))
    );
    assert_eq!(native_error("sorted-map", &pairs[..2]), None);
}

#[test]
fn long_and_double_cast_to_number_and_bound_the_long_range() {
    assert_eq!(
        native_error("double", &[Value::Nil]),
        cast_to(DOUBLE_VALUE_NPE, Value::Nil)
    );
    assert_eq!(
        native_error("double", &[Value::str("a")]),
        cast_to(NUMBER, Value::str("a"))
    );
    assert_eq!(native_error("double", &[Value::Int(1)]), None);
    assert_eq!(
        native_error("long", &[Value::Nil]),
        cast_to(LONG_VALUE_NPE, Value::Nil)
    );
    assert_eq!(native_error("long", &[kw("a")]), cast_to(NUMBER, kw("a")));
    let out_of_range = |value: Value| match native_error("long", &[value]) {
        Some(NativeError::Plain { class, message }) => (class, message),
        other => panic!("expected a plain exception, got {other:?}"),
    };
    assert_eq!(
        out_of_range(Value::Float(1e30)),
        (
            ILLEGAL_ARGUMENT,
            Some("Value out of range for long: 1.0E30".to_owned())
        )
    );
    assert_eq!(
        out_of_range(Value::Float(f64::INFINITY)),
        (
            ILLEGAL_ARGUMENT,
            Some("Value out of range for long: Infinity".to_owned())
        )
    );
}
