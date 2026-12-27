//! Unit tests for byte_arrays.rs.

use super::*;

fn octets(items: &[i64]) -> PVec {
    items.iter().map(|n| Value::Int(*n)).collect()
}

fn signed(bytes: &Value) -> Vec<i64> {
    byte_items(bytes)
        .expect("bytes")
        .iter()
        .map(|item| match item {
            Value::Int(n) => *n,
            other => panic!("not a Long: {other:?}"),
        })
        .collect()
}

#[test]
fn octets_become_signed_bytes_and_read_back_as_octets() {
    let bytes = bytes_of_octets(&octets(&[0, 127, 128, 255])).expect("octets");
    assert_eq!(signed(&bytes), [0, 127, -128, -1]);
    assert!(matches!(byte_at(&bytes, 3), Ok(Value::Int(-1))));
    assert_eq!(octet(&Value::Int(-1)), 255);
    assert!(byte_at(&bytes, 4).is_err());
}

#[test]
fn a_store_changes_the_array_in_place() {
    let bytes = bytes_of_octets(&octets(&[1, 2])).expect("octets");
    let alias = bytes.clone();
    assert!(matches!(store(&bytes, 0, 200), Ok(Value::Nil)));
    assert_eq!(signed(&alias), [-56, 2]);
    assert!(store(&bytes, 2, 1).is_err());
    assert!(store(&bytes, 0, 256).is_err());
}

#[test]
fn non_octets_and_other_values_are_rejected() {
    assert!(bytes_of_octets(&octets(&[256])).is_err());
    assert!(bytes_of_octets(&octets(&[-1])).is_err());
    assert!(byte_items(&Value::Int(1)).is_err());
}

#[test]
fn nth_get_and_contains_read_a_byte_array_by_index() {
    use crate::primitives::{collections::nth, contains, get};
    let bytes = bytes_of_octets(&octets(&[1, 254])).expect("octets");
    // As on the JVM, an item of a byte array is a Byte (#1364).
    let item = nth(&bytes, 1, None).expect("an item");
    assert!(numbers::is_byte(&item) && item == Value::Int(-2));
    assert!(matches!(nth(&bytes, 2, Some(Value::Nil)), Ok(Value::Nil)));
    assert!(nth(&bytes, 2, None).is_err());
    let first = get(&bytes, &Value::Int(0));
    assert!(numbers::is_byte(&first) && first == Value::Int(1));
    assert!(matches!(get(&bytes, &Value::Int(-1)), Value::Nil));
    assert!(contains(&bytes, &Value::Int(1)));
    assert!(!contains(&bytes, &Value::Int(2)));
}

#[test]
fn bytes_of_a_string_are_its_utf8_encoding() {
    assert_eq!(signed(&utf8_bytes("aé")), vec![97, -61, -87]);
    assert!(signed(&utf8_bytes("")).is_empty());
}

#[test]
fn unchecked_byte_keeps_the_low_eight_bits() {
    assert_eq!(truncated_byte(&Value::Int(200)), Ok(-56));
    assert_eq!(truncated_byte(&Value::Int(-129)), Ok(127));
    assert_eq!(truncated_byte(&Value::Float(-1.9)), Ok(-1));
    assert_eq!(truncated_byte(&Value::BigInt(256)), Ok(0));
    assert_eq!(truncated_byte(&numbers::boxed_byte(-3)), Ok(-3));
    assert_eq!(
        truncated_byte(&Value::str("1")),
        Err("unchecked-byte requer um número, não string".to_string())
    );
}

#[test]
fn only_a_boxed_byte_is_a_byte() {
    assert!(numbers::is_byte(&numbers::boxed_byte(1)));
    assert!(!numbers::is_byte(&Value::Int(1)));
}

#[test]
fn the_items_of_a_byte_array_are_bytes() {
    let bytes = octet_array(&[1, 255]);
    let items = super::super::host_objects::array_items(&bytes).expect("an array");
    assert!(items.iter().all(numbers::is_byte));
    assert_eq!(items.get(1), Some(&Value::Int(-1)));
}
