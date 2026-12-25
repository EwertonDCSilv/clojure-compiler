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

#[test]
fn a_def_of_another_var_records_its_target() {
    assert_eq!(
        var_alias(&form("(def flow #'state-flow.core/flow)")),
        Some((
            "flow".to_owned(),
            Name::qualified("state-flow.core", "flow")
        ))
    );
    assert_eq!(
        var_alias(&form("(def flow (var local))")),
        Some(("flow".to_owned(), Name::simple("local")))
    );
    let compiled = macro_var_form("lib.flows", "twice", form("x").span);
    let def = Spanned::new(
        Form::List(vec![form("def"), form("twice"), compiled]),
        form("x").span,
    );
    assert_eq!(
        var_alias(&def),
        Some(("twice".to_owned(), Name::qualified("lib.flows", "twice")))
    );
}

#[test]
fn other_defs_record_no_target() {
    for source in [
        "(def flow other)",
        "(def flow (var a b))",
        "(def ns/flow #'other)",
        "(def flow #'other 1)",
        "(def flow (quote #'other))",
        "(defn flow [] #'other)",
        "(def flow (clojure.core/__cljn-macro-var other))",
    ] {
        assert_eq!(var_alias(&form(source)), None, "{source}");
    }
}
