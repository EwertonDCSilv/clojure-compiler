//! Cache key and link plan contracts.

use super::{cache_key, link_plan, LinkPlan};
use std::ffi::OsStr;

#[test]
fn cache_keys_distinguish_effective_source_and_toolchain() {
    let first = cache_key(b"int a;", b"compiler-a");
    assert_eq!(first, cache_key(b"int a;", b"compiler-a"));
    assert_ne!(first, cache_key(b"int b;", b"compiler-a"));
    assert_ne!(first, cache_key(b"int a;", b"compiler-b"));
}

#[test]
#[cfg(target_os = "linux")]
fn default_linux_link_collects_sections() {
    assert_eq!(link_plan(&[], None), LinkPlan::CollectedSections);
}

#[test]
fn custom_driver_arguments_or_compiler_keep_the_whole_runtime() {
    let jvm = ["-ldl".to_string()];
    assert_eq!(link_plan(&jvm, None), LinkPlan::WholeRuntime);
    assert_eq!(
        link_plan(&[], Some(OsStr::new("cc"))),
        LinkPlan::WholeRuntime
    );
}

#[test]
#[cfg(not(target_os = "linux"))]
fn non_linux_link_keeps_the_whole_runtime() {
    assert_eq!(link_plan(&[], None), LinkPlan::WholeRuntime);
}
