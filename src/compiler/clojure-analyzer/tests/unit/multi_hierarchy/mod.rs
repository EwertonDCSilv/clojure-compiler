//! Unit tests for multi_hierarchy.rs.

use super::*;

fn form(source: &str) -> SForm {
    clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0)
}

#[test]
fn the_hierarchy_option_follows_the_dispatch_function() {
    for source in [
        "(defmulti m f :hierarchy #'h)",
        "(defmulti m \"doc\" {:a 1} f :default :x :hierarchy #'h)",
    ] {
        let href = hierarchy_option(&form(source)).expect(source);
        assert_eq!(href.node.to_string(), "(var h)", "{source}");
    }
}

#[test]
fn other_options_and_shapes_have_no_hierarchy() {
    for source in [
        "(defmulti m f)",
        "(defmulti m f :default :x)",
        "(defmulti m :hierarchy)",
        "(defmulti m f :hierarchy)",
        "m",
    ] {
        assert!(hierarchy_option(&form(source)).is_none(), "{source}");
    }
}

#[test]
fn the_registration_calls_the_core_with_the_id_and_reference() {
    let registration = registration(7, form("#'h"));
    assert_eq!(
        registration.node.to_string(),
        "(clojure.core/__cljn-multi-hierarchy! 7 (var h))"
    );
}
