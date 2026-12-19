//! Cache key contracts.

use super::cache_key;

#[test]
fn cache_keys_distinguish_effective_source_and_toolchain() {
    let first = cache_key(b"int a;", b"compiler-a");
    assert_eq!(first, cache_key(b"int a;", b"compiler-a"));
    assert_ne!(first, cache_key(b"int b;", b"compiler-a"));
    assert_ne!(first, cache_key(b"int a;", b"compiler-b"));
}
