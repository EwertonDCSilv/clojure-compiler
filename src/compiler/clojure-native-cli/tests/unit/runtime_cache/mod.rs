//! Cache key, link strategy and library contracts.

use super::{cache_key, flagged_key, library_flags, link_strategy, object_flags, LinkStrategy};
use clojure_codegen::runtime_modules::link_plan;
use std::ffi::OsStr;

#[test]
fn cache_keys_distinguish_effective_source_and_toolchain() {
    let first = cache_key(b"int a;", b"compiler-a");
    assert_eq!(first, cache_key(b"int a;", b"compiler-a"));
    assert_ne!(first, cache_key(b"int b;", b"compiler-a"));
    assert_ne!(first, cache_key(b"int a;", b"compiler-b"));
}

/// ADR-0032 (#1381): on x86-64 every runtime object is compiled for POPCNT,
/// and an object cached without the flag has another key.
#[test]
#[cfg(target_arch = "x86_64")]
fn runtime_objects_are_compiled_for_popcnt() {
    assert!(object_flags().any(|flag| flag == "-mpopcnt"));
    let baseline = object_flags().filter(|flag| *flag != "-mpopcnt");
    assert_ne!(
        cache_key(b"int a;", b"compiler-a"),
        flagged_key(baseline, b"int a;", b"compiler-a")
    );
}

#[test]
#[cfg(target_os = "linux")]
fn default_linux_link_collects_sections() {
    assert_eq!(link_strategy(&[], None), LinkStrategy::CollectedSections);
}

#[test]
fn custom_driver_arguments_or_compiler_keep_the_whole_runtime() {
    let jvm = ["-ldl".to_string()];
    assert_eq!(link_strategy(&jvm, None), LinkStrategy::WholeRuntime);
    assert_eq!(
        link_strategy(&[], Some(OsStr::new("cc"))),
        LinkStrategy::WholeRuntime
    );
}

#[test]
#[cfg(not(target_os = "linux"))]
fn non_linux_link_keeps_the_whole_runtime() {
    assert_eq!(link_strategy(&[], None), LinkStrategy::WholeRuntime);
}

#[test]
fn a_collected_link_passes_only_the_plan_libraries() {
    let clocks = link_plan(&["cljn_process_control".to_owned()]).unwrap();
    let math = link_plan(&["cljn_math".to_owned()]).unwrap();
    assert!(library_flags(LinkStrategy::CollectedSections, &clocks).is_empty());
    assert_eq!(
        library_flags(LinkStrategy::CollectedSections, &math),
        ["-lm"]
    );
}

#[test]
fn a_whole_runtime_link_always_passes_libm() {
    let clocks = link_plan(&["cljn_process_control".to_owned()]).unwrap();
    assert_eq!(library_flags(LinkStrategy::WholeRuntime, &clocks), ["-lm"]);
}
