//! Unit tests for core_aliases.rs.

use super::*;

fn read(source: &str) -> Vec<SForm> {
    clojure_reader::read_all(0, source).expect("test source should parse")
}

fn printed(forms: &[SForm]) -> Vec<String> {
    forms.iter().map(|form| form.node.to_string()).collect()
}

#[test]
fn aliases_of_clojure_core_become_clojure_core_in_code() {
    let forms = read(
        "(ns app (:require [clojure.core :as c] [clojure.string :as s]))\n\
         (c/when-not x (c/inc [c/map {c/k c/v}]) (s/join ^:m c/str))",
    );
    assert_eq!(
        printed(&canonicalize(&forms))[1],
        "(clojure.core/when-not x (clojure.core/inc [clojure.core/map {clojure.core/k clojure.core/v}]) (s/join ^{:m true} clojure.core/str))"
    );
}

#[test]
fn quoted_data_and_other_namespaces_keep_their_alias() {
    let forms = read(
        "(ns app (:require [clojure.core :as c]))\n\
         (f 'c/x (quote (c/y)))\n\
         (ns other)\n\
         (c/inc 1)",
    );
    let out = printed(&canonicalize(&forms));
    assert_eq!(out[1], "(f (quote c/x) (quote (c/y)))");
    assert_eq!(out[3], "(c/inc 1)");
}

#[test]
fn only_aliases_of_clojure_core_are_collected() {
    let ns = &read("(ns app (:require [clojure.core :as c] clojure.core [clojure.set :as c2]))")[0];
    assert_eq!(core_aliases(ns), HashSet::from(["c".to_string()]));
}

#[test]
fn a_top_level_alias_call_aliases_clojure_core_for_the_later_forms() {
    // `(alias 'c 'clojure.core)`, as clojure.spec.alpha writes it (#1255).
    let forms = read(
        "(ns al) (c/inc 0) (alias 'c 'clojure.core) (c/and x (c/inc x)) \
         (alias 's 'clojure.string) (s/join c/str) (ns other) (c/inc 1)",
    );
    let out = printed(&canonicalize(&forms));
    assert_eq!(out[1], "(c/inc 0)", "an earlier form keeps the qualifier");
    assert_eq!(out[3], "(clojure.core/and x (clojure.core/inc x))");
    assert_eq!(out[5], "(s/join clojure.core/str)");
    assert_eq!(out[7], "(c/inc 1)", "the alias ends with its namespace");
}
