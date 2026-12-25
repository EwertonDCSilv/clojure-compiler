//! Unit tests for the lexical scope of user-macro expansion (#1152).

use super::*;
use clojure_value::pr_str;

fn read(source: &str) -> SForm {
    clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0)
}

fn scope_of(names: &[&str]) -> LexicalScope {
    let mut scope = LexicalScope::default();
    names.iter().for_each(|name| scope.bind(*name));
    scope
}

#[test]
fn env_is_nil_without_locals_and_lists_each_name_once_innermost_first() {
    assert!(matches!(env_value(&LexicalScope::default()), Value::Nil));
    let env = env_value(&scope_of(&["a", "b", "a"]));
    assert_eq!(pr_str(&env), "{a nil, b nil}");
}

#[test]
fn only_unqualified_heads_name_locals() {
    let scope = scope_of(&["twice"]);
    assert!(is_local_head(&Name::simple("twice"), &scope));
    assert!(!is_local_head(&Name::simple("other"), &scope));
    let qualified = Name {
        ns: Some("user".into()),
        name: "twice".into(),
    };
    assert!(!is_local_head(&qualified, &scope));
}

#[test]
fn core_binders_follow_the_head_unless_a_local_shadows_it() {
    let empty = LexicalScope::default();
    assert_eq!(core_binder(&read("let"), &empty), Some(Binder::Let));
    assert_eq!(core_binder(&read("fn*"), &empty), Some(Binder::Fn));
    assert_eq!(
        core_binder(&read("clojure.core/letfn"), &empty),
        Some(Binder::Letfn)
    );
    assert_eq!(core_binder(&read("let"), &scope_of(&["let"])), None);
    assert_eq!(core_binder(&read("prn"), &empty), None);
    assert_eq!(core_binder(&read("(f)"), &empty), None);
}
