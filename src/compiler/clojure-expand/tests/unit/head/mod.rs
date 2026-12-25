//! Unit tests for head.rs.

use super::*;

fn name(ns: Option<&str>, local: &str) -> Name {
    Name {
        ns: ns.map(str::to_owned),
        name: local.to_owned(),
    }
}

fn no_locals(_: &str) -> bool {
    false
}

#[test]
fn special_forms_round_trip_and_other_names_are_not_special() {
    for (spelling, form) in SPECIAL_FORMS {
        assert_eq!(SpecialForm::named(spelling), Some(form));
        assert_eq!(form.name(), spelling);
    }
    assert_eq!(SpecialForm::named("let"), None);
    assert_eq!(SpecialForm::named("fn"), None);
    assert_eq!(SpecialForm::named("when"), None);
}

#[test]
fn special_forms_are_recognized_before_locals() {
    let env = NsEnv::default();
    let every = |_: &str| true;
    assert_eq!(
        classify_head(&name(None, "if"), &every, &env),
        Head::Special(SpecialForm::If)
    );
    assert_eq!(
        classify_head(&name(Some("clojure.core"), "let*"), &every, &env),
        Head::Special(SpecialForm::Let)
    );
}

#[test]
fn a_local_shadows_macros_but_not_a_qualified_core_name() {
    let env = NsEnv::default();
    let when_is_local = |n: &str| n == "when";
    assert_eq!(
        classify_head(&name(None, "when"), &when_is_local, &env),
        Head::Local
    );
    assert_eq!(
        classify_head(&name(Some("clojure.core"), "when"), &when_is_local, &env),
        Head::Core("when")
    );
    assert_eq!(
        classify_head(&name(None, "cond"), &when_is_local, &env),
        Head::Core("cond")
    );
}

#[test]
fn namespace_exclusions_renames_and_definitions_decide_core_names() {
    let mut env = NsEnv::default();
    env.exclude_core("when");
    env.rename_core("->", "thread");
    env.define("cond");
    assert_eq!(
        classify_head(&name(None, "when"), &no_locals, &env),
        Head::Namespace
    );
    assert_eq!(
        classify_head(&name(None, "thread"), &no_locals, &env),
        Head::Core("->")
    );
    assert_eq!(
        classify_head(&name(None, "->"), &no_locals, &env),
        Head::Namespace
    );
    assert_eq!(
        classify_head(&name(None, "cond"), &no_locals, &env),
        Head::Namespace
    );
    assert_eq!(
        classify_head(&name(None, "and"), &no_locals, &env),
        Head::Core("and")
    );
    env.define("thread");
    assert_eq!(
        classify_head(&name(None, "thread"), &no_locals, &env),
        Head::Namespace
    );
}

#[test]
fn other_namespaces_are_qualified_names() {
    let env = NsEnv::default();
    assert_eq!(
        classify_head(&name(Some("my.ns"), "when"), &no_locals, &env),
        Head::Qualified
    );
    assert_eq!(
        classify_head(&name(Some("my.ns"), "if"), &no_locals, &env),
        Head::Qualified
    );
}
