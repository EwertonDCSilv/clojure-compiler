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
pub struct HostClass {
    /// Fully qualified class name, e.g. `java.lang.String`.
    pub name: &'static str,
    /// Supported constructor argument counts.
    pub constructors: &'static [usize],
    /// Supported static members as `(name, argument count)`.
    pub statics: &'static [(&'static str, usize)],
    /// Supported static fields, read as `Class/FIELD` in value position (#360).
    pub fields: &'static [&'static str],
    /// Supported instance methods as `(name, argument count without the receiver)`.
    pub methods: &'static [(&'static str, usize)],
    /// The registered superclass by fully qualified name, or `None` for a root.
    pub superclass: Option<&'static str>,
    /// Constructor family shared by several classes: `Some(family)` lowers
    /// `(Class. args)` to `__cljn-host-new-<family>-<n>` with the class name
    /// symbol as first argument; `None` gives each class its own functions.
    pub constructor_family: Option<&'static str>,
}

impl HostClass {
    /// The class name without its package, e.g. `String`.
    pub fn short_name(&self) -> &'static str {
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
/// `(String. bytes)` and `(String. bytes charset)` decode UTF-8 (#452), and
/// `String/valueOf` prints one value as `str` does (#1259).
const STRING: HostClass = HostClass {
    name: "java.lang.String",
    constructors: &[1, 2],
    statics: &[("valueOf", 1)],
    fields: &[],
    methods: &[
        ("length", 0),
        ("charAt", 1),
        ("substring", 1),
        ("substring", 2),
        ("subSequence", 2),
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
/// truncation of ring.util.codec (#452), the int range constants (#606) and
/// the unsigned hexadecimal, binary and octal texts (#1078), and `parseInt`
/// with a radix (#1130).
/// Integers are fixnums, so `byteValue` applies to every native integer.
const INTEGER: HostClass = HostClass {
    name: "java.lang.Integer",
    constructors: &[],
    statics: &[
        ("parseInt", 1),
        ("parseInt", 2),
        ("valueOf", 1),
        ("valueOf", 2),
        ("toString", 1),
        ("toString", 2),
        ("toHexString", 1),
        ("toBinaryString", 1),
        ("toOctalString", 1),
        ("numberOfLeadingZeros", 1),
    ],
    fields: &["MIN_VALUE", "MAX_VALUE"],
    methods: &[("byteValue", 0)],
    superclass: None,
    constructor_family: None,
};

/// `java.lang.Long`: decimal parsing and the 64-bit range constants that
/// tools.reader compares parsed numbers against (ADR-0026, #888), and the
/// constructor and bit statics of test.check's random numbers (#997), and
/// `parseLong` with a radix (#1130).
const LONG: HostClass = HostClass {
    name: "java.lang.Long",
    constructors: &[1],
    statics: &[
        ("parseLong", 1),
        ("parseLong", 2),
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
/// range constants and non-finite tests of rewrite-clj and test.check (#992),
/// and the `valueOf`, `.isInfinite` and `.isNaN` of slingshot and data.json (#1259, #1294).
const DOUBLE: HostClass = HostClass {
    name: "java.lang.Double",
    constructors: &[],
    // `parseDouble` reads decimal text through BigDecimal (#917).
    statics: &[
        ("parseDouble", 1),
        ("valueOf", 1),
        ("isNaN", 1),
        ("isInfinite", 1),
    ],
    fields: &[
        "POSITIVE_INFINITY",
        "NEGATIVE_INFINITY",
        "NaN",
        "MAX_VALUE",
        "MIN_VALUE",
    ],
    methods: &[("isInfinite", 0), ("isNaN", 0)],
    superclass: None,
    constructor_family: None,
};

/// `java.lang.Float` (#1130): `parseFloat` reads the double that native
/// floats are, as `float` returns it.
const FLOAT: HostClass = HostClass {
    name: "java.lang.Float",
    constructors: &[],
    statics: &[("parseFloat", 1)],
    fields: &[],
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

/// `clojure.lang.Sorted` (#1132): `.comparator` of a sorted map or set, the
/// function a `-by` constructor received or `compare` for natural order, and
/// `.entryKey` of a sorted map, the key of a map entry. Its instance test stays
/// the run-time class hierarchy (#417).
const SORTED: HostClass = HostClass {
    name: "clojure.lang.Sorted",
    constructors: &[],
    statics: &[],
    fields: &[],
    methods: &[("comparator", 0), ("entryKey", 1)],
    superclass: None,
    constructor_family: None,
};

/// `java.util.Comparator` (#1132): native comparators are functions, as every
/// JVM `clojure.lang.AFunction` is a Comparator, so `.compare` applies one as
/// `AFunction.compare` does and `instance?` is `fn?`.
const COMPARATOR: HostClass = HostClass {
    name: "java.util.Comparator",
    constructors: &[],
    statics: &[],
    fields: &[],
    methods: &[("compare", 2)],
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

/// `java.util.concurrent.atomic.AtomicReference`: a mutable native box like
/// [`ATOMIC_LONG`] whose `compareAndSet` compares by identity (#1079); needs
/// `:import` or its full name.
const ATOMIC_REFERENCE: HostClass = HostClass {
    name: "java.util.concurrent.atomic.AtomicReference",
    constructors: &[0, 1],
    statics: &[],
    fields: &[],
    methods: &[
        ("get", 0),
        ("set", 1),
        ("getAndSet", 1),
        ("compareAndSet", 2),
    ],
    superclass: None,
    constructor_family: None,
};

/// `clojure.lang.SeqIterator`: a `java.util.Iterator` over a seq, with
/// `hasNext` and `next` (#1079); written by its full name.
const SEQ_ITERATOR: HostClass = HostClass {
    name: "clojure.lang.SeqIterator",
    constructors: &[1],
    statics: &[],
    fields: &[],
    methods: &[("hasNext", 0), ("next", 0)],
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
/// deftype; `isArray` (#1130) holds for the array class names.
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
        ("isArray", 0),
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
/// names (#360); and `specials`, the map of special form symbols that
/// tools.macro reads (#1269).
const COMPILER: HostClass = HostClass {
    name: "clojure.lang.Compiler",
    constructors: &[],
    statics: &[],
    fields: &["CHAR_MAP", "specials"],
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
/// definition; `deref` reads its current value, the `ns` and `sym` fields
/// give its Namespace and simple name (#902), `isBound`, `hasRoot` and
/// `getRawRoot` read its root, as gloss asks (#1266), and `setMacro` marks
/// it a macro, as potemkin and state-flow do (#1269).
const VAR: HostClass = HostClass {
    name: "clojure.lang.Var",
    constructors: &[],
    statics: &[],
    fields: &[],
    methods: &[
        ("ns", 0),
        ("sym", 0),
        ("isBound", 0),
        ("hasRoot", 0),
        ("getRawRoot", 0),
        ("setMacro", 0),
    ],
    superclass: None,
    constructor_family: None,
};

/// `java.util.regex.Pattern` (ADR-0022 §6, #372): compiled regular expressions
/// of the native engine; `compile` takes no flags.
/// `java.io.Writer` (#391): the native writers (`*out*`, `*err*`, string and
/// file writers) as received by `print-method`, with `.write`, `.flush` and
/// `.close` (#413), and the chainable `.append` of a character or a
/// CharSequence range (#1080).
const WRITER: HostClass = HostClass {
    name: "java.io.Writer",
    constructors: &[],
    statics: &[],
    fields: &[],
    methods: &[
        ("write", 1),
        ("write", 3),
        ("append", 1),
        ("append", 3),
        ("flush", 0),
        ("close", 0),
    ],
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

/// Every registered class outside the Throwable family, `java.io`, `java.nio`
/// and the `java.util` codec classes; see [`registry`].
pub const REGISTRY: &[HostClass] = &[
    STRING,
    STRING_BUILDER,
    ATOMIC_LONG,
    ATOMIC_REFERENCE,
    SEQ_ITERATOR,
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
    SORTED,
    COMPARATOR,
    VAR,
    // `clojure.lang.Namespace` (#901): what `*ns*`, `find-ns` and `the-ns` return.
    marker_class("clojure.lang.Namespace", None),
    javax_xml::XML_STREAM_CONSTANTS,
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
    MATH,
    INTEGER,
    DOUBLE,
    FLOAT,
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
            // Identity hashes and array copies (#1078).
            ("identityHashCode", 1),
            ("arraycopy", 5),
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

/// Every registered class: the `java.lang` Throwable family, [`REGISTRY`], the
/// `java.io` stream views (#413), the `java.nio` buffers, channels and charsets
/// (#422, #452), the `java.util` codec classes (#452, #453), the emulated JDK
/// classes (#893), whatever the [`JdkEmulation`] of the build, and the library
/// classes of slf4j (#367) and specter (#1299).
pub fn registry() -> impl Iterator<Item = &'static HostClass> {
    throwables::CLASSES
        .iter()
        .chain(REGISTRY.iter())
        .chain(java_io::CLASSES.iter())
        .chain(java_nio::CLASSES.iter())
        .chain(java_util::CLASSES.iter())
        .chain(emulated_jdk::CLASSES.iter())
        .chain(slf4j::CLASSES.iter())
        .chain(specter::CLASSES.iter())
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
pub fn find_class(name: &str, emulation: JdkEmulation) -> Option<&'static HostClass> {
    available(emulation).find(|class| class.is_named(name))
}

/// Whether some registered class that resolves under `emulation` defines
/// instance method `method` with `arity` arguments; dispatch among those
/// classes happens at run time.
pub fn has_instance_method(method: &str, arity: usize, emulation: JdkEmulation) -> bool {
    available(emulation).any(|class| class.methods.contains(&(method, arity)))
}

/// The fully qualified name of the registered class of the Throwable family
/// that `name` names, by full or implicitly imported short name (#1131).
/// Instances of these classes are host objects whose dispatch key is that
/// name, so `extend-type` on one reaches its subclasses through the runtime's
/// class hierarchy table.
pub fn throwable_class_name(name: &str) -> Option<&'static str> {
    find_registered(name)
        .filter(|class| inherits_from(class, "java.lang.Throwable"))
        .map(|class| class.name)
}

/// The fully qualified names of the registered classes of the Throwable
/// family, `java.lang.Throwable` first, in registry order, whatever the
/// [`JdkEmulation`]: the classes the bootstrap interpreter throws and catches
/// (#1235).
pub fn throwable_classes() -> impl Iterator<Item = &'static str> {
    registry()
        .filter(|class| inherits_from(class, "java.lang.Throwable"))
        .map(|class| class.name)
}

/// The fully qualified name of the superclass of the registered class `name`
/// names, by full or implicitly imported short name; `None` for a root or an
/// unregistered class.
pub fn superclass_name(name: &str) -> Option<&'static str> {
    let superclass = find_registered(name)?.superclass?;
    find_registered(superclass).map(|class| class.name)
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
pub fn subclasses_of(class: &HostClass) -> Vec<&'static str> {
    registry()
        .filter(|c| inherits_from(c, class.name))
        .map(|c| c.name)
        .collect()
}

/// The compiled-core function implementing a registered member: instance methods
/// are `__cljn-host-<method>-<arity>`, shared by every class that defines them.
pub fn member_function(method: &str, arity: usize) -> String {
    format!("__cljn-host-{method}-{arity}")
}

/// The compiled-core function that returns static field `field` of `host`:
/// `__cljn-host-<Class>-<field>`, called without arguments (#360).
pub fn static_field_function(host: &HostClass, field: &str) -> String {
    format!("__cljn-host-{}-{field}", host.short_name())
}

/// The compiled-core function of the static member `member` of `host` with
/// `arity` arguments: `__cljn-host-<Class>-<member>-<arity>`.
pub fn static_function(host: &HostClass, member: &str, arity: usize) -> String {
    format!("__cljn-host-{}-{member}-{arity}", host.short_name())
}

/// The compiled-core function of the constructor of `host` with `arity`
/// arguments, and whether the call passes the quoted class name first: a
/// constructor family's `__cljn-host-new-<family>-<arity>` does, the class's
/// own `__cljn-host-new-<Class>-<arity>` does not.
pub fn constructor_function(host: &HostClass, arity: usize) -> (String, bool) {
    match host.constructor_family {
        Some(family) => (format!("__cljn-host-new-{family}-{arity}"), true),
        None => (
            format!("__cljn-host-new-{}-{arity}", host.short_name()),
            false,
        ),
    }
}

#[path = "host_classes/emulated_jdk.rs"]
mod emulated_jdk;
pub use emulated_jdk::admits_constructor;
pub use emulated_jdk::JdkEmulation;
#[path = "host_classes/java_io.rs"]
mod java_io;
#[path = "host_classes/java_nio.rs"]
mod java_nio;
#[path = "host_classes/java_util.rs"]
mod java_util;
#[path = "host_classes/javax_xml.rs"]
mod javax_xml;
#[path = "host_classes/slf4j.rs"]
mod slf4j;
#[path = "host_classes/specter.rs"]
mod specter;
#[path = "host_classes/throwables.rs"]
mod throwables;
use throwables::throwable_class;

#[cfg(test)]
#[path = "../tests/unit/host_classes/mod.rs"]
mod tests;
