//! Character output targets of the bootstrap interpreter (#1195).
//!
//! A [`Writer`] is the value of `*out*` and `*err*`, and of the string
//! writers `cljn.io/string-writer` makes, and the byte output streams of
//! `ByteArrayOutputStream.` (#1363). The printing functions write to
//! the Writer `*out*` holds now, so `(binding [*out* *err*] ...)` sends the
//! body's output to the error stream, as on the JVM. A Writer compares by
//! identity.

use std::cell::RefCell;

/// An output target, `java.io.Writer` on the JVM.
pub enum Writer {
    /// The program's standard output, the root of `*out*`.
    Stdout,
    /// The program's standard error, the root of `*err*`.
    Stderr,
    /// An in-memory buffer, `java.io.StringWriter` on the JVM.
    Buffer(RefCell<String>),
    /// An in-memory byte buffer, `java.io.ByteArrayOutputStream` on the JVM:
    /// text written to it is appended as UTF-8, as through the JVM's
    /// `OutputStreamWriter`, which the compiled core makes the stream itself.
    Bytes(RefCell<Vec<u8>>),
}

impl Writer {
    /// The JVM class name of the writer.
    pub fn class_name(&self) -> &'static str {
        match self {
            Writer::Stdout | Writer::Stderr => "java.io.PrintWriter",
            Writer::Buffer(_) => "java.io.StringWriter",
            Writer::Bytes(_) => "java.io.ByteArrayOutputStream",
        }
    }

    /// The text a string writer collected, or `None` for a stream.
    pub fn text(&self) -> Option<String> {
        match self {
            Writer::Buffer(text) => Some(text.borrow().clone()),
            Writer::Stdout | Writer::Stderr | Writer::Bytes(_) => None,
        }
    }

    /// The bytes a byte output stream collected, or `None` for another
    /// writer.
    pub fn bytes(&self) -> Option<Vec<u8>> {
        match self {
            Writer::Bytes(bytes) => Some(bytes.borrow().clone()),
            Writer::Stdout | Writer::Stderr | Writer::Buffer(_) => None,
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/writer/mod.rs"]
mod tests;
