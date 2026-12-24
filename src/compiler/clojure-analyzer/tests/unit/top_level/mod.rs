//! Unit tests for top_level.rs.

use super::*;

fn params(source: &str) -> Option<(Vec<String>, Option<String>)> {
    let form = clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0);
    parse_params(&form)
}

#[test]
fn parse_params_splits_fixed_and_rest_names() {
    assert_eq!(params("[]"), Some((vec![], None)));
    assert_eq!(params("[a b]"), Some((vec!["a".into(), "b".into()], None)));
    assert_eq!(
        params("[a & more]"),
        Some((vec!["a".into()], Some("more".into())))
    );
    assert_eq!(
        params("[^long a & ^:m xs]"),
        Some((vec!["a".into()], Some("xs".into())))
    );
}

#[test]
fn parse_params_rejects_anything_but_one_name_after_the_rest_marker() {
    for source in [
        "[a &]",
        "[a & b c]",
        "[a & b & c]",
        "[a & &]",
        "[a & [b]]",
        "[[a] b]",
        "[a/b]",
        "(a b)",
    ] {
        assert_eq!(params(source), None, "source: {source}");
    }
}

fn defn_arities(source: &str) -> Option<Vec<usize>> {
    let form = clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0);
    match_defn(&form).map(|(_, methods)| methods.iter().map(|m| m.0.len()).collect())
}

#[test]
fn match_defn_skips_docstring_and_attribute_maps() {
    assert_eq!(
        defn_arities("(defn f \"doc\" {:added \"1\"} [x] x)"),
        Some(vec![1])
    );
    assert_eq!(
        defn_arities("(defn f {:added \"1\"} [x y] x)"),
        Some(vec![2])
    );
    assert_eq!(
        defn_arities("(defn f \"doc\" ([x] x) ([x y] y) {:added \"2\"})"),
        Some(vec![1, 2])
    );
    // A single-arity body ending in a map literal keeps its body.
    assert_eq!(defn_arities("(defn f [x] {:a x})"), Some(vec![1]));
}

#[test]
fn protocol_methods_record_every_signature_arity() {
    let forms = clojure_reader::read_all(0, "(defprotocol P (m [x] [x y] \"doc\") (n [x]))")
        .expect("reader");
    let (name, methods) = match_defprotocol(&forms[0]).expect("defprotocol");
    assert_eq!(name, "P");
    assert_eq!(
        methods,
        vec![("m".to_string(), vec![1, 2]), ("n".to_string(), vec![1])]
    );
}

#[test]
fn extend_type_joins_arities_of_the_same_method() {
    let source = "(extend-type R P (m [x] 1) (m [x y] 2) (n ([x] 3) ([x y z] 4)))";
    let forms = clojure_reader::read_all(0, source).expect("reader");
    let (target, impls) = match_extend_type(&forms[0]).expect("extend-type");
    assert_eq!(target, "R");
    let arities: Vec<(String, Vec<usize>)> = impls
        .iter()
        .map(|(name, decls)| (name.clone(), decls.iter().map(|d| d.0.len()).collect()))
        .collect();
    assert_eq!(
        arities,
        vec![("m".to_string(), vec![1, 2]), ("n".to_string(), vec![1, 3])]
    );
    let rest = clojure_reader::read_all(0, "(extend-type R P (m [x & r] 1))").expect("reader");
    assert!(match_extend_type(&rest[0]).is_none());
}

fn multi_dispatch(source: &str) -> Option<String> {
    let form = clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0);
    match_defmulti(&form).map(|(name, dispatch)| format!("{name} {}", dispatch.node))
}

#[test]
fn match_defmulti_skips_docstring_and_attribute_map() {
    assert_eq!(
        multi_dispatch("(defmulti area :shape)").unwrap(),
        "area :shape"
    );
    assert_eq!(
        multi_dispatch("(defmulti area \"doc\" {:added 1} :shape :default :x)").unwrap(),
        "area :shape"
    );
    assert_eq!(
        multi_dispatch("(defmulti pick {:a 1})").unwrap(),
        "pick {:a 1}"
    );
    assert_eq!(
        multi_dispatch("(defmulti label \"name\")").unwrap(),
        "label \"name\""
    );
    assert_eq!(multi_dispatch("(defmulti area)"), None);
}

#[test]
fn form_aliases_take_use_libspecs_as_require_ones() {
    // `:use [lib :as m]` aliases `m`, as on the JVM (#1256).
    let form = clojure_reader::read_all(0, "(ns u (:require [x.y :as xy]) (:use [a.b :as m] c.d))")
        .expect("reader")
        .remove(0);
    let pair = |alias: &str, ns: &str| (alias.to_owned(), ns.to_owned());
    assert_eq!(
        form_aliases(&form),
        vec![pair("xy", "x.y"), pair("m", "a.b"), pair("c.d", "c.d")]
    );
}

#[test]
fn a_top_level_alias_call_resolves_qualified_calls_after_it() {
    // `(alias 'u 'util)` names `util` for the later forms (#1255).
    let forms = clojure_reader::read_all(
        0,
        "(ns util) (defn twice [x] (* 2 x)) (ns app) (alias 'u 'util) (u/twice 4)",
    )
    .expect("reader");
    // The unit has no compiled core, so only `alias` itself is unresolved;
    // `u/twice` resolves through the alias.
    let diagnostics = analyze(&forms).expect_err("no core in a unit test");
    let messages: Vec<&str> = diagnostics
        .items
        .iter()
        .map(|d| d.message.as_str())
        .collect();
    assert_eq!(messages, ["função não resolvida: alias"]);
}
