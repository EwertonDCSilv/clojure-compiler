//! The `java.lang` Throwable family of the host registry (#325): `Throwable`,
//! the `Exception` and `RuntimeException` branches the native runtime throws,
//! the `Error` branch with `ThreadDeath` (#1002) and `StackOverflowError`
//! (#1100),
//! `clojure.lang.ExceptionInfo`, the reflective-operation exceptions and
//! `StackTraceElement`.
//!
//! [`throwable_class`] builds the plain members of the family, which the
//! `java.io`, `java.nio` and `java.util` modules use for their own exceptions.
//! Every class here is constructed by the compiled core's `throwable` family
//! (`__cljn-host-new-throwable-<n>`) unless it states its own constructors.

use super::HostClass;

/// A class of the Throwable family (#325): constructors `()`, `(message)` or
/// `(cause)`, and `(message cause)`; the members are inherited from `Throwable`.
pub const fn throwable_class(name: &'static str, superclass: &'static str) -> HostClass {
    HostClass {
        name,
        constructors: &[0, 1, 2],
        statics: &[],
        fields: &[],
        methods: &[],
        superclass: Some(superclass),
        constructor_family: Some("throwable"),
    }
}

/// `java.lang.Throwable`, the root of the exception hierarchy over native host
/// `getStackTrace` is an empty Object[] (#1292): native frames are not reported, and
/// `getStackTrace` is empty: native frames are not reported, and
/// `setStackTrace` (#1230) accepts and discards the frames it is given.
const THROWABLE: HostClass = HostClass {
    name: "java.lang.Throwable",
    constructors: &[0, 1, 2],
    statics: &[],
    fields: &[],
    methods: &[
        ("getMessage", 0),
        ("getCause", 0),
        ("getStackTrace", 0),
        ("setStackTrace", 1),
    ],
    superclass: None,
    constructor_family: Some("throwable"),
};

/// `java.lang.ArithmeticException`: only `()` and `(message)`, as on the JVM.
const ARITHMETIC_EXCEPTION: HostClass = HostClass {
    constructors: &[0, 1],
    ..throwable_class(
        "java.lang.ArithmeticException",
        "java.lang.RuntimeException",
    )
};

/// `clojure.lang.ExceptionInfo`, the class of `ex-info`: `(message data)` and
/// `(message data cause)`, and `getData`.
const EXCEPTION_INFO: HostClass = HostClass {
    name: "clojure.lang.ExceptionInfo",
    constructors: &[2, 3],
    statics: &[],
    fields: &[],
    methods: &[("getData", 0)],
    superclass: Some("java.lang.RuntimeException"),
    constructor_family: None,
};

/// `java.lang.StackTraceElement`: `(class method file line)` and its readers
/// (#325); values are constructed by library code, never by native frames.
const STACK_TRACE_ELEMENT: HostClass = HostClass {
    name: "java.lang.StackTraceElement",
    constructors: &[4],
    statics: &[],
    fields: &[],
    methods: &[
        ("getClassName", 0),
        ("getMethodName", 0),
        ("getFileName", 0),
        ("getLineNumber", 0),
    ],
    superclass: None,
    constructor_family: None,
};

/// `java.lang.NumberFormatException`, thrown by `Integer/parseInt` and
/// `Long/parseLong` (#326): `()` and `(message)`, as on the JVM.
const NUMBER_FORMAT_EXCEPTION: HostClass = HostClass {
    constructors: &[0, 1],
    ..throwable_class(
        "java.lang.NumberFormatException",
        "java.lang.IllegalArgumentException",
    )
};

/// The Throwable family of the registry, roots before subclasses.
pub static CLASSES: [HostClass; 30] = [
    THROWABLE,
    throwable_class("java.lang.Exception", "java.lang.Throwable"),
    throwable_class("java.lang.RuntimeException", "java.lang.Exception"),
    // The interrupt that schema.macros' `try-catchall` rethrows (#1345).
    throwable_class("java.lang.InterruptedException", "java.lang.Exception"),
    // The Error branch, which test.check's properties rethrow (#1002).
    throwable_class("java.lang.Error", "java.lang.Throwable"),
    HostClass {
        constructors: &[0],
        ..throwable_class("java.lang.ThreadDeath", "java.lang.Error")
    },
    // The other Error schema.macros' `try-catchall` rethrows (#1345).
    throwable_class("java.lang.LinkageError", "java.lang.Error"),
    // The failed static initializer fipp.util's `instant-supported?` catches (#1346).
    throwable_class(
        "java.lang.ExceptionInInitializerError",
        "java.lang.LinkageError",
    ),
    // Thrown when generated code exhausts the native stack (#1100).
    throwable_class("java.lang.VirtualMachineError", "java.lang.Error"),
    throwable_class(
        "java.lang.StackOverflowError",
        "java.lang.VirtualMachineError",
    ),
    throwable_class(
        "java.lang.IllegalArgumentException",
        "java.lang.RuntimeException",
    ),
    // Thrown by a call with an argument count no arity accepts (#1064).
    throwable_class(
        "clojure.lang.ArityException",
        "java.lang.IllegalArgumentException",
    ),
    throwable_class(
        "java.lang.IllegalStateException",
        "java.lang.RuntimeException",
    ),
    // Thrown by tools.reader's syntax-quote of an unknown collection (#902).
    throwable_class(
        "java.lang.UnsupportedOperationException",
        "java.lang.RuntimeException",
    ),
    // Thrown by `reset-meta!`/`alter-meta!` on a value that is not a reference (#903).
    throwable_class("java.lang.ClassCastException", "java.lang.RuntimeException"),
    // Thrown by a `$n` replacement naming a group the pattern lacks (#357).
    throwable_class(
        "java.lang.IndexOutOfBoundsException",
        "java.lang.RuntimeException",
    ),
    // Thrown by `aget`/`aset` outside a byte array (#452).
    throwable_class(
        "java.lang.StringIndexOutOfBoundsException",
        "java.lang.IndexOutOfBoundsException",
    ),
    throwable_class(
        "java.lang.ArrayIndexOutOfBoundsException",
        "java.lang.IndexOutOfBoundsException",
    ),
    // Thrown by `System/arraycopy` between arrays of different types (#1078).
    throwable_class(
        "java.lang.ArrayStoreException",
        "java.lang.RuntimeException",
    ),
    // Thrown by `java.util.Arrays/copyOf` with a negative length (#1130).
    throwable_class(
        "java.lang.NegativeArraySizeException",
        "java.lang.RuntimeException",
    ),
    // Thrown by `bigint`/`biginteger` of nil (ADR-0027, #911).
    throwable_class(
        "java.lang.NullPointerException",
        "java.lang.RuntimeException",
    ),
    ARITHMETIC_EXCEPTION,
    EXCEPTION_INFO,
    STACK_TRACE_ELEMENT,
    NUMBER_FORMAT_EXCEPTION,
    throwable_class(
        "java.lang.ReflectiveOperationException",
        "java.lang.Exception",
    ),
    throwable_class(
        "java.lang.ClassNotFoundException",
        "java.lang.ReflectiveOperationException",
    ),
    // What `deref` of a failed single-threaded `future` throws (#432).
    throwable_class(
        "java.util.concurrent.ExecutionException",
        "java.lang.Exception",
    ),
    // What a transient used after `persistent!` throws (#1360).
    throwable_class(
        "java.lang.IncompatibleClassChangeError",
        "java.lang.LinkageError",
    ),
    throwable_class(
        "java.lang.IllegalAccessError",
        "java.lang.IncompatibleClassChangeError",
    ),
];

#[cfg(test)]
#[path = "../../tests/unit/host_classes/throwables/mod.rs"]
mod tests;
