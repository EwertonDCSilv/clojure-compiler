//! The `build` flags that select JDK emulation (#893).
//!
//! `--emulated-jdk-classes` makes the analyzer resolve the JDK classes emulated
//! natively (see `clojure_analyzer::JdkEmulation`); `--no-emulated-jdk-classes`
//! leaves them unresolved, so their use is E0140 or, under `--jvm-interop`, a
//! JVM bridge call. Emulation is the default, except under `--jvm-interop`,
//! where the JVM provides the real classes, so bridged programs keep calling
//! them. The flags only change analysis: the runtime and the link are the same
//! either way.

use clojure_analyzer::JdkEmulation;

/// Splits the JDK-emulation flags out of `build` arguments `args`, returning
/// the remaining arguments in order and the selected emulation. The last flag
/// wins; without one, emulation is enabled unless `jvm_interop` is set.
pub(crate) fn take_option(args: &[String], jvm_interop: bool) -> (Vec<String>, JdkEmulation) {
    let mut emulation = if jvm_interop {
        JdkEmulation::Disabled
    } else {
        JdkEmulation::default()
    };
    let mut rest = Vec::new();
    for arg in args {
        match arg.as_str() {
            "--emulated-jdk-classes" => emulation = JdkEmulation::Enabled,
            "--no-emulated-jdk-classes" => emulation = JdkEmulation::Disabled,
            _ => rest.push(arg.clone()),
        }
    }
    (rest, emulation)
}

#[cfg(test)]
#[path = "../tests/unit/jdk_emulation/mod.rs"]
mod tests;
