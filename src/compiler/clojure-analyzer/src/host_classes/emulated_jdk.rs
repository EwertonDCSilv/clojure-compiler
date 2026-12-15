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
pub(super) const CLASSES: [HostClass; 6] = [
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
    // Class values for `instance?` and dispatch (#895); instances arrive with #897.
    marker("java.util.Calendar", None),
    marker("java.util.GregorianCalendar", Some("java.util.Calendar")),
    marker("java.util.TimeZone", None),
    marker("java.sql.Timestamp", Some("java.util.Date")),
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

/// A class with no members, usable as a class value and in `instance?`.
const fn marker(name: &'static str, superclass: Option<&'static str>) -> HostClass {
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

/// Whether registered class `class` may resolve under `emulation`: a class of
/// [`CLASSES`] only when emulation is enabled, any other class always.
pub(super) fn admits(class: &HostClass, emulation: JdkEmulation) -> bool {
    emulation == JdkEmulation::Enabled || !CLASSES.iter().any(|c| c.name == class.name)
}
