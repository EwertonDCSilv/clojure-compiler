//! Unit tests for set_macro.rs.

use super::*;

fn form(source: &str) -> SForm {
    clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0)
}

#[test]
fn a_set_macro_call_names_its_var() {
    assert_eq!(
        set_macro_target(&form("(.setMacro #'twice)")).as_deref(),
        Some("twice")
    );
    assert_eq!(
        set_macro_target(&form("(.setMacro (var twice))")).as_deref(),
        Some("twice")
    );
    assert!(defines_macro(&form("(.setMacro #'twice)")));
    assert!(defines_macro(&form("(defmacro m [] 1)")));
}

#[test]
fn other_forms_name_no_macro() {
    for source in [
        "(.setMacro #'other/twice)",
        "(.setMacro twice)",
        "(.setMacro #'twice 1)",
        "(.isBound #'twice)",
        "(defn twice [&form &env x] x)",
        "twice",
    ] {
        assert_eq!(set_macro_target(&form(source)), None, "{source}");
        assert!(!defines_macro(&form(source)), "{source}");
    }
}
