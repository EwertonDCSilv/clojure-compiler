//! `java.util` classes of ring.util.codec (#452, #453): the `Base64` basic
//! encoder and decoder and `StringTokenizer`, and `Arrays/copyOf` (#1130) and
//! `Arrays/copyOfRange` (#1259).
//!
//! Also registers the mutable LinkedList used by the tools.reader queue.
//!
//! `Base64/getEncoder` and `Base64/getDecoder` return `java.util.Base64$Encoder`
//! and `java.util.Base64$Decoder` host objects without slots; `.encode` and
//! `.decode` convert byte arrays with the basic alphabet and padding only (no
//! URL-safe or MIME variants). A `StringTokenizer` is a host object with slots
//! `[string delimiters position]` advanced by `.nextToken`. The compiled core
//! implements every member (`__cljn-host-*`). `java.util.UUID` is an emulated
//! JDK class (`emulated_jdk.rs`, #896).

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
pub static CLASSES: [HostClass; 9] = [
    static_class("java.util.Base64", &[("getEncoder", 0), ("getDecoder", 0)]),
    // `copyOf` of the native long, byte and Object arrays (#1130), and
    // `copyOfRange` of slingshot's throw context (#1259).
    static_class("java.util.Arrays", &[("copyOf", 2), ("copyOfRange", 3)]),
    method_class("java.util.Base64$Encoder", &[("encode", 1)]),
    method_class("java.util.Base64$Decoder", &[("decode", 1)]),
    HostClass {
        name: "java.util.StringTokenizer",
        // The one-argument constructor is emulated (`emulated_jdk.rs`, #976).
        constructors: &[1, 2],
        statics: &[],
        fields: &[],
        methods: &[("hasMoreTokens", 0), ("nextToken", 0)],
        superclass: Some("java.util.Enumeration"),
        constructor_family: None,
    },
    HostClass {
        name: "java.util.Iterator",
        constructors: &[],
        statics: &[],
        fields: &[],
        methods: &[("hasNext", 0), ("next", 0), ("remove", 0)],
        superclass: None,
        constructor_family: None,
    },
    // The accumulator of schema.spec.collection (#1345): a sequence of the
    // items `.add` appends, which `.iterator` walks.
    HostClass {
        name: "java.util.ArrayList",
        constructors: &[0, 1],
        statics: &[],
        fields: &[],
        methods: &[
            ("add", 1),
            ("add", 2),
            ("get", 1),
            ("set", 2),
            ("iterator", 0),
            ("isEmpty", 0),
            ("size", 0),
            ("toArray", 0),
            ("clear", 0),
            ("remove", 1),
        ],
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
