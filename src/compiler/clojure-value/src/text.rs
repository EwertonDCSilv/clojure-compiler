//! The text of an interpreter string, with its UTF-16 facts (#1361).
//!
//! A [`Text`] is shared, immutable UTF-8 text under the surrogate-escape
//! encoding of [`crate::utf16`], plus whether it is ASCII and how many
//! UTF-16 units it holds, both computed once when the text is built. `count`
//! of any string and indexing of an ASCII string are therefore O(1), as the
//! runtime's `Str` with its ASCII mark and unit count makes them; indexing
//! other text walks it, without allocating.
//!
//! [`Text::push_str`] appends in place while the text is not shared, so a
//! `StringBuilder` that owns its text appends in amortized time
//! proportional to the addition; a shared text is copied once first.
//!
//! INVARIANT: `ascii` and `units` always describe `text`: every constructor
//! and [`Text::push_str`] update them together.

use crate::utf16;
use std::borrow::{Borrow, Cow};
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::rc::Rc;

/// Shared string text with its ASCII mark and UTF-16 unit count.
#[derive(Clone)]
pub struct Text(Rc<Body>);

/// The text and the facts [`Text`] keeps about it.
#[derive(Clone)]
struct Body {
    text: String,
    ascii: bool,
    units: usize,
}

impl Body {
    /// The body of `text`, measuring it once.
    fn of(text: String) -> Self {
        let ascii = text.is_ascii();
        let units = match ascii {
            true => text.len(),
            false => utf16::unit_count(&text),
        };
        Body { text, ascii, units }
    }
}

impl Text {
    /// The number of UTF-16 units of the text, in O(1).
    pub fn unit_count(&self) -> usize {
        self.0.units
    }

    /// Whether the text is ASCII, in O(1).
    pub fn is_ascii(&self) -> bool {
        self.0.ascii
    }

    /// The UTF-16 unit at `index` as a character value: O(1) for ASCII
    /// text, else a walk of the text that does not allocate.
    pub fn unit_at(&self, index: usize) -> Option<char> {
        match self.0.ascii {
            true => self.0.text.as_bytes().get(index).map(|&b| char::from(b)),
            false => utf16::unit_at(&self.0.text, index),
        }
    }

    /// The text as a string slice.
    pub fn as_str(&self) -> &str {
        &self.0.text
    }

    /// Appends `addition`, joining a high and a low surrogate escape that
    /// meet at the seam (see [`utf16::joined`]). In place, in time
    /// proportional to `addition`, unless the text is shared, which copies it
    /// once first.
    pub fn push_str(&mut self, addition: &str) {
        let body = Rc::make_mut(&mut self.0);
        let seam_escape = body.text.chars().next_back().and_then(utf16::escaped_unit);
        let added_escape = addition.chars().next().and_then(utf16::escaped_unit);
        if seam_escape.is_some() && added_escape.is_some() {
            let joined = utf16::joined(&format!("{}{addition}", body.text)).into_owned();
            *body = Body::of(joined);
            return;
        }
        body.ascii &= addition.is_ascii();
        body.units += utf16::unit_count(addition);
        body.text.push_str(addition);
    }

    /// Whether `a` and `b` share one text allocation.
    pub fn ptr_eq(a: &Text, b: &Text) -> bool {
        Rc::ptr_eq(&a.0, &b.0)
    }
}

impl Deref for Text {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0.text
    }
}

impl AsRef<str> for Text {
    fn as_ref(&self) -> &str {
        &self.0.text
    }
}

impl Borrow<str> for Text {
    fn borrow(&self) -> &str {
        &self.0.text
    }
}

impl From<String> for Text {
    fn from(text: String) -> Self {
        Text(Rc::new(Body::of(text)))
    }
}

impl From<&str> for Text {
    fn from(text: &str) -> Self {
        Text::from(text.to_owned())
    }
}

impl From<&String> for Text {
    fn from(text: &String) -> Self {
        Text::from(text.clone())
    }
}

impl From<Box<str>> for Text {
    fn from(text: Box<str>) -> Self {
        Text::from(String::from(text))
    }
}

impl From<Rc<str>> for Text {
    fn from(text: Rc<str>) -> Self {
        Text::from(&*text)
    }
}

impl From<&Rc<str>> for Text {
    fn from(text: &Rc<str>) -> Self {
        Text::from(&**text)
    }
}

impl From<Cow<'_, str>> for Text {
    fn from(text: Cow<'_, str>) -> Self {
        Text::from(text.into_owned())
    }
}

impl From<char> for Text {
    fn from(c: char) -> Self {
        Text::from(c.to_string())
    }
}

impl From<&Text> for Rc<str> {
    fn from(text: &Text) -> Self {
        Rc::from(text.as_str())
    }
}

impl From<Text> for Rc<str> {
    fn from(text: Text) -> Self {
        Rc::from(text.as_str())
    }
}

impl From<Text> for String {
    fn from(text: Text) -> Self {
        text.as_str().to_owned()
    }
}

impl PartialEq for Text {
    fn eq(&self, other: &Text) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for Text {}

impl PartialEq<str> for Text {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for Text {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialOrd for Text {
    fn partial_cmp(&self, other: &Text) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Text {
    fn cmp(&self, other: &Text) -> std::cmp::Ordering {
        self.as_str().cmp(other.as_str())
    }
}

impl Hash for Text {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

impl fmt::Debug for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
#[path = "../tests/unit/text/mod.rs"]
mod tests;
