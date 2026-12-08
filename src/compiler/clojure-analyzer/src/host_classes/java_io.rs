//! `java.io` stream views over the native `cljn.io` handles (ADR-0021 slice 6b,
//! #413).
//!
//! The views add no stream implementation of their own: a `ByteArrayInputStream`
//! is a native byte input stream, a `ByteArrayOutputStream` a native byte output
//! stream, and `type` names those classes (`runtime/105_class_hierarchy.c`). A
//! `PushbackInputStream` is a host object over another input stream with its
//! pushed-back bytes. `InputStreamReader` decodes the remaining bytes as UTF-8
//! into a string reader, `PushbackReader` is the native reader itself and
//! `OutputStreamWriter` is the byte output stream itself, whose writes append
//! UTF-8.
//!
//! The runtime is single-threaded (ADR-0023), so a pipe has no buffer limit
//! (#432): a `PipedOutputStream` is a native byte output stream, and a
//! `PipedInputStream` is a host object that reads, once `.connect`ed, the bytes
//! written to it. `type` of the output side names `ByteArrayOutputStream`. The compiled core implements every member (`__cljn-host-*`).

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

const INPUT_STREAM: &str = "java.io.InputStream";
const OUTPUT_STREAM: &str = "java.io.OutputStream";
const READER: &str = "java.io.Reader";
const IO_EXCEPTION: &str = "java.io.IOException";

/// The `java.io` classes of the registry, roots before subclasses.
pub(super) static CLASSES: [HostClass; 13] = [
    stream_class(INPUT_STREAM, &[], &[("read", 0), ("close", 0)], None),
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
    stream_class(READER, &[], &[("close", 0)], None),
    stream_class("java.io.InputStreamReader", &[1, 2], &[], Some(READER)),
    stream_class("java.io.PushbackReader", &[1], &[], Some(READER)),
    stream_class(
        "java.io.OutputStreamWriter",
        &[1, 2],
        &[],
        Some("java.io.Writer"),
    ),
    throwable_class(IO_EXCEPTION, "java.lang.Exception"),
    throwable_class("java.io.EOFException", IO_EXCEPTION),
];
