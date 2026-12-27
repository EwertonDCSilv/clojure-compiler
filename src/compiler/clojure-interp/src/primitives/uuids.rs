//! The runtime's UUID primitives (`runtime/98_host_objects.c`), which the
//! compiled core's `UUID/fromString` and `UUID/randomUUID` call (#1281).
//!
//! `__cljn-uuid-parse` applies the lenient JDK 21 `UUID.fromString` grammar
//! the runtime applies: at most 36 UTF-16 units, exactly four dashes, and
//! five groups that each parse as `Long.parseLong(group, 16)`, with an
//! optional `+`, whose low 32, 16, 16, 16 and 48 bits form the UUID. It
//! gives the canonical lower-case text, or the pair `[class-code message]`
//! of the JVM's exception, as the runtime does. `__cljn-random-uuid` gives
//! the text of a version-4 UUID whose random bits come from the operating
//! system (`/dev/urandom`), as the runtime's getentropy(3) does.
//!
//! INVARIANT: the grammar and messages match `cljn_uuid_parse`; a change
//! there must change this module too.

use super::install_fn;
use crate::Interp;
use clojure_value::{PVec, Value};
use std::cell::Cell;
use std::io::Read;

thread_local! {
    /// Per-thread SplitMix64 state, seeded on first use.
    static RANDOM_STATE: Cell<Option<u64>> = const { Cell::new(None) };
}

/// The largest UUID text `UUID.fromString` accepts, in UTF-16 units.
const MAX_TEXT_UNITS: usize = 36;
/// Bit width of each dash-separated group, most significant first.
const GROUP_BITS: [u32; 5] = [32, 16, 16, 16, 48];
/// Class code of an IllegalArgumentException failure.
const ILLEGAL_ARGUMENT: i64 = 0;
/// Class code of a NumberFormatException failure.
const NUMBER_FORMAT: i64 = 1;

/// Installs the UUID primitives.
pub(super) fn install(it: &mut Interp) {
    install_fn(it, "__cljn-random-unit", |_| {
        random_unit().map(Value::Float)
    });
    install_fn(it, "__cljn-uuid-parse", |args| match args {
        [Value::Str(text)] => Ok(parse(text)),
        _ => Err("__cljn-uuid-parse requer uma string".to_string()),
    });
    install_fn(it, "__cljn-random-uuid", |_| random_text().map(Value::str));
}

/// Draws a double from the thread's entropy-seeded SplitMix64 stream.
fn random_unit() -> Result<f64, String> {
    RANDOM_STATE.with(|slot| {
        let state = match slot.get() {
            Some(state) => state,
            None => {
                let mut bytes = [0; 8];
                std::fs::File::open("/dev/urandom")
                    .and_then(|mut source| source.read_exact(&mut bytes))
                    .map_err(|_| "rand: o sistema não forneceu bytes aleatórios".to_string())?;
                u64::from_ne_bytes(bytes)
            }
        };
        let next = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        slot.set(Some(next));
        let bits = (next ^ (next >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        Ok(((bits ^ (bits >> 31)) >> 11) as f64 / (1u64 << 53) as f64)
    })
}

/// Why a group does not parse, as `Long.parseLong` reports it.
#[derive(Debug, PartialEq)]
enum GroupError {
    /// The group is empty.
    Empty,
    /// The UTF-16 index of the offending unit.
    At(usize),
}

/// The canonical text of UUID `text`, or the failure pair.
fn parse(text: &str) -> Value {
    if text.encode_utf16().count() > MAX_TEXT_UNITS {
        return failure(ILLEGAL_ARGUMENT, "UUID string too large".to_string());
    }
    let groups: Vec<&str> = text.split('-').collect();
    if groups.len() != GROUP_BITS.len() {
        return failure(ILLEGAL_ARGUMENT, format!("Invalid UUID string: {text}"));
    }
    let mut bits: u128 = 0;
    for (group, width) in groups.into_iter().zip(GROUP_BITS) {
        let value = match parse_group(group) {
            Ok(value) => value,
            Err(GroupError::Empty) => return failure(NUMBER_FORMAT, String::new()),
            Err(GroupError::At(index)) => {
                return failure(
                    NUMBER_FORMAT,
                    format!("Error at index {index} in: \"{group}\""),
                )
            }
        };
        bits = (bits << width) | (u128::from(value) & ((1u128 << width) - 1));
    }
    Value::str(canonical(bits))
}

/// The failure pair `[class-code message]`.
fn failure(class_code: i64, message: String) -> Value {
    Value::Vector(PVec::from_iter([
        Value::Int(class_code),
        Value::str(message),
    ]))
}

/// Group `group` as JDK 21 `Long.parseLong(group, 16)` reads it: an optional
/// `+`, then hexadecimal digits up to `i64::MAX`. Every unit before the
/// offending one is ASCII, so its char index is its UTF-16 index.
fn parse_group(group: &str) -> Result<u64, GroupError> {
    let chars: Vec<char> = group.chars().collect();
    let digits = match chars.as_slice() {
        [] => return Err(GroupError::Empty),
        ['+'] => return Err(GroupError::At(1)),
        ['+', ..] => 1,
        [first, ..] if *first < '0' => return Err(GroupError::At(0)),
        _ => 0,
    };
    let mut value: u64 = 0;
    for (index, c) in chars.iter().enumerate().skip(digits) {
        value = c
            .to_digit(16)
            .filter(|_| c.is_ascii())
            .and_then(|digit| value.checked_mul(16)?.checked_add(u64::from(digit)))
            .filter(|&next| i64::try_from(next).is_ok())
            .ok_or(GroupError::At(index))?;
    }
    Ok(value)
}

/// The lower-case text of the 128 bits `bits`, in groups of 8, 4, 4, 4 and
/// 12 digits.
fn canonical(bits: u128) -> String {
    let hex = format!("{bits:032x}");
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

/// The text of a version-4, IETF-variant UUID of the random `bytes`.
fn v4_text(mut bytes: [u8; 16]) -> String {
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    canonical(u128::from_be_bytes(bytes))
}

/// The text of a fresh random UUID, or the runtime's message when the
/// system supplies no random bytes.
fn random_text() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut bytes))
        .map_err(|_| {
            "java.util.UUID/randomUUID: o sistema não forneceu bytes aleatórios".to_string()
        })?;
    Ok(v4_text(bytes))
}

#[cfg(test)]
#[path = "../../tests/unit/uuids/mod.rs"]
mod tests;
