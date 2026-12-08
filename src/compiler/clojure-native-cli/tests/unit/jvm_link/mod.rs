//! Unit tests for jvm_link.rs (spike #437).

use super::*;

#[test]
fn c_array_defines_bytes_and_length() {
    let array = c_array(&[0xCA, 0xFE]);
    assert!(
        array.contains("cljn_bridge_class[] = {202,254};"),
        "{array}"
    );
    assert!(array.contains("cljn_bridge_class_len = 2;"), "{array}");
}
