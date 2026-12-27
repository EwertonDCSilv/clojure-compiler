//! Unit tests for go_blocks.rs.

use super::*;
use clojure_syntax::{Form, Name};

const NS: &str = "(ns app (:require [clojure.core.async :as a :refer [go <!]]))";

/// The single form of `text`.
fn read_one(text: &str) -> SForm {
    clojure_reader::read_all(0, text).expect("reader").remove(0)
}

/// The symbol `text`.
fn sym(text: &str) -> Name {
    match read_one(text).node {
        Form::Symbol(name) => name,
        other => panic!("not a symbol: {other:?}"),
    }
}

#[test]
fn names_follow_the_namespace_alias_refer_and_full_name() {
    let names = async_names(&read_one(NS));
    assert!(names.names(&sym("go"), "go"));
    assert!(names.names(&sym("a/>!"), ">!"));
    assert!(names.names(&sym("clojure.core.async/<!"), "<!"));
    assert!(!names.names(&sym(">!"), ">!"), ">! is not referred");
    assert!(!names.names(&sym("other/go"), "go"));
}

#[test]
fn a_refer_all_names_every_var_unqualified() {
    let names = async_names(&read_one(
        "(ns app (:require [clojure.core.async :refer :all]))",
    ));
    assert!(names.all);
    assert!(names.names(&sym(">!"), ">!"));
}

#[test]
fn refer_all_keeps_async_operators_except_explicit_exclusions() {
    let names = async_names(&read_one(
        "(ns app (:require [clojure.core.async :refer :all :exclude (go)]))",
    ));
    assert!(!names.names(&sym("go"), "go"));
    assert!(names.names(&sym("<!"), "<!"));
    assert!(names.names(&sym("clojure.core.async/go"), "go"));
}

#[test]
fn the_program_rewrites_blocks_under_the_latest_namespace() {
    let source = format!("{NS} (go 1) (ns other) (go 2) (def x 3)");
    let forms = clojure_reader::read_all(0, &source).expect("reader");
    let out = rewrite_program(&forms).expect("rewrite");
    let text: Vec<String> = out.iter().map(|form| form.node.to_string()).collect();
    assert!(
        text[1].starts_with("(clojure.core.async/__go"),
        "{}",
        text[1]
    );
    assert_eq!(text[3], "(go 2)", "go is not referred in other");
    assert_eq!(text[4], "(def x 3)");
}

#[test]
fn a_rejected_park_fails_the_program() {
    let source = format!("{NS} (go (try (<! ch) (catch Exception e e)))");
    let forms = clojure_reader::read_all(0, &source).expect("reader");
    assert_eq!(rewrite_program(&forms).unwrap_err().code, "E0100");
}
