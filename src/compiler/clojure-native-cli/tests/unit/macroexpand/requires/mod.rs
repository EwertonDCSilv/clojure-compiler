//! Unit tests for requires.rs.

use super::*;

fn refs(source: &str) -> Refs {
    Refs::from_forms(&clojure_reader::read_all(0, source).expect("reader"))
}

#[test]
fn the_ns_libspecs_give_aliases_and_referred_names() {
    let refs = refs("(ns app (:require [lib.a :as a :refer [f]]))");
    assert_eq!(refs.alias("a"), Some("lib.a"));
    assert_eq!(refs.refer_targets("f").collect::<Vec<_>>(), ["lib.a"]);
    assert_eq!(refs.alias("b"), None);
}

#[test]
fn a_top_level_alias_call_adds_its_alias() {
    // `(alias 'u 'lib.util)` after the `ns` form (#1255).
    let refs = refs("(ns app (:require lib.util)) (alias 'u 'lib.util) (u/twice 1)");
    assert_eq!(refs.alias("u"), Some("lib.util"));
}

#[test]
fn a_group_without_ns_still_reads_its_alias_calls() {
    let refs = refs("(alias 'c 'clojure.core) (c/inc 1)");
    assert_eq!(refs.alias("c"), Some("clojure.core"));
}
