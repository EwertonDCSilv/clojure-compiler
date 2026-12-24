//! Unit tests for prefix_lists.rs.

use super::*;

fn flattened(source: &str) -> Result<String, Diagnostic> {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    Ok(flatten(forms)?
        .iter()
        .map(|form| form.node.to_string())
        .collect::<Vec<_>>()
        .join("\n"))
}

fn error_of(source: &str) -> (String, String) {
    let error = flattened(source).expect_err("malformed prefix list");
    let span = error.span.expect("span");
    let text = source[span.start as usize..span.end as usize].to_string();
    (error.message, text)
}

#[test]
fn prefix_vectors_and_lists_become_their_libspecs() {
    assert_eq!(
        flattened(
            "(ns a (:require [clojure [set :as s] string] (clojure.java [io :as io]) [b :as bb]) \
             (:use [clojure [walk :only (keywordize-keys)]]))"
        )
        .unwrap(),
        "(ns a (:require [clojure.set :as s] clojure.string [clojure.java.io :as io] [b :as bb]) \
         (:use [clojure.walk :only (keywordize-keys)]))"
    );
}

#[test]
fn forms_without_prefix_lists_are_unchanged() {
    for source in [
        "(ns a (:require [b] [c :as cc] d) (:import (java.io File)))",
        "(defn f [] (quote (:require (x y))))",
        "(require (quote [clojure [set :as s]]))",
    ] {
        assert_eq!(flattened(source).unwrap(), source);
    }
}

#[test]
fn a_vector_libspec_name_may_hold_periods_but_a_bare_name_may_not() {
    assert_eq!(
        flattened("(ns a (:require [p [q.r :as r]]))").unwrap(),
        "(ns a (:require [p.q.r :as r]))"
    );
    let (message, text) = error_of("(ns a (:require [clojure set.x]))");
    assert!(
        message.contains("'set.x'") && message.contains("'clojure'"),
        "{message}"
    );
    assert_eq!(text, "set.x");
}

#[test]
fn malformed_prefix_lists_are_e0137() {
    for (source, offending) in [
        ("(ns a (:require ()))", "()"),
        ("(ns a (:require (\"p\" q)))", "(\"p\" q)"),
        ("(ns a (:require [p x/y]))", "x/y"),
        ("(ns a (:require [p [q r]]))", "[q r]"),
        ("(ns a (:require [p []]))", "[]"),
        ("(ns a (:require [p [\"q\" :as r]]))", "\"q\""),
    ] {
        let error = flattened(source).expect_err(source);
        assert_eq!(error.code, "E0137", "{source}");
        let span = error.span.expect("span");
        assert_eq!(&source[span.start as usize..span.end as usize], offending);
    }
}
