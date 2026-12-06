//! Unit tests for protocol_interop.rs.

use super::*;

fn target(source: &str) -> SForm {
    clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0)
}

#[test]
fn hints_are_reduced_to_their_simple_class_name() {
    assert_eq!(
        hint_name(&target("^io.pedestal.interceptor.OnEnter c")),
        Some("OnEnter")
    );
    assert_eq!(hint_name(&target("^OnEnter c")), Some("OnEnter"));
    assert_eq!(hint_name(&target("^{:tag a.b.Handler} c")), Some("Handler"));
}

#[test]
fn targets_without_a_class_hint_have_no_hint_name() {
    assert_eq!(hint_name(&target("c")), None);
    assert_eq!(hint_name(&target("^:private c")), None);
    assert_eq!(hint_name(&target("^{:doc \"x\"} c")), None);
    assert_eq!(hint_name(&target("^{:tag \"String\"} c")), None);
}

#[test]
fn a_method_belongs_to_the_protocol_with_the_greatest_first_id_below_it() {
    let protocols: HashMap<String, i64> = [
        ("OnEnter".to_string(), 1),
        ("OnError".to_string(), 2),
        ("Named".to_string(), 4),
    ]
    .into_iter()
    .collect();
    assert!(declares_method(&protocols, 1, 1));
    assert!(declares_method(&protocols, 2, 3));
    assert!(declares_method(&protocols, 4, 4));
    assert!(!declares_method(&protocols, 1, 2));
    assert!(!declares_method(&protocols, 4, 3));
}

const PROTOCOLS: &str = "(ns a.b) (defprotocol P (enter [this c])) (defprotocol Q (leave [this c]))
                         (defn enter [x] x) (defn leave [x] x)";

/// The callee of `run`'s body call, as `Debug` text, or the first error code.
fn run_callee(body: &str) -> Result<String, String> {
    let source = format!("{PROTOCOLS} (defn run [x] {body})");
    let forms = clojure_reader::read_all(0, &source).expect("reader");
    let program = crate::analyze(&forms).map_err(|d| d.items[0].code.to_string())?;
    let run = program
        .functions
        .iter()
        .find(|f| f.name == "a_b__run")
        .expect("run");
    match &run.methods[0].body {
        Ast::Call { callee, .. } => Ok(format!("{callee:?}")),
        other => panic!("not a call: {other:?}"),
    }
}

#[test]
fn a_protocol_hint_calls_the_protocol_method_not_a_same_named_defn() {
    assert_eq!(
        run_callee("(.enter ^a.b.P x 1)"),
        Ok(format!("{:?}", Callee::Fn("enter".to_string())))
    );
    assert_eq!(
        run_callee("(.leave ^Q x 1)"),
        Ok(format!("{:?}", Callee::Fn("leave".to_string())))
    );
}

#[test]
fn a_class_hint_or_no_hint_keeps_the_host_registry_lowering() {
    assert_ne!(
        run_callee("(.length ^String x)"),
        Ok(format!("{:?}", Callee::Fn("length".to_string())))
    );
    assert_eq!(run_callee("(.enter x 1)"), Err("E0141".to_string()));
}

#[test]
fn a_method_of_another_protocol_or_a_wrong_arity_is_rejected() {
    assert_eq!(run_callee("(.leave ^P x 1)"), Err("E0141".to_string()));
    assert_eq!(run_callee("(.enter ^P x)"), Err("E0103".to_string()));
}
