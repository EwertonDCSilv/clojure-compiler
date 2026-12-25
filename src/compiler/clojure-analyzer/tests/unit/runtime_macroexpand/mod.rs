//! Unit tests for runtime_macroexpand.rs.

use super::*;

fn form(source: &str) -> SForm {
    clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0)
}

fn folded(steps: Steps, arg: &str) -> String {
    let arg = form(arg);
    let mut counter = 0;
    let mut gensym = |prefix: &str| {
        counter += 1;
        format!("{prefix}{counter}")
    };
    fold(steps, std::slice::from_ref(&arg), arg.span, &mut gensym)
        .expect("one operand")
        .node
        .to_string()
}

#[test]
fn the_call_names_select_the_steps() {
    assert_eq!(Steps::of("macroexpand-1"), Some(Steps::Once));
    assert_eq!(Steps::of("macroexpand"), Some(Steps::Fully));
    assert_eq!(Steps::of("macroexpand-all"), None);
}

#[test]
fn a_quoted_core_macro_call_folds_to_its_expansion() {
    assert_eq!(folded(Steps::Once, "'(when a b)"), "(quote (if a (do b)))");
    assert_eq!(
        folded(Steps::Fully, "'(clojure.core/-> a (f b) g)"),
        "(quote (g (f a b)))"
    );
}

#[test]
fn one_step_stops_where_the_fixed_point_continues() {
    assert_eq!(
        folded(Steps::Once, "'(when-not a b)"),
        "(quote (if a nil (do b)))"
    );
    assert_eq!(
        folded(Steps::Once, "'(-> a (when b))"),
        "(quote (when a b))"
    );
    assert_eq!(
        folded(Steps::Fully, "'(-> a (when b))"),
        "(quote (if a (do b)))"
    );
}

#[test]
fn a_form_without_a_core_macro_head_is_returned() {
    for arg in ["'(inc 1)", "'[:not :a :list]", "'(other/when a b)", "'()"] {
        assert_eq!(folded(Steps::Fully, arg), format!("(quote {})", &arg[1..]));
    }
}

#[test]
fn a_computed_form_is_checked_at_run_time() {
    let text = folded(Steps::Once, "form");
    assert!(
        text.starts_with("(clojure.core/__cljn-macroexpand form (quote #{-> ->> .."),
        "{text}"
    );
}

#[test]
fn another_arity_is_left_to_the_analyzer() {
    let mut gensym = |prefix: &str| prefix.to_owned();
    let span = form("x").span;
    assert!(fold(Steps::Once, &[], span, &mut gensym).is_none());
}

#[test]
fn the_macro_table_holds_the_core_macros() {
    assert!(CORE_MACRO_NAMES.contains(&"when-not"));
    assert!(!CORE_MACRO_NAMES.contains(&"if"));
    assert!(core_macro_call(&form("(clojure.core/when a)")).is_some());
    assert!(core_macro_call(&form("(when)")).is_some());
}

#[test]
fn a_core_macro_without_a_shared_expander_is_checked_at_run_time() {
    for arg in ["'(defn f [x] x)", "'(time x)"] {
        let text = folded(Steps::Fully, arg);
        let expected = format!("(clojure.core/__cljn-macroexpand (quote {}) ", &arg[1..]);
        assert!(text.starts_with(&expected), "{text}");
    }
}

#[test]
fn core_macro_names_are_unqualified_or_core_qualified() {
    assert!(is_core_macro(&Name::simple("and")));
    assert!(is_core_macro(&Name::qualified("clojure.core", "when")));
    assert!(!is_core_macro(&Name::qualified("other", "and")));
    assert!(!is_core_macro(&Name::simple("inc")));
}

#[test]
fn the_macro_table_quotes_every_name() {
    let span = form("x").span;
    let text = macro_table(span).node.to_string();
    assert!(text.starts_with("(quote #{-> ->> .. amap"), "{text}");
    assert_eq!(text.matches(' ').count(), CORE_MACRO_NAMES.len());
}

#[test]
fn the_resolution_table_follows_the_namespace_mappings() {
    let span = form("x").span;
    let plain = macro_resolution_table(&NsEnv::default(), &[], span)
        .node
        .to_string();
    assert!(plain.contains(" when when"), "{plain}");
    assert!(plain.contains("clojure.core/when when"), "{plain}");
    let mut env = NsEnv::default();
    env.exclude_core("when");
    let renamed = macro_resolution_table(&env, &[("w", "when"), ("x", "inc")], span)
        .node
        .to_string();
    assert!(!renamed.contains(" when when"), "{renamed}");
    assert!(renamed.contains("clojure.core/when when"), "{renamed}");
    assert!(renamed.contains(" w when"), "{renamed}");
    assert!(!renamed.contains(" x inc"), "{renamed}");
}
