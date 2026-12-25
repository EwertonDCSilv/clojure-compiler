//! Unit tests for runtime_math.rs: the runtime's `__cljn-math` (#1235).

use super::*;

fn run(op: i64, x: Value, y: Value) -> Result<Value, String> {
    math(&[Value::Int(op), x, y])
}

fn float(op: i64, x: f64, y: f64) -> f64 {
    match run(op, Value::Float(x), Value::Float(y)) {
        Ok(Value::Float(result)) => result,
        other => panic!("{other:?}"),
    }
}

#[test]
fn unary_and_binary_operations_follow_java() {
    assert_eq!(float(MATH_POW, 2.0, 10.0), 1024.0);
    assert_eq!(float(3, 9.0, 0.0), 3.0);
    assert_eq!(float(6, 2.5, 0.0), 2.0, "rint rounds half to even");
    assert_eq!(float(7, -0.0, 0.0).to_bits(), 0.0f64.to_bits());
    assert_eq!(float(9, 1.0, 3.0), 8.0);
    assert_eq!(float(9, 1.0, 5000.0), f64::INFINITY);
    assert_eq!(float(9, 1.0, -1074.0), f64::from_bits(1));
    assert!(float(11, f64::NAN, 0.0).is_nan());
    assert_eq!(float(11, -3.0, 0.0), -1.0);
    assert!(float(99, 1.0, 1.0).is_nan());
}

#[test]
fn max_and_min_order_signed_zeros_and_propagate_nan() {
    assert!(float(12, 0.0, -0.0).is_sign_positive());
    assert!(float(12, -0.0, 0.0).is_sign_positive());
    assert!(float(13, 0.0, -0.0).is_sign_negative());
    assert!(float(13, f64::NAN, 1.0).is_nan());
    assert_eq!(float(12, 1.0, 2.0), 2.0);
    assert_eq!(float(13, 1.0, 2.0), 1.0);
}

#[test]
fn round_get_exponent_and_random_return_their_kinds() {
    let integer = |op, x| run(op, Value::Float(x), Value::Nil).map(|v| clojure_value::pr_str(&v));
    assert_eq!(integer(MATH_ROUND, 2.5), Ok("3".into()));
    assert_eq!(integer(MATH_ROUND, -2.5), Ok("-2".into()));
    assert_eq!(integer(MATH_ROUND, f64::NAN), Ok("0".into()));
    assert_eq!(integer(MATH_ROUND, 1e300), Ok(i64::MAX.to_string()));
    assert_eq!(integer(MATH_GET_EXPONENT, 8.0), Ok("3".into()));
    assert_eq!(integer(MATH_GET_EXPONENT, 0.0), Ok("-1023".into()));
    let drawn = float(MATH_RANDOM, 0.0, 0.0);
    assert!((0.0..1.0).contains(&drawn));
}

#[test]
fn bad_operands_fail_with_the_runtime_message() {
    assert_eq!(
        run(MATH_POW, Value::Nil, Value::Int(1)),
        Err("Math: esperava número".into())
    );
    assert_eq!(
        math(&[Value::Nil]),
        Err("Math: código de operação não-inteiro".into())
    );
    assert_eq!(float(MATH_POW, 2.0, 0.5), 2f64.sqrt());
    assert!(matches!(run(3, Value::Int(4), Value::Nil), Ok(Value::Float(x)) if x == 2.0));
}
