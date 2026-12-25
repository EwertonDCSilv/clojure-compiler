//! Unit tests for source_context.rs: top-level `alias` calls (#1127) and
//! `require` calls (#1311).

use super::*;

fn aliases(source: &str) -> Vec<(String, String)> {
    let form = crate::read_all(0, source).expect("reader").remove(0);
    top_level_aliases(&form)
}

fn pair(alias: &str, ns: &str) -> (String, String) {
    (alias.to_owned(), ns.to_owned())
}

#[test]
fn a_quoted_alias_call_names_its_pair_also_nested_in_top_level_bodies() {
    assert_eq!(
        aliases("(alias 's 'clojure.string)"),
        [pair("s", "clojure.string")]
    );
    assert_eq!(aliases("(clojure.core/alias 's 'a.b)"), [pair("s", "a.b")]);
    assert_eq!(
        aliases("(try (alias 'a 'x) (catch Exception e (alias 'b 'y)) (finally (alias 'c 'z)))"),
        [pair("a", "x"), pair("b", "y"), pair("c", "z")]
    );
    assert_eq!(
        aliases("(do (when ok (alias 'd 'w)) (when-not ok (alias 'e 'v)))"),
        [pair("d", "w"), pair("e", "v")]
    );
}

#[test]
fn other_forms_and_unquoted_or_qualified_arguments_name_no_alias() {
    assert!(aliases("(alias s 'clojure.string)").is_empty());
    assert!(aliases("(alias 'a/s 'clojure.string)").is_empty());
    assert!(aliases("(alias 's)").is_empty());
    assert!(aliases("(other/alias 's 'x)").is_empty());
    assert!(aliases("(let [x 1] (alias 's 'x))").is_empty());
    assert!(aliases("(when)").is_empty());
    assert!(aliases("[alias 's 'x]").is_empty());
}

#[test]
fn a_later_keyword_resolves_through_a_top_level_alias() {
    let resolver = Resolver::new("main");
    let forms =
        crate::read_source(0, "(alias 'st 'clojure.string) ::st/k", &resolver).expect("reader");
    assert_eq!(forms[1].node.to_string(), ":clojure.string/k");
}

#[test]
fn a_use_libspec_gives_its_alias_and_only_names_as_require_does() {
    // `:use [lib :as m :only [v]]` aliases `m` and refers `v` (#1256).
    let resolver = Resolver::new("main");
    let source = "(ns u (:use [a.b :as m :only [v]] (c [d :as cd]))) [::m/x `v ::cd/y]";
    let forms = crate::read_source(0, source, &resolver).expect("reader");
    assert_eq!(forms[1].node.to_string(), "[:a.b/x (quote a.b/v) :c.d/y]");
}

#[test]
fn a_require_libspec_still_ignores_only() {
    let resolver = Resolver::new("main");
    let source = "(ns u (:require [a.b :as m :only [v]])) `v";
    let forms = crate::read_source(0, source, &resolver).expect("reader");
    assert_eq!(forms[1].node.to_string(), "(quote u/v)");
}

#[test]
fn a_referred_name_list_resolves_as_a_vector_does() {
    // `:only (names)`, as algo.monads writes it, and `:refer (names)` (#1269).
    let resolver = Resolver::new("main");
    let source = "(ns u (:use [a.b :only (v w)]) (:require [c.d :refer (x)])) [`v `w `x `y]";
    let forms = crate::read_source(0, source, &resolver).expect("reader");
    assert_eq!(
        forms[1].node.to_string(),
        "[(quote a.b/v) (quote a.b/w) (quote c.d/x) (quote u/y)]"
    );
}

#[test]
fn a_top_level_require_names_its_as_aliases() {
    // `(require '[lib :as a])` outside `ns` aliases as `ns` does (#1311).
    assert_eq!(
        aliases("(require '[lib.greet :as g] 'lib.plain '[lib.meta :as-alias m])"),
        [pair("g", "lib.greet"), pair("m", "lib.meta")]
    );
    assert_eq!(
        aliases("(when ok (clojure.core/require '[a.b :as ab]))"),
        [pair("ab", "a.b")]
    );
    assert!(aliases("(require '[a [b :as bb]])").is_empty());
    assert!(aliases("(require '[a :as x/y])").is_empty());
}

#[test]
fn top_level_requires_unquote_literal_libspecs_only() {
    let specs = |source: &str| {
        let form = crate::read_all(0, source).expect("reader").remove(0);
        top_level_requires(&form)
            .iter()
            .map(|spec| format!("{:?}", spec.node))
            .collect::<Vec<_>>()
    };
    let read = |source: &str| {
        format!(
            "{:?}",
            crate::read_all(0, source).expect("reader").remove(0).node
        )
    };
    assert_eq!(
        specs("(do (require 'a.b '[c.d :as cd] :reload))"),
        [read("a.b"), read("[c.d :as cd]")]
    );
    assert!(specs("(require (symbol \"a.b\"))").is_empty());
    assert!(specs("(require 'a.b lib)").is_empty());
    assert!(specs("(defn f [] (require 'a.b))").is_empty());
}

#[test]
fn requires_in_load_time_expressions_are_top_level() {
    let specs = |source: &str| {
        let form = crate::read_all(0, source).expect("reader").remove(0);
        top_level_requires(&form)
            .iter()
            .map(|spec| format!("{:?}", spec.node))
            .collect::<Vec<_>>()
    };
    let read = |source: &str| {
        format!(
            "{:?}",
            crate::read_all(0, source).expect("reader").remove(0).node
        )
    };
    assert_eq!(
        specs("(def ok? (and (try (require '[a.b]) true (catch Exception _ false)) x))"),
        [read("[a.b]")]
    );
    assert_eq!(
        specs("(def ^:private x \"doc\" (or y (require 'c.d)))"),
        [read("c.d")]
    );
    assert_eq!(
        specs("(if t (require 'e) (require 'f))"),
        [read("e"), read("f")]
    );
    assert_eq!(
        specs("(let [x (require 'g)] (require 'h))"),
        [read("g"), read("h")]
    );
    assert!(specs("(def f (fn [] (require 'i)))").is_empty());
    assert!(specs("(let [f #(require 'j)] f)").is_empty());
}
