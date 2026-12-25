//! JDK classes emulated natively, behind the `build` flag
//! `--emulated-jdk-classes` (the default) and `--no-emulated-jdk-classes` (#893).
//!
//! These classes mimic JDK classes that the compiled core does not itself need,
//! such as the date and time classes that libraries like tools.reader use. With
//! emulation disabled, the analyzer does not resolve them: their names and
//! members are E0140/E0141 again, or, under `--jvm-interop`, go to the JVM
//! bridge (ADR-0024). The classes the compiled core relies on (`String`,
//! `StringBuilder`, exceptions, I/O) stay in the main registry and are always
//! available.

use super::{marker_class, static_class, throwable_class, HostClass};

/// `java.nio.file.Path`, named by its Unix implementation class below.
const PATH: &str = "java.nio.file.Path";
/// `java.nio.file.FileSystemException`, named by its subclass below.
const FILE_SYSTEM_EXCEPTION: &str = "java.nio.file.FileSystemException";

/// Whether `build` resolves the emulated JDK classes of [`CLASSES`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum JdkEmulation {
    /// `--emulated-jdk-classes`, the default: the classes resolve natively.
    #[default]
    Enabled,
    /// `--no-emulated-jdk-classes`: the classes are left unresolved.
    Disabled,
}

/// The emulated JDK classes; every slice of #893's group registers here.
pub const CLASSES: [HostClass; 30] = [
    // The class of `#inst` values (#90); `getTime` reads their milliseconds
    // (#895), `toInstant` gives a java.time.Instant (#1314). Its constructors
    // share the `Date` family with java.sql.Date's, whose short name is the
    // same (#1352).
    HostClass {
        name: "java.util.Date",
        constructors: &[0, 1],
        statics: &[],
        fields: &[],
        methods: &[("getTime", 0), ("toInstant", 0)],
        superclass: None,
        constructor_family: Some("Date"),
    },
    // A millisecond-precision instant that prints its ISO_INSTANT text (#1314).
    HostClass {
        name: "java.time.Instant",
        constructors: &[],
        statics: &[("ofEpochMilli", 1)],
        fields: &[],
        methods: &[("toEpochMilli", 0), ("atZone", 1)],
        superclass: None,
        constructor_family: None,
    },
    // `ISO_INSTANT`, as clojure.data.json writes dates (#1314), and
    // `ISO_LOCAL_DATE_TIME` and `ofPattern`, as fipp.ednize.instant does (#1351).
    HostClass {
        name: "java.time.format.DateTimeFormatter",
        constructors: &[],
        statics: &[("ofPattern", 1)],
        fields: &["ISO_INSTANT", "ISO_LOCAL_DATE_TIME"],
        methods: &[("format", 1)],
        superclass: None,
        constructor_family: None,
    },
    // Class values since #895; the members build instants as tools.reader's
    // default_data_readers.clj does (#897).
    HostClass {
        name: "java.util.Calendar",
        constructors: &[],
        statics: &[],
        fields: &[
            "YEAR",
            "MONTH",
            "DAY_OF_MONTH",
            "HOUR_OF_DAY",
            "MINUTE",
            "SECOND",
            "MILLISECOND",
        ],
        methods: &[
            ("set", 2),
            ("setTimeZone", 1),
            ("getTimeInMillis", 0),
            ("getTime", 0),
        ],
        superclass: None,
        constructor_family: None,
    },
    HostClass {
        name: "java.util.GregorianCalendar",
        constructors: &[3, 5, 6],
        statics: &[],
        fields: &[],
        methods: &[],
        superclass: Some("java.util.Calendar"),
        constructor_family: None,
    },
    HostClass {
        name: "java.util.TimeZone",
        constructors: &[],
        statics: &[("getTimeZone", 1)],
        fields: &[],
        methods: &[("getID", 0), ("getRawOffset", 0)],
        superclass: None,
        constructor_family: None,
    },
    HostClass {
        name: "java.sql.Timestamp",
        constructors: &[1],
        statics: &[],
        fields: &[],
        methods: &[("setNanos", 1), ("getNanos", 0)],
        superclass: Some("java.util.Date"),
        constructor_family: None,
    },
    // clojure.data.json's default java.sql.Date conversion (#1348):
    // `(.toInstant (.atStartOfDay (.toLocalDate d) (ZoneId/systemDefault)))`,
    // in UTC, the native default zone.
    HostClass {
        name: "java.sql.Date",
        constructors: &[1],
        statics: &[],
        fields: &[],
        methods: &[("toLocalDate", 0)],
        superclass: Some("java.util.Date"),
        constructor_family: Some("Date"),
    },
    HostClass {
        name: "java.time.LocalDate",
        constructors: &[],
        statics: &[],
        fields: &[],
        methods: &[("atStartOfDay", 1)],
        superclass: None,
        constructor_family: None,
    },
    HostClass {
        name: "java.time.ZoneId",
        constructors: &[],
        statics: &[("systemDefault", 0), ("of", 1)],
        fields: &[],
        methods: &[],
        superclass: None,
        constructor_family: None,
    },
    HostClass {
        name: "java.time.ZonedDateTime",
        constructors: &[],
        statics: &[],
        fields: &[],
        methods: &[("toInstant", 0), ("format", 1)],
        superclass: None,
        constructor_family: None,
    },
    // Formats instants with tools.reader's patterns: letters `y M d H m s S` (#898).
    HostClass {
        name: "java.text.SimpleDateFormat",
        constructors: &[1],
        statics: &[],
        fields: &[],
        methods: &[("setTimeZone", 1), ("format", 1)],
        superclass: None,
        constructor_family: None,
    },
    // A single-threaded cell with a lazy initial value; `proxy [ThreadLocal]`
    // expands to `withInitial` (#899).
    HostClass {
        name: "java.lang.ThreadLocal",
        constructors: &[0],
        statics: &[("withInitial", 1)],
        fields: &[],
        methods: &[("get", 0), ("set", 1), ("remove", 0)],
        superclass: None,
        constructor_family: None,
    },
    // The class of `#uuid` values (#91): `randomUUID` (#747), `fromString`
    // with the `#uuid` grammar (#896) and `(UUID. msb lsb)` (#1002).
    HostClass {
        name: "java.util.UUID",
        constructors: &[2],
        statics: &[("randomUUID", 0), ("fromString", 1)],
        fields: &[],
        methods: &[],
        superclass: None,
        constructor_family: None,
    },
    // `java.net.URI` (#1309): a URI built from its text by `(URI. s)` or
    // `URI/create`, as clojure.spec.gen.alpha generates them; `str` and
    // `.toString` give the text, and `uri?` tests the class.
    HostClass {
        name: "java.net.URI",
        constructors: &[1],
        statics: &[("create", 1)],
        fields: &[],
        methods: &[],
        superclass: None,
        constructor_family: None,
    },
    // The numeric-tower interop of tools.reader's number reader and of
    // rewrite-clj's `int->str` (ADR-0027 §8, #917): BigInteger text in any
    // radix and its members, over the native T_BIGINT.
    HostClass {
        name: "java.math.BigInteger",
        constructors: &[1, 2],
        statics: &[],
        fields: &[],
        methods: &[
            ("negate", 0),
            ("bitLength", 0),
            ("longValue", 0),
            ("toString", 1),
            // test.check's large-integer generator (#1002).
            ("shiftLeft", 1),
        ],
        superclass: None,
        constructor_family: None,
    },
    HostClass {
        name: "clojure.lang.BigInt",
        constructors: &[],
        statics: &[("fromBigInteger", 1)],
        fields: &[],
        methods: &[],
        superclass: None,
        constructor_family: None,
    },
    HostClass {
        name: "clojure.lang.Numbers",
        constructors: &[],
        statics: &[("reduceBigInt", 1)],
        fields: &[],
        methods: &[],
        superclass: None,
        constructor_family: None,
    },
    // `(BigDecimal. s)` over the native T_BIGDEC (#914, #917); `.setScale`
    // to scale 0 with the directed rounding modes, as
    // clojure.math.numeric-tower's `floor` and `ceil` (#1304); `valueOf`,
    // as clojure.spec.gen.alpha's `decimal?` generator (#1347).
    HostClass {
        name: "java.math.BigDecimal",
        constructors: &[1],
        statics: &[("valueOf", 1)],
        fields: &["ROUND_UP", "ROUND_DOWN", "ROUND_CEILING", "ROUND_FLOOR"],
        methods: &[("setScale", 2)],
        superclass: None,
        constructor_family: None,
    },
    // The native string writer of `with-out-str`; `.write`, `.flush` and
    // `.close` come from `java.io.Writer` (#970).
    HostClass {
        name: "java.io.StringWriter",
        constructors: &[0],
        statics: &[],
        fields: &[],
        methods: &[],
        superclass: Some("java.io.Writer"),
        constructor_family: None,
    },
    // A reader of a string's UTF-16 units, as rewrite-clj's parser tests
    // wrap it in a LineNumberingPushbackReader (#991); `.close` comes from
    // `java.io.Reader`. The three-argument `read` needs a char array, which
    // has no native counterpart.
    HostClass {
        name: "java.io.StringReader",
        constructors: &[1],
        statics: &[],
        fields: &[],
        methods: &[("read", 0), ("ready", 0)],
        superclass: Some("java.io.Reader"),
        constructor_family: None,
    },
    // The interface `enumeration-seq` walks; a StringTokenizer is one (#976).
    HostClass {
        name: "java.util.Enumeration",
        constructors: &[],
        statics: &[],
        fields: &[],
        methods: &[("hasMoreElements", 0), ("nextElement", 0)],
        superclass: None,
        constructor_family: None,
    },
    // `(.toPath file)` and `Files/delete`, as rewrite-clj's test files use
    // them (#970): a Path is a `sun.nio.fs.UnixPath` host object over a path.
    HostClass {
        name: PATH,
        constructors: &[],
        statics: &[],
        fields: &[],
        methods: &[("toFile", 0)],
        superclass: None,
        constructor_family: None,
    },
    marker_class("sun.nio.fs.UnixPath", Some(PATH)),
    static_class("java.nio.file.Files", &[("delete", 1)]),
    throwable_class(FILE_SYSTEM_EXCEPTION, "java.io.IOException"),
    throwable_class("java.nio.file.NoSuchFileException", FILE_SYSTEM_EXCEPTION),
    // schema.utils' class-schema registry (#1300): a WeakHashMap holds its
    // keys strongly, since the collector has no weak references, and
    // `synchronizedMap` returns its map, since the runtime has one thread.
    HostClass {
        name: "java.util.WeakHashMap",
        constructors: &[0],
        statics: &[],
        fields: &[],
        // Only members other registered classes already name, so a
        // `definterface` method such as `size` keeps its own call.
        methods: &[("get", 1), ("put", 2), ("remove", 1)],
        superclass: None,
        constructor_family: None,
    },
    // schema.spec.core's memo (#1345), emulated as the WeakHashMap above:
    // its keys compare by value, not by identity.
    HostClass {
        name: "java.util.IdentityHashMap",
        constructors: &[0],
        statics: &[],
        fields: &[],
        methods: &[("get", 1), ("put", 2), ("remove", 1)],
        superclass: None,
        constructor_family: None,
    },
    static_class("java.util.Collections", &[("synchronizedMap", 1)]),
];

/// Constructors of classes outside [`CLASSES`] that are themselves emulated:
/// the class by fully qualified name and the constructor's arity.
const CONSTRUCTORS: [(&str, usize); 1] = [
    // The default delimiters of rewrite-clj's coercer tests (#976).
    ("java.util.StringTokenizer", 1),
];

/// Whether registered class `class` may resolve under `emulation`: a class of
/// [`CLASSES`] only when emulation is enabled, any other class always.
pub fn admits(class: &HostClass, emulation: JdkEmulation) -> bool {
    emulation == JdkEmulation::Enabled || !CLASSES.iter().any(|c| c.name == class.name)
}

/// Whether the `arity` constructor of registered class `class` may resolve
/// under `emulation`: one of [`CONSTRUCTORS`] only when emulation is enabled.
pub fn admits_constructor(class: &HostClass, arity: usize, emulation: JdkEmulation) -> bool {
    emulation == JdkEmulation::Enabled || !CONSTRUCTORS.contains(&(class.name, arity))
}
