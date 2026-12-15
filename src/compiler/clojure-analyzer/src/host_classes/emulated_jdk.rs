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

use super::HostClass;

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
pub(super) const CLASSES: [HostClass; 8] = [
    // The class of `#inst` values (#90); `getTime` reads their milliseconds (#895).
    HostClass {
        name: "java.util.Date",
        constructors: &[],
        statics: &[],
        fields: &[],
        methods: &[("getTime", 0)],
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
    // The class of `#uuid` values (#91): `randomUUID` (#747) and `fromString`
    // with the `#uuid` grammar (#896).
    HostClass {
        name: "java.util.UUID",
        constructors: &[],
        statics: &[("randomUUID", 0), ("fromString", 1)],
        fields: &[],
        methods: &[],
        superclass: None,
        constructor_family: None,
    },
];

/// Whether registered class `class` may resolve under `emulation`: a class of
/// [`CLASSES`] only when emulation is enabled, any other class always.
pub(super) fn admits(class: &HostClass, emulation: JdkEmulation) -> bool {
    emulation == JdkEmulation::Enabled || !CLASSES.iter().any(|c| c.name == class.name)
}
