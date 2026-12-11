//! Stop signals for programs without an HTTP server (#647).
//!
//! `cljn.process/stop-handler!` turns SIGTERM and SIGINT into a stop request that
//! `cljn.process/stop-requested?` reports, so a worker loop leaves through its
//! normal path and runs its `finally`. Without the handler the signals keep
//! their default action and terminate the process.

use std::io::{BufRead, BufReader, Read};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

/// Worker loop that stops on request; `INSTALL` is replaced by the handler call.
const PROGRAM: &str = r#"(ns stop.core (:require [cljn.process :as process]))
(defn -main []
  INSTALL
  (println "ready")
  (flush)
  (try
    (loop [n 0] (if (process/stop-requested?) n (recur (inc n))))
    (println "loop-exited")
    (finally (println "finally-ran") (flush))))
(-main)"#;

/// Creates an isolated scratch directory for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cljn-stop-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Builds `source` as `main.clj` inside `dir` and returns the executable path.
fn build(dir: &Path, source: &str) -> PathBuf {
    let input = dir.join("main.clj");
    let exe = dir.join("app");
    std::fs::write(&input, source).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(&input)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "build falhou: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    exe
}

/// Waits up to ten seconds for `child`, killing it on timeout so a broken
/// handler fails the test instead of hanging it.
fn wait_bounded(child: &mut Child) -> ExitStatus {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("o programa não terminou após o sinal");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Runs the worker with `install` as its first form, sends `signal` once it is
/// ready, and returns its exit status and the output printed after "ready".
fn run_signalled(name: &str, install: &str, signal: &str) -> (ExitStatus, String) {
    let dir = scratch(name);
    let exe = build(&dir, &PROGRAM.replace("INSTALL", install));
    let mut child = Command::new(&exe).stdout(Stdio::piped()).spawn().unwrap();
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    let mut ready = String::new();
    reader.read_line(&mut ready).unwrap();
    assert_eq!(ready, "ready\n");
    let sent = Command::new("kill")
        .arg(format!("-{signal}"))
        .arg(child.id().to_string())
        .status()
        .unwrap();
    assert!(sent.success());
    let status = wait_bounded(&mut child);
    let mut rest = String::new();
    reader.read_to_string(&mut rest).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    (status, rest)
}

#[test]
fn sigterm_leaves_the_loop_and_runs_finally() {
    let (status, out) = run_signalled("term", "(process/stop-handler!)", "TERM");
    assert!(status.success(), "status: {status:?}");
    assert_eq!(out, "loop-exited\nfinally-ran\n");
}

#[test]
fn sigint_leaves_the_loop_and_runs_finally() {
    let (status, out) = run_signalled("int", "(process/stop-handler!)", "INT");
    assert!(status.success(), "status: {status:?}");
    assert_eq!(out, "loop-exited\nfinally-ran\n");
}

#[test]
fn without_the_handler_sigterm_keeps_its_default_action() {
    let (status, out) = run_signalled("default", "nil", "TERM");
    assert_eq!(status.signal(), Some(15), "status: {status:?}");
    assert_eq!(out, "");
}
