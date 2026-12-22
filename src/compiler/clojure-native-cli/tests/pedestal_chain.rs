//! Stage and error order of the compiled `cljn.pedestal.chain` (#673).
//!
//! Characterizes empty chains, missing stages, an interceptor without `:enter`
//! that still leaves, the thrower excluded from its own `:error`, `:leave` and
//! `:error` throws, recovery and the final rethrow, with and without collector
//! stress. The allocation budget of the chain is in `allocation_budget.rs`.

use std::path::PathBuf;
use std::process::Command;

/// Builds `source` in an isolated directory, runs it with the environment
/// `envs` and returns its stdout.
///
/// # Panics
///
/// Panics when the build or the run fails.
fn run(name: &str, source: &str, envs: &[(&str, &str)]) -> String {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("cljn-chain-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.clj"), source).unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(dir.join("main.clj"))
        .arg("-o")
        .arg(dir.join("app"))
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(dir.join("app"))
        .envs(envs.iter().copied())
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    String::from_utf8(run.stdout).unwrap()
}

/// Program printing one trace line per chain scenario.
const PROGRAM: &str = r#"(ns app.core (:require [cljn.pedestal.chain :as chain]))
(defn t [ctx s] (assoc ctx :trace (str (get ctx :trace) s)))
(defn full [n]
  {:enter (fn [c] (t c (str "e" n))) :leave (fn [c] (t c (str "l" n)))
   :error (fn [c e] (t (assoc c :cljn.chain/error e) (str "x" n)))})
(defn run [ics] (try (get (chain/execute {:trace ""} ics) :trace)
                     (catch Throwable e (str "thrown:" (get e :at)))))
(defn -main []
  (println (pr-str (run [])))
  (println (run [{} {:leave (fn [c] (t c "L"))} (full 1)]))
  (println (run [(full 1) {:enter (fn [c] (throw {:at "enter"})) :error (fn [c e] (t c "self"))} (full 2)]))
  (println (run [(full 1) {:error (fn [c e] (t c "R"))} {:leave (fn [c] (throw {:at "leave"}))} (full 2)]))
  (println (run [{:error (fn [c e] (throw {:at "again"}))} {:enter (fn [c] (throw {:at "enter"}))}]))
  (println (run [(full 1) {:enter (fn [c] (t (assoc c :response {:status 204}) "r")) :leave (fn [c] (t c "lr"))} (full 2)]))
  (println (get (chain/execute {:response {:status 200}} [(full 1)]) :trace)))
(-main)"#;

#[test]
fn interceptor_chain_stage_and_error_order() {
    let expected = "\"\"\ne1l1L\nthrown:enter\ne1e2l2Rl1\nthrown:again\ne1rlrl1\nnil\n";
    assert_eq!(run("order", PROGRAM, &[]), expected);
    assert_eq!(
        run("order-gc", PROGRAM, &[("CLJN_GC_STRESS", "1")]),
        expected
    );
}
