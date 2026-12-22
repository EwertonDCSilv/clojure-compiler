//! The closed registry of basic JDK classes compiled natively (ADR-0021, #323).
//!
//! Each entry lists a class by fully qualified name with the constructors, static
//! members and instance methods that native code provides, by name and argument
//! count (the receiver of an instance method is not counted). The registry is
//! data only: `interop` lowers a registered member to a call of the compiled-core
//! function named by [`member_function`], which dispatches on the runtime type of
//! its receiver. Anything absent is rejected at build time (E0140/E0141). The
//! registry grows only through the delivery slices of epic #248; there is no
//! reflection and no class loading.

/// One supported host class.
#[derive(Debug)]
pub(crate) struct HostClass {
    /// Fully qualified class name, e.g. `java.lang.String`.
    pub(crate) name: &'static str,
    /// Supported constructor argument counts.
    pub(crate) constructors: &'static [usize],
    /// Supported static members as `(name, argument count)`.
    pub(crate) statics: &'static [(&'static str, usize)],
    /// Supported static fields, read as `Class/FIELD` in value position (#360).
    pub(crate) fields: &'static [&'static str],
    /// Supported instance methods as `(name, argument count without the receiver)`.
    pub(crate) methods: &'static [(&'static str, usize)],
    /// The registered superclass by fully qualified name, or `None` for a root.
    pub(crate) superclass: Option<&'static str>,
    /// Constructor family shared by several classes: `Some(family)` lowers
    /// `(Class. args)` to `__cljn-host-new-<family>-<n>` with the class name
    /// symbol as first argument; `None` gives each class its own functions.
    pub(crate) constructor_family: Option<&'static str>,
}

impl HostClass {
    /// The class name without its package, e.g. `String`.
    pub(crate) fn short_name(&self) -> &'static str {
        self.name.rsplit('.').next().unwrap_or(self.name)
    }

    /// Whether the short name resolves without `:import`, as for `java.lang` and
    /// Clojure's other default imports.
    fn implicitly_imported(&self) -> bool {
        DEFAULT_IMPORTS.contains(&self.name)
            || self
                .name
                .strip_prefix("java.lang.")
                .is_some_and(|rest| !rest.contains('.'))
    }

    /// Whether `name` denotes this class: its fully qualified name or, for an
    /// implicitly imported class, its short name.
    fn is_named(&self, name: &str) -> bool {
        self.name == name || (self.implicitly_imported() && self.short_name() == name)
    }
}

/// Classes outside `java.lang` that every Clojure namespace imports by default
/// (`clojure.lang.RT/DEFAULT_IMPORTS`).
const DEFAULT_IMPORTS: &[&str] = &[
    "clojure.lang.Compiler",
    "java.math.BigInteger",
    "java.math.BigDecimal",
];

/// `java.lang.String`: UTF-16 indexed members over native strings (ADR-0021 §5).
/// `(String. bytes)` and `(String. bytes charset)` decode UTF-8 (#452).
const STRING: HostClass = HostClass {
    name: "java.lang.String",
    constructors: &[1, 2],
    statics: &[],
    fields: &[],
    methods: &[
        ("length", 0),
        ("charAt", 1),
        ("substring", 1),
        ("substring", 2),
        ("indexOf", 1),
        ("indexOf", 2),
        ("lastIndexOf", 1),
        ("lastIndexOf", 2),
        ("regionMatches", 4),
        ("startsWith", 1),
        ("startsWith", 2),
        ("endsWith", 1),
        ("trim", 0),
        // Ring codec, request and response helpers (#434).
        ("replace", 2),
        ("replaceAll", 2),
        ("toLowerCase", 0),
        ("toUpperCase", 0),
        ("equalsIgnoreCase", 1),
        // UTF-8 bytes of ring.util.io/string-input-stream (#432).
        ("getBytes", 0),
        ("getBytes", 1),
        ("toString", 0),
        // ring.util.codec form decoding (#453).
        ("contains", 1),
    ],
    superclass: None,
    constructor_family: None,
};

/// `java.lang.StringBuilder`: a mutable native buffer with UTF-16 lengths and the
/// JVM capacity rule (ADR-0021, #324). `(StringBuilder. x)` takes a capacity or an
/// initial string.
const STRING_BUILDER: HostClass = HostClass {
    name: "java.lang.StringBuilder",
    constructors: &[0, 1],
    statics: &[],
    fields: &[],
    methods: &[
        ("append", 1),
        ("deleteCharAt", 1),
        ("setLength", 1),
        ("length", 0),
        ("toString", 0),
        ("capacity", 0),
    ],
    superclass: None,
    constructor_family: None,
};

/// A class of the Throwable family (#325): constructors `()`, `(message)` or
/// `(cause)`, and `(message cause)`; the members are inherited from `Throwable`.
const fn throwable_class(name: &'static str, superclass: &'static str) -> HostClass {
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
/// objects holding a message, a cause and, for `ExceptionInfo`, data (#325).
/// `getStackTrace` is empty: native frames are not reported.
const THROWABLE: HostClass = HostClass {
    name: "java.lang.Throwable",
    constructors: &[0, 1, 2],
    statics: &[],
    fields: &[],
    methods: &[("getMessage", 0), ("getCause", 0), ("getStackTrace", 0)],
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

/// A class registered only for static members (#326).
const fn static_class(name: &'static str, statics: &'static [(&'static str, usize)]) -> HostClass {
    HostClass {
        name,
        constructors: &[],
        statics,
        fields: &[],
        methods: &[],
        superclass: None,
        constructor_family: None,
    }
}

/// `java.lang.Math` statics with the JVM's long and double overloads
/// (ADR-0028 decision 8, #996), backed by libm through `cljn_math`.
const MATH: HostClass = HostClass {
    name: "java.lang.Math",
    constructors: &[],
    statics: &[
        ("floorDiv", 2),
        ("pow", 2),
        ("log", 1),
        ("log10", 1),
        ("exp", 1),
        ("sqrt", 1),
        ("floor", 1),
        ("ceil", 1),
        ("rint", 1),
        ("round", 1),
        ("signum", 1),
        ("scalb", 2),
        ("getExponent", 1),
        ("random", 0),
        ("abs", 1),
        ("max", 2),
        ("min", 2),
    ],
    fields: &["PI", "E"],
    methods: &[],
    superclass: None,
    constructor_family: None,
};

/// `java.lang.Integer`: decimal and radix parsing and the `byteValue`
/// truncation of ring.util.codec (#452), and the int range constants (#606).
/// Integers are fixnums, so `byteValue` applies to every native integer.
const INTEGER: HostClass = HostClass {
    name: "java.lang.Integer",
    constructors: &[],
    statics: &[
        ("parseInt", 1),
        ("valueOf", 1),
        ("valueOf", 2),
        ("toString", 1),
        ("toString", 2),
    ],
    fields: &["MIN_VALUE", "MAX_VALUE"],
    methods: &[("byteValue", 0)],
    superclass: None,
    constructor_family: None,
};

/// `java.lang.Long`: decimal parsing and the 64-bit range constants that
/// tools.reader compares parsed numbers against (ADR-0026, #888), and the
/// constructor and bit statics of test.check's random numbers (#997).
const LONG: HostClass = HostClass {
    name: "java.lang.Long",
    constructors: &[1],
    statics: &[
        ("parseLong", 1),
        ("valueOf", 1),
        ("bitCount", 1),
        ("numberOfLeadingZeros", 1),
        ("numberOfTrailingZeros", 1),
        ("reverse", 1),
    ],
    fields: &["MIN_VALUE", "MAX_VALUE"],
    methods: &[],
    superclass: None,
    constructor_family: None,
};

/// `java.lang.Byte`: the range constants test.check generates bytes within (#997).
const BYTE: HostClass = HostClass {
    name: "java.lang.Byte",
    constructors: &[],
    statics: &[],
    fields: &["MIN_VALUE", "MAX_VALUE"],
    methods: &[],
    superclass: None,
    constructor_family: None,
};

/// Non-finite `java.lang.Double` constants used by tools.reader (#816), and the
/// range constants and non-finite tests of rewrite-clj and test.check (#992).
const DOUBLE: HostClass = HostClass {
    name: "java.lang.Double",
    constructors: &[],
    // `parseDouble` reads decimal text through BigDecimal (#917).
    statics: &[("parseDouble", 1), ("isNaN", 1), ("isInfinite", 1)],
    fields: &[
        "POSITIVE_INFINITY",
        "NEGATIVE_INFINITY",
        "NaN",
        "MAX_VALUE",
        "MIN_VALUE",
    ],
    methods: &[],
    superclass: None,
    constructor_family: None,
};

/// `clojure.lang.MapEntry`: `(MapEntry. k v)` is the native `[k v]` entry
/// vector (RUNTIME_SPEC), so `key` and `val` apply (#453).
const MAP_ENTRY: HostClass = HostClass {
    name: "clojure.lang.MapEntry",
    constructors: &[2],
    statics: &[],
    fields: &[],
    methods: &[],
    superclass: None,
    constructor_family: None,
};

/// `java.util.concurrent.atomic.AtomicLong`: a mutable native box with the
/// single-threaded runtime's semantics (#326); needs `:import` or its full name.
const ATOMIC_LONG: HostClass = HostClass {
    name: "java.util.concurrent.atomic.AtomicLong",
    constructors: &[0, 1],
    statics: &[],
    fields: &[],
    methods: &[
        ("get", 0),
        ("set", 1),
        ("incrementAndGet", 0),
        ("decrementAndGet", 0),
        ("getAndIncrement", 0),
        ("addAndGet", 1),
        ("getAndSet", 1),
        ("compareAndSet", 2),
    ],
    superclass: None,
    constructor_family: None,
};

/// `java.lang.Object`: the identity constructor (#810) and `getClass` (#358).
const OBJECT: HostClass = HostClass {
    name: "java.lang.Object",
    constructors: &[0],
    statics: &[],
    fields: &[],
    methods: &[("getClass", 0)],
    superclass: None,
    constructor_family: None,
};

/// `java.lang.Class` (#358): native class values are the fully qualified class
/// name symbols that `class` and `type` return, so these members read the name.
/// `forName` (#907) looks the name up in the build's class table, and
/// `getConstructors` (#933) lists the positional constructor of a record or
/// deftype.
const CLASS: HostClass = HostClass {
    name: "java.lang.Class",
    constructors: &[],
    statics: &[("forName", 1), ("forName", 3)],
    fields: &[],
    methods: &[
        ("getName", 0),
        ("getSimpleName", 0),
        ("getMethod", 2),
        ("getConstructors", 0),
    ],
    superclass: None,
    constructor_family: None,
};

/// `java.lang.reflect.Constructor` (#933): the positional constructor of a
/// program record or deftype; `getParameterTypes` gives one `Object` per field.
const REFLECT_CONSTRUCTOR: HostClass = HostClass {
    name: "java.lang.reflect.Constructor",
    constructors: &[],
    statics: &[],
    fields: &[],
    methods: &[("getParameterTypes", 0)],
    superclass: None,
    constructor_family: None,
};

/// `java.lang.reflect.Method` (#367): `getMethod` and `invoke` compile so that
/// `io.pedestal.log/maybe-init-java-util-log` builds, but there is no native
/// reflection: both throw `:unsupported-host-call`.
const REFLECT_METHOD: HostClass = HostClass {
    name: "java.lang.reflect.Method",
    constructors: &[],
    statics: &[],
    fields: &[],
    methods: &[("invoke", 2)],
    superclass: None,
    constructor_family: None,
};

/// `java.lang.ClassLoader` (#367): the thread's context class loader, which can
/// load no class natively.
const CLASS_LOADER: HostClass = HostClass {
    name: "java.lang.ClassLoader",
    constructors: &[],
    statics: &[],
    fields: &[],
    methods: &[("loadClass", 1)],
    superclass: None,
    constructor_family: None,
};

/// `java.lang.Thread` (#358): the single-threaded runtime's one thread, named
/// `main`; its stack trace is empty, as native frames are not reported.
const THREAD: HostClass = HostClass {
    name: "java.lang.Thread",
    constructors: &[],
    // `sleep` suspends the single runtime thread (#606).
    statics: &[("currentThread", 0), ("sleep", 1), ("sleep", 2)],
    fields: &[],
    methods: &[
        ("getName", 0),
        ("getStackTrace", 0),
        ("getContextClassLoader", 0),
    ],
    superclass: None,
    constructor_family: None,
};

/// `clojure.lang.Compiler`, for its `CHAR_MAP` field: the character → munged
/// name text table of Clojure 1.12.5 that libraries invert to demangle class
/// names (#360).
const COMPILER: HostClass = HostClass {
    name: "clojure.lang.Compiler",
    constructors: &[],
    statics: &[],
    fields: &["CHAR_MAP"],
    methods: &[],
    superclass: None,
    constructor_family: None,
};

/// `clojure.lang.PersistentQueue`, for its `EMPTY` field (#363): a FIFO queue
/// that `conj`, `peek`, `pop` and the sequence functions accept.
const PERSISTENT_QUEUE: HostClass = HostClass {
    name: "clojure.lang.PersistentQueue",
    constructors: &[],
    statics: &[],
    fields: &["EMPTY"],
    methods: &[],
    superclass: None,
    constructor_family: None,
};

/// `clojure.lang.Var` (#366): the object `(var x)` interns for a top-level
/// definition; `deref` reads its current value, and the `ns` and `sym` fields
/// give its Namespace and simple name (#902).
const VAR: HostClass = HostClass {
    name: "clojure.lang.Var",
    constructors: &[],
    statics: &[],
    fields: &[],
    methods: &[("ns", 0), ("sym", 0)],
    superclass: None,
    constructor_family: None,
};

/// `org.slf4j.Logger` (#367): the native slf4j provider's logger, which mirrors
/// the pinned reference provider slf4j-simple 2.0.17 (see the compiled core).
const SLF4J_LOGGER: HostClass = HostClass {
    name: "org.slf4j.Logger",
    constructors: &[],
    statics: &[],
    fields: &[],
    methods: &[
        ("getName", 0),
        ("isTraceEnabled", 0),
        ("isDebugEnabled", 0),
        ("isInfoEnabled", 0),
        ("isWarnEnabled", 0),
        ("isErrorEnabled", 0),
        ("trace", 1),
        ("trace", 2),
        ("debug", 1),
        ("debug", 2),
        ("info", 1),
        ("info", 2),
        ("warn", 1),
        ("warn", 2),
        ("error", 1),
        ("error", 2),
    ],
    superclass: None,
    constructor_family: None,
};

/// `org.slf4j.spi.MDCAdapter` (#367): the no-op adapter of slf4j-simple.
const SLF4J_MDC_ADAPTER: HostClass = HostClass {
    name: "org.slf4j.spi.MDCAdapter",
    constructors: &[],
    statics: &[],
    fields: &[],
    methods: &[
        ("get", 1),
        ("put", 2),
        ("remove", 1),
        ("clear", 0),
        ("setContextMap", 1),
        ("getCopyOfContextMap", 0),
    ],
    superclass: None,
    constructor_family: None,
};

/// `java.util.regex.Pattern` (ADR-0022 §6, #372): compiled regular expressions
/// of the native engine; `compile` takes no flags.
/// `java.io.Writer` (#391): the native writers (`*out*`, `*err*`, string and
/// file writers) as received by `print-method`, with `.write`, `.flush` and
/// `.close` (#413).
const WRITER: HostClass = HostClass {
    name: "java.io.Writer",
    constructors: &[],
    statics: &[],
    fields: &[],
    methods: &[("write", 1), ("write", 3), ("flush", 0), ("close", 0)],
    superclass: None,
    constructor_family: None,
};

/// `java.util.regex.Pattern`: `compile`, `quote` and the `pattern` method.
const PATTERN: HostClass = HostClass {
    name: "java.util.regex.Pattern",
    constructors: &[],
    statics: &[("compile", 1), ("quote", 1)],
    fields: &[],
    methods: &[("pattern", 0), ("matcher", 1)],
    superclass: None,
    constructor_family: None,
};

/// Stateful full-string regex matching and numbered captures (#834).
const MATCHER: HostClass = HostClass {
    name: "java.util.regex.Matcher",
    constructors: &[],
    statics: &[],
    fields: &[],
    methods: &[("matches", 0), ("group", 0), ("group", 1)],
    superclass: None,
    constructor_family: None,
};

/// A class or interface with no members of its own, below `superclass`.
const fn marker_class(name: &'static str, superclass: Option<&'static str>) -> HostClass {
    HostClass {
        name,
        constructors: &[],
        statics: &[],
        fields: &[],
        methods: &[],
        superclass,
        constructor_family: None,
    }
}

/// The `core.async` channel and port interfaces (ADR-0023, #369). Channels are
/// the only instances, so the interfaces form one chain, channel → `ReadPort` →
/// `WritePort`, which makes `instance?` true for both, as on the JVM.
const ASYNC_WRITE_PORT: &str = "clojure.core.async.impl.protocols.WritePort";
/// The read-port interface, between channels and `WritePort`.
const ASYNC_READ_PORT: &str = "clojure.core.async.impl.protocols.ReadPort";
/// The class of every core.async channel.
const ASYNC_CHANNEL: &str = "clojure.core.async.impl.channels.ManyToManyChannel";

/// Every registered class outside `java.io`, `java.nio` and the `java.util`
/// codec classes; see [`registry`].
pub(crate) const REGISTRY: &[HostClass] = &[
    STRING,
    STRING_BUILDER,
    THROWABLE,
    throwable_class("java.lang.Exception", "java.lang.Throwable"),
    throwable_class("java.lang.RuntimeException", "java.lang.Exception"),
    throwable_class(
        "java.lang.IllegalArgumentException",
        "java.lang.RuntimeException",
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
    ATOMIC_LONG,
    OBJECT,
    CLASS,
    THREAD,
    CLASS_LOADER,
    REFLECT_METHOD,
    COMPILER,
    PERSISTENT_QUEUE,
    static_class("clojure.lang.PersistentList", &[("create", 1)]),
    static_class("clojure.lang.PersistentHashSet", &[("createWithCheck", 1)]),
    static_class(
        "clojure.lang.RT",
        &[("map", 1), ("nextID", 0), ("baseLoader", 0)],
    ),
    // Constructor reflection over program records and deftypes (#933).
    static_class(
        "clojure.lang.Reflector",
        &[("invokeConstructor", 2), ("invokeStaticMethod", 3)],
    ),
    REFLECT_CONSTRUCTOR,
    MAP_ENTRY,
    VAR,
    // `clojure.lang.Namespace` (#901): what `*ns*`, `find-ns` and `the-ns` return.
    marker_class("clojure.lang.Namespace", None),
    SLF4J_LOGGER,
    SLF4J_MDC_ADAPTER,
    // `java.util.regex.Pattern` (ADR-0022, #371): regex literals; its members
    // arrive with #372.
    WRITER,
    // `java.net.URL` (#409): an embedded resource from `clojure.java.io/resource`;
    // `slurp` reads it, and it has no members.
    marker_class("java.net.URL", None),
    // The value `reduced` returns (#877); `deref` reads its slot 0.
    marker_class("clojure.lang.Reduced", None),
    PATTERN,
    MATCHER,
    throwable_class(
        "java.util.regex.PatternSyntaxException",
        "java.lang.IllegalArgumentException",
    ),
    marker_class(ASYNC_WRITE_PORT, None),
    marker_class(ASYNC_READ_PORT, Some(ASYNC_WRITE_PORT)),
    marker_class(ASYNC_CHANNEL, Some(ASYNC_READ_PORT)),
    static_class("org.slf4j.LoggerFactory", &[("getLogger", 1)]),
    static_class("org.slf4j.MDC", &[("getMDCAdapter", 0)]),
    MATH,
    INTEGER,
    DOUBLE,
    LONG,
    BYTE,
    static_class("java.lang.Boolean", &[("valueOf", 1)]),
    static_class(
        "java.lang.Character",
        &[
            ("digit", 2),
            ("isDigit", 1),
            ("isWhitespace", 1),
            ("valueOf", 1),
        ],
    ),
    // Query-part encoding of io.pedestal.http.route, UTF-8 only (#327).
    static_class("java.net.URLEncoder", &[("encode", 2)]),
    static_class("java.net.URLDecoder", &[("decode", 2)]),
    static_class(
        "java.lang.System",
        &[
            ("getenv", 0),
            ("getenv", 1),
            ("getProperty", 1),
            ("getProperty", 2),
            ("console", 0),
            // The clock of `time` (#999).
            ("nanoTime", 0),
            // The wall clock and process exit (#606).
            ("currentTimeMillis", 0),
            ("exit", 1),
        ],
    ),
    // The running process, as rewrite-clj's reader-leak test reads its pid (#993).
    HostClass {
        name: "java.lang.ProcessHandle",
        constructors: &[],
        statics: &[("current", 0)],
        fields: &[],
        methods: &[("pid", 0)],
        superclass: None,
        constructor_family: None,
    },
];

/// Every registered class: [`REGISTRY`], the `java.io` stream views (#413),
/// the `java.nio` buffers, channels and charsets (#422, #452), the `java.util`
/// codec classes (#452, #453) and the emulated JDK classes (#893), whatever the
/// [`JdkEmulation`] of the build.
pub(crate) fn registry() -> impl Iterator<Item = &'static HostClass> {
    REGISTRY
        .iter()
        .chain(java_io::CLASSES.iter())
        .chain(java_nio::CLASSES.iter())
        .chain(java_util::CLASSES.iter())
        .chain(emulated_jdk::CLASSES.iter())
}

/// The registered classes that resolve under `emulation` (#893).
fn available(emulation: JdkEmulation) -> impl Iterator<Item = &'static HostClass> {
    registry().filter(move |class| emulated_jdk::admits(class, emulation))
}

/// The class registered as `name`, by fully qualified name or, for implicitly
/// imported packages, by short name, whatever the [`JdkEmulation`].
fn find_registered(name: &str) -> Option<&'static HostClass> {
    registry().find(|class| class.is_named(name))
}

/// The registered class named `name` that resolves under `emulation`, by fully
/// qualified name or, for implicitly imported packages, by short name.
pub(crate) fn find_class(name: &str, emulation: JdkEmulation) -> Option<&'static HostClass> {
    available(emulation).find(|class| class.is_named(name))
}

/// Whether some registered class that resolves under `emulation` defines
/// instance method `method` with `arity` arguments; dispatch among those
/// classes happens at run time.
pub(crate) fn has_instance_method(method: &str, arity: usize, emulation: JdkEmulation) -> bool {
    available(emulation).any(|class| class.methods.contains(&(method, arity)))
}

/// Whether registered class `class` is `ancestor` or inherits from it, both by
/// fully qualified name.
fn inherits_from(class: &HostClass, ancestor: &str) -> bool {
    let mut current = Some(class);
    while let Some(c) = current {
        if c.name == ancestor {
            return true;
        }
        current = c.superclass.and_then(find_registered);
    }
    false
}

/// The fully qualified names of the registered classes that are `class` or
/// inherit from it, in registry order: the classes a `catch` of `class` matches.
pub(crate) fn subclasses_of(class: &HostClass) -> Vec<&'static str> {
    registry()
        .filter(|c| inherits_from(c, class.name))
        .map(|c| c.name)
        .collect()
}

/// The compiled-core function implementing a registered member: instance methods
/// are `__cljn-host-<method>-<arity>`, shared by every class that defines them.
pub(crate) fn member_function(method: &str, arity: usize) -> String {
    format!("__cljn-host-{method}-{arity}")
}

#[path = "host_classes/emulated_jdk.rs"]
mod emulated_jdk;
pub(crate) use emulated_jdk::admits_constructor;
pub use emulated_jdk::JdkEmulation;
#[path = "host_classes/java_io.rs"]
mod java_io;
#[path = "host_classes/java_nio.rs"]
mod java_nio;
#[path = "host_classes/java_util.rs"]
mod java_util;

#[cfg(test)]
#[path = "../tests/unit/host_classes/mod.rs"]
mod tests;
