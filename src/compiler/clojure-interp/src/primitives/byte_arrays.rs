//! The byte-array primitives of the compiled core in the bootstrap
//! interpreter (#1312).
//!
//! The compiled core builds `byte-array`, `aget`, `aset` and `aclone` of byte
//! arrays on the native runtime's `T_BYTES` primitives: `bytes-of-vec` and
//! `bytes->vec` convert from and to a vector of octets 0..255, `bget` reads
//! an octet and `__cljn-bset!` stores one in place. Here a byte array is a
//! `[B` host object whose slot 0 holds its bytes as signed Longs, so
//! `count`, `seq` and `vec` read it as the other native arrays
//! ([`super::host_objects::array_items`]) and give the JVM's signed bytes.
//!
//! `bytes->string` decodes the octets as UTF-8 (#1358), an invalid sequence
//! as U+FFFD where the runtime copies the raw bytes, and `valid-utf8?` tells
//! whether they are valid UTF-8.
//!
//! `unchecked-byte` returns the boxed `java.lang.Byte` of the truncated
//! value (#1364), as the runtime's immediate Byte, so `aget` of a byte array,
//! `byte` and `.byteValue` give Bytes, and `__cljn-byte?` holds only for a
//! Byte: `(aset bytes i 9)` fails as in compiled code and on the JVM. The
//! array keeps its items as signed Longs; `seq`, `vec` and `nth` box them
//! ([`super::host_objects::array_items`]).

use super::{install_fn, numbers};
use crate::Interp;
use clojure_value::{HostObject, PVec, Value};
use std::rc::Rc;

/// The class of a byte array.
pub(crate) const BYTE_ARRAY_CLASS: &str = "[B";

/// Installs the byte-array primitives into `it`.
pub(crate) fn install(it: &mut Interp) {
    install_fn(it, "bytes-of-vec", |a| match a {
        [Value::Vector(octets)] => bytes_of_octets(octets),
        _ => Err("bytes-of-vec requer um vetor de octetos".into()),
    });
    install_fn(it, "bytes->vec", |a| {
        let bytes = byte_items(one(a, "bytes->vec")?)?;
        Ok(Value::Vector(
            bytes.iter().map(|b| Value::Int(octet(b))).collect(),
        ))
    });
    // The compiled core's `bytes` primitive: the UTF-8 bytes of a string
    // (#1355), where the JVM's `bytes` casts a byte[].
    install_fn(it, "bytes", |a| match one(a, "bytes")? {
        Value::Str(text) => Ok(utf8_bytes(text)),
        _ => Err("bytes: esperava string".into()),
    });
    install_fn(it, "bytes->string", |a| {
        let octets = raw_bytes(one(a, "bytes->string")?)?;
        Ok(Value::str(String::from_utf8_lossy(&octets)))
    });
    install_fn(it, "valid-utf8?", |a| {
        let octets = raw_bytes(one(a, "valid-utf8?")?)?;
        Ok(Value::Bool(std::str::from_utf8(&octets).is_ok()))
    });
    install_fn(it, "bytes?", |a| {
        Ok(Value::Bool(byte_items(one(a, "bytes?")?).is_ok()))
    });
    install_fn(it, "bget", |a| match a {
        [bytes, Value::Int(index)] => byte_at(bytes, *index).map(|b| Value::Int(octet(&b))),
        _ => Err("bget requer bytes e um índice".into()),
    });
    install_fn(it, "__cljn-bset!", |a| match a {
        [bytes, Value::Int(index), Value::Int(value)] => store(bytes, *index, *value),
        _ => Err("__cljn-bset! requer bytes, um índice e um octeto".into()),
    });
    install_fn(it, "unchecked-byte", |a| {
        truncated_byte(one(a, "unchecked-byte")?).map(numbers::boxed_byte)
    });
    install_fn(it, "__cljn-byte?", |a| {
        Ok(Value::Bool(numbers::is_byte(one(a, "__cljn-byte?")?)))
    });
}

/// `(unchecked-byte x)`: the low 8 bits of integer `x`, or of a double
/// truncated toward zero, as the JVM's `(byte)` cast keeps them.
///
/// # Errors
///
/// When `x` is not a number.
fn truncated_byte(x: &Value) -> Result<i8, String> {
    match numbers::as_num(x) {
        Ok(numbers::Num::I(n)) => Ok(n as i8),
        Ok(numbers::Num::B(n)) => Ok(n as i8),
        Ok(numbers::Num::F(x)) => Ok(x as i64 as i8),
        Err(_) => Err(format!(
            "unchecked-byte requer um número, não {}",
            x.type_name()
        )),
    }
}

/// The single argument of native `name`.
fn one<'a>(args: &'a [Value], name: &str) -> Result<&'a Value, String> {
    match args {
        [value] => Ok(value),
        _ => Err(format!("{name} requer 1 argumento")),
    }
}

/// A byte array holding `octets`, each 0..255, as signed bytes.
///
/// # Errors
///
/// An item that is not an octet, as the runtime's `cljn_bytes_of_vec` rejects.
fn bytes_of_octets(octets: &PVec) -> Result<Value, String> {
    let signed = octets
        .iter()
        .map(|item| match item {
            Value::Int(n @ 0..=255) => Ok(Value::Int(i64::from(*n as u8 as i8))),
            _ => Err("bytes: byte fora de 0..255".to_string()),
        })
        .collect::<Result<PVec, String>>()?;
    Ok(byte_array(signed))
}

/// The byte array of the signed bytes `signed`.
pub(super) fn byte_array(signed: PVec) -> Value {
    let object = HostObject::new(BYTE_ARRAY_CLASS, vec![Value::Vector(signed)]);
    Value::Host(Rc::new(object))
}

/// The byte array of `octets`.
pub(super) fn octet_array(octets: &[u8]) -> Value {
    byte_array(
        octets
            .iter()
            .map(|byte| Value::Int(i64::from(*byte as i8)))
            .collect(),
    )
}

/// The byte array of the UTF-8 encoding of `text`.
fn utf8_bytes(text: &str) -> Value {
    octet_array(text.as_bytes())
}

/// The signed bytes of byte array `value`.
///
/// # Errors
///
/// When `value` is not a byte array.
pub(super) fn byte_items(value: &Value) -> Result<PVec, String> {
    match value.unmeta() {
        Value::Host(object) if object.class == BYTE_ARRAY_CLASS => match object.slot(0) {
            Some(Value::Vector(items)) => Ok(items),
            _ => Err("bytes: campo inválido".into()),
        },
        _ => Err(format!("esperava bytes, não {}", value.type_name())),
    }
}

/// The octets of byte array `value`.
///
/// # Errors
///
/// When `value` is not a byte array.
pub(super) fn raw_bytes(value: &Value) -> Result<Vec<u8>, String> {
    Ok(byte_items(value)?.iter().map(|b| octet(b) as u8).collect())
}

/// The signed byte at `index` of byte array `bytes`.
///
/// # Errors
///
/// When `bytes` is not a byte array or `index` is out of range.
fn byte_at(bytes: &Value, index: i64) -> Result<Value, String> {
    let items = byte_items(bytes)?;
    usize::try_from(index)
        .ok()
        .and_then(|i| items.get(i).cloned())
        .ok_or_else(|| format!("bytes: índice {index} fora do intervalo"))
}

/// Stores octet `value` at `index` of byte array `bytes`, in place, and
/// returns nil, as the runtime's `cljn_bset` does.
///
/// # Errors
///
/// When `bytes` is not a byte array, `index` is out of range or `value` is
/// not an octet.
fn store(bytes: &Value, index: i64, value: i64) -> Result<Value, String> {
    let items = byte_items(bytes)?;
    let byte = u8::try_from(value).map_err(|_| format!("bytes: byte fora de 0..255: {value}"))?;
    let updated = usize::try_from(index)
        .ok()
        .and_then(|i| items.set(i, Value::Int(i64::from(byte as i8))))
        .ok_or_else(|| format!("bytes: índice {index} fora do intervalo"))?;
    if let Value::Host(object) = bytes.unmeta() {
        object.set_slot(0, Value::Vector(updated));
    }
    Ok(Value::Nil)
}

/// The octet 0..255 of signed byte `byte`.
///
/// INVARIANT: a byte array holds only Longs, as [`bytes_of_octets`] and
/// [`store`] build it, so the other arm is never taken.
fn octet(byte: &Value) -> i64 {
    match byte {
        Value::Int(n) => i64::from(*n as u8),
        _ => 0,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/byte_arrays/mod.rs"]
mod tests;
