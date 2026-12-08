//! Sources of the generic JVM bridge (ADR-0024 amendment, spike #437).
//!
//! **Spike code.** A build with `CLJN_JVM_INTEROP` appends
//! [`JVM_BRIDGE_C`] to [`crate::RUNTIME_C`], preceded by the compiled bytes of
//! [`JVM_BRIDGE_JAVA`] as a C array, and adds the JDK headers to the link. Other
//! builds never include either source. ABI: the fragment installs the
//! `jvm_hooks` of `runtime/00_types.c` and serves `cljn_jvm` opcodes 0–4 and 6.

/// The C bridge fragment: `dlopen` of libjvm, conversions and exceptions.
pub const JVM_BRIDGE_C: &str = include_str!("../jvm_bridge/jvm_bridge.c");

/// The Java source of `cljn.bridge.Invoke`, the JDK-only overload selector.
pub const JVM_BRIDGE_JAVA: &str = include_str!("../jvm_bridge/Invoke.java");
