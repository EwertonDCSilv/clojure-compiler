//! `java.util` classes of ring.util.codec (#452, #453): the `Base64` basic
//! encoder and decoder and `StringTokenizer`, and `UUID/randomUUID` of
//! ring.middleware.session.memory (#747).
//!
//! Also registers the mutable LinkedList used by the tools.reader queue.
//!
//! `Base64/getEncoder` and `Base64/getDecoder` return `java.util.Base64$Encoder`
//! and `java.util.Base64$Decoder` host objects without slots; `.encode` and
//! `.decode` convert byte arrays with the basic alphabet and padding only (no
//! URL-safe or MIME variants). A `StringTokenizer` is a host object with slots
//! `[string delimiters position]` advanced by `.nextToken`. The compiled core
//! implements every member (`__cljn-host-*`). A `UUID` is the host object of
//! `#uuid` literals (#91); `randomUUID` fills its slot 0 with version-4 text
//! from the runtime's OS entropy source.

use super::{static_class, throwable_class, HostClass};

/// A slotless host class with only the instance methods `methods`.
const fn method_class(name: &'static str, methods: &'static [(&'static str, usize)]) -> HostClass {
    HostClass {
        name,
        constructors: &[],
        statics: &[],
        fields: &[],
        methods,
        superclass: None,
        constructor_family: None,
    }
}

/// The `java.util` members of the registry, roots before subclasses.
pub(super) static CLASSES: [HostClass; 7] = [
    static_class("java.util.Base64", &[("getEncoder", 0), ("getDecoder", 0)]),
    method_class("java.util.Base64$Encoder", &[("encode", 1)]),
    method_class("java.util.Base64$Decoder", &[("decode", 1)]),
    static_class("java.util.UUID", &[("randomUUID", 0)]),
    HostClass {
        name: "java.util.StringTokenizer",
        constructors: &[2],
        statics: &[],
        fields: &[],
        methods: &[("hasMoreTokens", 0), ("nextToken", 0)],
        superclass: None,
        constructor_family: None,
    },
    HostClass {
        name: "java.util.LinkedList",
        constructors: &[0],
        statics: &[],
        fields: &[],
        methods: &[("addAll", 2), ("remove", 1)],
        superclass: None,
        constructor_family: None,
    },
    throwable_class(
        "java.util.NoSuchElementException",
        "java.lang.RuntimeException",
    ),
];

#[cfg(test)]
#[path = "../../tests/unit/host_classes/java_util/mod.rs"]
mod tests;
