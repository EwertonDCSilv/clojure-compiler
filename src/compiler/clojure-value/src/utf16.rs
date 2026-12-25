//! The UTF-16 view of interpreter text (#1283).
//!
//! The JVM's strings and characters are UTF-16 code units, so `count`, `nth`
//! and the `String` members count a character outside the BMP as two units,
//! and a string or a `char` may hold a lone surrogate half. An interpreter
//! string is Rust UTF-8 text and a character a Unicode scalar, which cannot
//! hold a surrogate. Each lone surrogate unit `U+D800 + k` is therefore
//! stored as the escape scalar `U+10F800 + k`, the last 2048 code points of
//! supplementary private-use plane 16. This module converts between text and
//! its units under that encoding, and joins a high and a low escape that
//! end up adjacent into the scalar they encode, as concatenating two Java
//! strings does.
//!
//! INVARIANT: text that this module builds never holds a high escape
//! immediately followed by a low escape. Text from the reader holds no
//! escape. A real character of `U+10F800..=U+10FFFF` reads as a surrogate
//! half, a documented limitation of this encoding.
//!
//! Output encodes an escape as `?`, as the JVM's UTF-8 encoder writes a lone
//! surrogate ([`printable`]).

use std::borrow::Cow;

/// The escape scalar of surrogate unit `U+D800`.
const ESCAPE_BASE: u32 = 0x10_F800;
/// The first surrogate unit.
const SURROGATE_BASE: u32 = 0xD800;
/// The number of surrogate units, high and low.
const SURROGATES: u32 = 0x800;

/// The character value of UTF-16 unit `unit`: the BMP scalar, or the escape
/// of a surrogate half.
pub fn unit_char(unit: u16) -> char {
    let code = u32::from(unit);
    let scalar = match code.checked_sub(SURROGATE_BASE) {
        Some(offset) if offset < SURROGATES => ESCAPE_BASE + offset,
        _ => code,
    };
    // INVARIANT: a non-surrogate unit is a BMP scalar, and an escape is a
    // scalar of plane 16.
    char::from_u32(scalar).unwrap_or(char::REPLACEMENT_CHARACTER)
}

/// The surrogate unit that `c` escapes, or `None` for any other character.
pub fn escaped_unit(c: char) -> Option<u16> {
    let offset = u32::from(c).checked_sub(ESCAPE_BASE)?;
    u16::try_from(SURROGATE_BASE + offset).ok()
}

/// The code of character `c` as the JVM's `(int c)`: an escaped surrogate's
/// unit, else its scalar value.
pub fn char_code(c: char) -> u32 {
    escaped_unit(c).map_or(u32::from(c), u32::from)
}

/// The UTF-16 units of `text`, an escape as its surrogate.
pub fn units(text: &str) -> Vec<u16> {
    let mut out = Vec::with_capacity(text.len());
    for c in text.chars() {
        match escaped_unit(c) {
            Some(unit) => out.push(unit),
            None => out.extend_from_slice(c.encode_utf16(&mut [0; 2])),
        }
    }
    out
}

/// The number of UTF-16 units of `text`.
pub fn unit_count(text: &str) -> usize {
    text.chars()
        .map(|c| match escaped_unit(c) {
            Some(_) => 1,
            None => c.len_utf16(),
        })
        .sum()
}

/// Each UTF-16 unit of `text` as a character value, as `(seq s)` gives them.
pub fn unit_chars(text: &str) -> Vec<char> {
    if text.is_ascii() {
        return text.chars().collect();
    }
    units(text).into_iter().map(unit_char).collect()
}

/// The UTF-16 unit at `index` of `text` as a character value.
pub fn unit_at(text: &str, index: usize) -> Option<char> {
    if text.is_ascii() {
        return text.as_bytes().get(index).map(|&b| char::from(b));
    }
    units(text).get(index).copied().map(unit_char)
}

/// The text of UTF-16 units `units`: each valid surrogate pair is its
/// scalar, and a lone half is its escape.
pub fn from_units(units: &[u16]) -> String {
    char::decode_utf16(units.iter().copied())
        .map(|decoded| decoded.unwrap_or_else(|lone| unit_char(lone.unpaired_surrogate())))
        .collect()
}

/// `text` with every adjacent high and low escape joined into the scalar
/// they encode; unchanged, without copying, when it holds no escape.
pub fn joined(text: &str) -> Cow<'_, str> {
    match text.chars().any(|c| escaped_unit(c).is_some()) {
        true => Cow::Owned(from_units(&units(text))),
        false => Cow::Borrowed(text),
    }
}

/// `text` as output encodes it: each escape, a lone surrogate, as `?`.
pub fn printable(text: &str) -> Cow<'_, str> {
    match text.chars().any(|c| escaped_unit(c).is_some()) {
        true => Cow::Owned(
            text.chars()
                .map(|c| escaped_unit(c).map_or(c, |_| '?'))
                .collect(),
        ),
        false => Cow::Borrowed(text),
    }
}

#[cfg(test)]
#[path = "../tests/unit/utf16/mod.rs"]
mod tests;
