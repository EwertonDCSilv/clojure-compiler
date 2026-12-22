//! Exception values of the bootstrap interpreter (#921).
//!
//! A macro body can construct, throw and catch exceptions at build time. A
//! [`Thrown`] records what the interpreter needs to match a `catch` clause and
//! to answer `ex-message`, `ex-data` and `ex-cause`: the JVM class name, the
//! message, the `ex-info` data map and the cause. There is no stack trace.

use crate::Value;
use std::rc::Rc;

/// A constructed exception: an instance of a JVM `Throwable` class.
pub struct Thrown {
    /// The fully qualified JVM class name, such as `java.lang.Exception`.
    pub class: Rc<str>,
    /// The message, or `None` for an exception built without one.
    pub message: Option<Rc<str>>,
    /// The `ex-info` data map, or nil for any other exception.
    pub data: Value,
    /// The cause exception, or nil.
    pub cause: Value,
}

impl Thrown {
    /// The JVM `toString` text: `class: message`, with the data map of an
    /// `ex-info` appended, or the class alone without a message.
    pub fn describe(&self) -> String {
        let mut text = self.class.to_string();
        if let Some(message) = &self.message {
            text.push_str(": ");
            text.push_str(message);
        }
        if !matches!(self.data, Value::Nil) {
            text.push(' ');
            text.push_str(&crate::pr_str(&self.data));
        }
        text
    }
}

#[cfg(test)]
#[path = "../tests/unit/exception/mod.rs"]
mod tests;
