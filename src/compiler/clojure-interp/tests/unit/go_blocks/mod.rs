//! Unit tests for go_blocks.rs: `go` blocks over the stdlib's
//! `clojure.core.async`.

use crate::test_support::with_core;
use std::collections::HashMap;
use std::rc::Rc;

/// The stdlib namespaces a `go` program requires.
const ASYNC: [(&str, &str); 2] = [
    (
        "clojure.core.async",
        include_str!("../../../../../stdlib/clojure/core/async.clj"),
    ),
    (
        "clojure.core.async.impl.protocols",
        include_str!("../../../../../stdlib/clojure/core/async/impl/protocols.clj"),
    ),
];

/// The output of `source`, evaluated after an `ns` form that requires
/// `clojure.core.async`, and the dispatch queue run to empty; `erro: ` and
/// the message on failure.
fn run(refer: &str, source: &str) -> String {
    let mut interp = with_core().expect("core");
    interp.declare_builtin_namespaces(Rc::new(HashMap::from(ASYNC)));
    let program = format!("(ns t (:require [clojure.core.async :as a {refer}])) {source}");
    let result = interp
        .eval_file("t.clj", &program)
        .and_then(|_| interp.run_pending_async());
    match result {
        Ok(_) => interp.take_output(),
        Err(error) => format!("erro: {}", error.msg),
    }
}

#[test]
fn a_go_block_parks_on_a_take_and_its_channel_yields_the_value() {
    let source = "(println (a/<!! (go (+ 1 (<! (go 41))))))";
    assert_eq!(run(":refer [go <!]", source), "42\n");
}

#[test]
fn an_aliased_go_loop_parks_until_the_channel_closes() {
    let source = "(let [in (a/chan) out (a/chan)] \
                  (a/go (loop [acc 0] (let [v (a/<! in)] (if (nil? v) (a/>! out acc) (recur (+ acc v)))))) \
                  (doseq [x [1 2 3]] (a/>!! in x)) (a/close! in) (println (a/<!! out)))";
    assert_eq!(run("", source), "6\n");
}

#[test]
fn queued_blocks_run_after_the_last_form() {
    let source = "(go (println :late)) (println :first)";
    assert_eq!(run(":refer [go]", source), ":first\n:late\n");
}

#[test]
fn a_local_named_go_and_an_unreferred_go_are_ordinary_calls() {
    assert_eq!(run(":refer [go]", "(println (let [go inc] (go 1)))"), "2\n");
    let unreferred = run("", "(defn go [x] (* 2 x)) (println (go 4))");
    assert_eq!(unreferred, "8\n");
}

#[test]
fn a_park_the_rewrite_rejects_fails_with_its_message() {
    let out = run(
        ":refer [go <!]",
        "(go (try (<! (a/chan)) (catch Exception e e)))",
    );
    assert!(
        out.starts_with("erro: ") && out.contains("dentro de try"),
        "{out}"
    );
}

#[test]
fn without_core_async_running_pending_work_does_nothing() {
    let mut interp = with_core().expect("core");
    assert!(interp.run_pending_async().is_ok());
}
