//! `java.nio` byte buffers and stream channels over the native byte streams
//! (ADR-0021 slice 6c, #422).
//!
//! A `ByteBuffer` is a `java.nio.HeapByteBuffer` host object with slots
//! `[bytes position limit]`; there are no direct buffers, byte orders or marks.
//! `Channels/newChannel` wraps a native byte output stream as a writable channel
//! or an input stream as a readable one, both host objects whose slot 0 is the
//! stream, and `Channels/newInputStream` returns that stream. The compiled core
//! implements every member (`__cljn-host-*`).
//!
//! `Charset/forName` supports only UTF-8 (#452): it returns a `sun.nio.cs.UTF_8`
//! host object whose slot 0 is the canonical name, and any other name throws
//! `UnsupportedCharsetException`, where the JVM supports every installed charset.

use super::{marker_class, static_class, throwable_class, HostClass};

/// `java.nio.ByteBuffer`, named by the classes below.
const BYTE_BUFFER: &str = "java.nio.ByteBuffer";
/// The writable byte-channel interface.
const WRITABLE_CHANNEL: &str = "java.nio.channels.WritableByteChannel";
/// The readable byte-channel interface.
const READABLE_CHANNEL: &str = "java.nio.channels.ReadableByteChannel";
/// `java.nio.charset.Charset`, named by the classes below.
const CHARSET: &str = "java.nio.charset.Charset";

/// The `java.nio` classes of the registry, roots before subclasses.
pub(super) static CLASSES: [HostClass; 10] = [
    HostClass {
        name: BYTE_BUFFER,
        constructors: &[],
        statics: &[("wrap", 1), ("allocate", 1)],
        fields: &[],
        methods: &[
            ("capacity", 0),
            ("position", 0),
            ("limit", 0),
            ("remaining", 0),
            ("hasRemaining", 0),
        ],
        superclass: None,
        constructor_family: None,
    },
    marker_class("java.nio.HeapByteBuffer", Some(BYTE_BUFFER)),
    static_class(
        "java.nio.channels.Channels",
        &[("newChannel", 1), ("newInputStream", 1)],
    ),
    HostClass {
        name: WRITABLE_CHANNEL,
        constructors: &[],
        statics: &[],
        fields: &[],
        methods: &[("write", 1), ("close", 0)],
        superclass: None,
        constructor_family: None,
    },
    HostClass {
        name: READABLE_CHANNEL,
        constructors: &[],
        statics: &[],
        fields: &[],
        methods: &[("close", 0)],
        superclass: None,
        constructor_family: None,
    },
    marker_class(
        "java.nio.channels.Channels$WritableByteChannelImpl",
        Some(WRITABLE_CHANNEL),
    ),
    marker_class(
        "java.nio.channels.Channels$ReadableByteChannelImpl",
        Some(READABLE_CHANNEL),
    ),
    static_class(CHARSET, &[("forName", 1)]),
    marker_class("sun.nio.cs.UTF_8", Some(CHARSET)),
    throwable_class(
        "java.nio.charset.UnsupportedCharsetException",
        "java.lang.IllegalArgumentException",
    ),
];
