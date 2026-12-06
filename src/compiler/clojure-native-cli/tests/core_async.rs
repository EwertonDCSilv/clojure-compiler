//! The single-threaded `clojure.core.async` subset (ADR-0023, #369).
//!
//! The JVM-matched behavior is covered by the conformance case
//! `c.clojure_core_async.channels_and_go`; these tests cover the native-only
//! contracts, which the JVM cannot show deterministically or at all: a yield
//! point that can never complete throws instead of hanging, queued work runs at
//! program exit, an exception escaping queued work is reported and the queue
//! continues, and a park in an unsupported `go` position is a build error.

use std::path::PathBuf;
use std::process::{Command, Output};

const NS: &str = "(ns app.main (:require [clojure.core.async :as a :refer [go <! >! chan]]))\n";

/// Writes `source` to an isolated directory and builds it into `app`.
fn build(name: &str, source: &str) -> (PathBuf, Output) {
    let dir = std::env::temp_dir().join(format!("cljn-async-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.clj"), format!("{NS}{source}")).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(dir.join("main.clj"))
        .arg("-o")
        .arg(dir.join("app"))
        .output()
        .unwrap();
    (dir, output)
}

/// Builds and runs `source`, returning its success, stdout and stderr; the
/// build must succeed.
fn run(name: &str, source: &str) -> (bool, String, String) {
    let (dir, output) = build(name, source);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let run = Command::new(dir.join("app")).output().unwrap();
    (
        run.status.success(),
        String::from_utf8(run.stdout).unwrap(),
        String::from_utf8(run.stderr).unwrap(),
    )
}

#[test]
fn a_take_that_no_queued_work_can_complete_throws_instead_of_hanging() {
    let source = "(println (try (a/<!! (chan)) (catch IllegalStateException e (.getMessage e))))\n\
                  (println (try (a/>!! (chan) 1) (catch IllegalStateException e :put-deadlock)))\n\
                  (a/<!! (chan))\n";
    let (ok, stdout, stderr) = run("deadlock", source);
    assert!(!ok, "an uncaught deadlock must fail the process");
    assert_eq!(
        stdout,
        "<!!: nenhuma tarefa pendente pode completar a operação \
         (deadlock em core.async de thread única)\n:put-deadlock\n"
    );
    assert!(stderr.contains("deadlock"), "{stderr}");
}

#[test]
fn queued_work_runs_at_program_exit() {
    let source = "(def c (chan))\n\
                  (go (println :got (<! c)))\n\
                  (a/put! c :late)\n\
                  (println :last-form)\n";
    let (ok, stdout, _) = run("exit", source);
    assert!(ok);
    assert_eq!(stdout, ":last-form\n:got :late\n");
}

#[test]
fn an_exception_in_queued_work_is_reported_and_the_queue_continues() {
    let source = "(go (throw (ex-info \"boom\" {})))\n\
                  (println :after (a/<!! (go :ok)))\n";
    let (ok, stdout, stderr) = run("uncaught", source);
    assert!(ok);
    assert_eq!(stdout, ":after :ok\n");
    assert!(
        stderr.starts_with("Exception in thread \"async-dispatch-1\" "),
        "{stderr}"
    );
    assert!(stderr.contains("boom"), "{stderr}");
}

#[test]
fn a_go_loop_over_many_parks_keeps_a_bounded_stack() {
    let source = "(def c (chan 10))\n\
                  (def done (go (loop [n 0] (if-let [v (<! c)] (recur (+ n v)) n))))\n\
                  (go (dotimes [_ 100000] (>! c 1)) (a/close! c))\n\
                  (println (a/<!! done))\n";
    let (ok, stdout, stderr) = run("long-loop", source);
    assert!(ok, "{stderr}");
    assert_eq!(stdout, "100000\n");
}

#[test]
fn a_park_inside_fn_within_go_is_a_build_error() {
    let (_, output) = build("park-in-fn", "(go (map (fn [x] (<! x)) [(chan)]))\n");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("E0100"), "{stderr}");
    assert!(
        stderr.contains("<! ou >! dentro de fn não é suportado em go"),
        "{stderr}"
    );
}

#[test]
fn unsupported_api_names_do_not_resolve() {
    let (_, output) = build("alts", "(a/alts!! [(chan)])\n");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("alts!!"), "{stderr}");
}
