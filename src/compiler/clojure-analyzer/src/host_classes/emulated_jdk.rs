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
pub(super) const CLASSES: [HostClass; 0] = [];

/// Whether registered class `class` may resolve under `emulation`: a class of
/// [`CLASSES`] only when emulation is enabled, any other class always.
pub(super) fn admits(class: &HostClass, emulation: JdkEmulation) -> bool {
    emulation == JdkEmulation::Enabled || !CLASSES.iter().any(|c| c.name == class.name)
}
