//! `java.io` stream views over the native `cljn.io` handles (ADR-0021 slice 6b,
//! #413).
//!
//! The views add no stream implementation of their own: a `ByteArrayInputStream`
//! is a native byte input stream, a `ByteArrayOutputStream` a native byte output
//! stream, and `type` names those classes (`runtime/105_class_hierarchy.c`). A
//! `PushbackInputStream` is a host object over another input stream with its
//! pushed-back bytes. `InputStreamReader` decodes the remaining bytes as UTF-8
//! into a string reader. The one-argument `PushbackReader` is the native reader
//! itself, and the sized constructor wraps it with a UTF-16 buffer (#827).
//! `clojure.lang.LineNumberingPushbackReader` (#906) wraps a native reader with
//! the JVM's line and column counting; `BufferedReader` is only a class value.
//! `OutputStreamWriter` is the byte output stream itself, whose writes append
//! UTF-8.
//!
//! The runtime is single-threaded (ADR-0023), so a pipe has no buffer limit
//! (#432): a `PipedOutputStream` is a native byte output stream, and a
//! `PipedInputStream` is a host object that reads, once `.connect`ed, the bytes
//! written to it. `type` of the output side names `ByteArrayOutputStream`.
//!
//! A `java.io.File` (#431) is a host object over its normalized path; its
//! members read the native file system and `instance? java.io.Closeable` is a
//! predicate over every closeable native value (`clojure-analyzer/src/type_names.rs`). The compiled core implements every member (`__cljn-host-*`).

use super::{throwable_class, HostClass};

/// A class whose only native constructors and members are the given ones.
const fn stream_class(
    name: &'static str,
    constructors: &'static [usize],
    methods: &'static [(&'static str, usize)],
    superclass: Option<&'static str>,
) -> HostClass {
    HostClass {
        name,
        constructors,
        statics: &[],
        fields: &[],
        methods,
        superclass,
        constructor_family: None,
    }
}

/// `java.io.File` over a native path string (#431): the members Ring uses,
/// over the file-system primitives behind `cljn.io`, and the separator fields;
/// `createTempFile` and `toPath` serve rewrite-clj's test files (#970).
const FILE: HostClass = HostClass {
    name: "java.io.File",
    constructors: &[1, 2],
    statics: &[("createTempFile", 2), ("createTempFile", 3)],
    fields: &["separator", "separatorChar"],
    methods: &[
        ("getPath", 0),
        ("getName", 0),
        ("getParent", 0),
        ("getAbsolutePath", 0),
        ("getCanonicalPath", 0),
        ("exists", 0),
        ("isDirectory", 0),
        ("isFile", 0),
        ("length", 0),
        ("lastModified", 0),
        ("delete", 0),
        ("listFiles", 0),
        ("toPath", 0),
    ],
    superclass: None,
    constructor_family: None,
};

/// Root of the registered byte input streams.
const INPUT_STREAM: &str = "java.io.InputStream";
/// Root of the registered byte output streams.
const OUTPUT_STREAM: &str = "java.io.OutputStream";
/// Root of the registered character readers.
const READER: &str = "java.io.Reader";
/// `java.io.IOException`, named by the classes below.
const IO_EXCEPTION: &str = "java.io.IOException";

/// The `java.io` classes of the registry, roots before subclasses.
pub static CLASSES: [HostClass; 19] = [
    stream_class(
        INPUT_STREAM,
        &[],
        &[("read", 0), ("read", 1), ("close", 0)],
        None,
    ),
    stream_class(
        "java.io.ByteArrayInputStream",
        &[1],
        &[],
        Some(INPUT_STREAM),
    ),
    stream_class(
        "java.io.PushbackInputStream",
        &[1],
        &[("unread", 1)],
        Some(INPUT_STREAM),
    ),
    stream_class(
        OUTPUT_STREAM,
        &[],
        &[("write", 1), ("flush", 0), ("close", 0)],
        None,
    ),
    stream_class(
        "java.io.ByteArrayOutputStream",
        &[0, 1],
        &[("toByteArray", 0)],
        Some(OUTPUT_STREAM),
    ),
    // The single-threaded pipe of ring.util.io/piped-input-stream (#432).
    stream_class(
        "java.io.PipedInputStream",
        &[0],
        &[("connect", 1)],
        Some(INPUT_STREAM),
    ),
    stream_class("java.io.PipedOutputStream", &[0], &[], Some(OUTPUT_STREAM)),
    FILE,
    stream_class(READER, &[], &[("close", 0)], None),
    stream_class("java.io.InputStreamReader", &[1, 2], &[], Some(READER)),
    stream_class(
        "java.io.PushbackReader",
        &[1, 2],
        // The char[] reads and pushbacks of clojure.data.json (#1313).
        &[("read", 0), ("read", 3), ("unread", 1), ("unread", 3)],
        Some(READER),
    ),
    // The JVM's line-counting reader over a native reader (#906).
    stream_class(
        "clojure.lang.LineNumberingPushbackReader",
        &[1],
        &[
            ("getLineNumber", 0),
            ("getColumnNumber", 0),
            ("readLine", 0),
        ],
        Some("java.io.PushbackReader"),
    ),
    // A class value only: no native reader is a BufferedReader (#906).
    stream_class("java.io.BufferedReader", &[], &[], Some(READER)),
    stream_class(
        "java.io.OutputStreamWriter",
        &[1, 2],
        &[],
        Some("java.io.Writer"),
    ),
    // The writer itself, with the print members clojure.data.json uses (#1315).
    stream_class(
        "java.io.PrintWriter",
        &[1],
        &[("print", 1), ("println", 0), ("println", 1)],
        Some("java.io.Writer"),
    ),
    throwable_class(IO_EXCEPTION, "java.lang.Exception"),
    throwable_class("java.io.EOFException", IO_EXCEPTION),
    // A run-time `require` of a namespace outside the program (#1288).
    throwable_class("java.io.FileNotFoundException", IO_EXCEPTION),
    // `(String. bytes name)` with a charset name other than UTF-8 (#452).
    throwable_class("java.io.UnsupportedEncodingException", IO_EXCEPTION),
];

#[cfg(test)]
#[path = "../../tests/unit/host_classes/java_io/mod.rs"]
mod tests;
