//! Unit tests for methods added to another namespace's build-time multimethod.

use crate::macroexpand::expand_user_macros;
use clojure_interp::GensymCounter;
use clojure_span::SourceMap;

/// The expanded top-level forms of `source`, one per line, or the error.
fn expanded(source: &str) -> Result<String, String> {
    let resolver = clojure_reader::Resolver::new("user").with_clojure_core();
    let forms = clojure_reader::read_source(0, source, &resolver).expect("reader");
    let mut sources = SourceMap::new();
    sources.add("src0.clj", source);
    expand_user_macros(forms, &GensymCounter::default(), &sources)
        .map(|forms| {
            let lines: Vec<String> = forms.iter().map(|form| form.node.to_string()).collect();
            lines.join("\n")
        })
        .map_err(|diagnostic| format!("{} {}", diagnostic.code, diagnostic.message))
}

/// A macro namespace `m` whose macro `gen` expands to `(emit k)`.
const MACROS: &str = "(ns m) (defmulti emit (fn [k] k)) (defmethod emit :a [_] :from-a) \
                      (defmacro gen [k] (emit k)) ";

/// The last expanded form of `source`.
fn last_form(source: &str) -> String {
    let output = expanded(source).expect(source);
    output.lines().last().unwrap_or_default().to_owned()
}

#[test]
fn a_method_added_by_alias_runs_with_the_helpers_of_its_namespace() {
    let source = format!(
        "{MACROS}(ns u (:require [m :as mm])) (defn helper [] :helped) \
         (defmethod mm/emit :b [_] (helper)) (mm/gen :b)"
    );
    assert_eq!(last_form(&source), ":helped");
}

#[test]
fn a_referred_or_fully_qualified_multimethod_receives_the_method() {
    let referred = format!(
        "{MACROS}(ns u (:require [m :refer [emit gen]])) (defmethod emit :c [_] :c) (gen :c)"
    );
    assert_eq!(last_form(&referred), ":c");
    let qualified =
        format!("{MACROS}(ns u (:require [m])) (defmethod m/emit :d [_] :d) (m/gen :d)");
    assert_eq!(last_form(&qualified), ":d");
}

#[test]
fn a_namespace_with_macros_evaluates_the_method_in_its_own_interpreter() {
    let source = format!(
        "{MACROS}(ns u (:require [m :as mm])) (defn helper [] :own) \
         (defmacro local [] 1) (defmethod mm/emit :e [_] (helper)) (mm/gen :e)"
    );
    assert_eq!(last_form(&source), ":own");
}

#[test]
fn other_defmethods_pass_through_without_registration() {
    let source = format!(
        "{MACROS}(ns u (:require [m :as mm])) (defmethod mm/missing :x [_] 1) \
         (defmulti own identity) (defmethod own :y [_] 2) (mm/gen :a)"
    );
    assert_eq!(last_form(&source), ":from-a");
}

#[test]
fn a_method_that_cannot_be_evaluated_fails_the_build() {
    let source = format!("{MACROS}(ns u (:require [m :as mm])) (defmethod mm/emit (nope) [_] 1)");
    let error = expanded(&source).unwrap_err();
    assert!(
        error.starts_with("E0130 erro ao registrar defmethod de m/emit em build-time:"),
        "{error}"
    );
}
