//! The single-threaded `future` and the piped byte streams over it (#432).
//!
//! The JVM-matched results are covered by the conformance case
//! `e.java_interop.piped_streams_and_future`; these tests cover the native-only
//! contracts: the body runs before `future` returns, and a charset other than
//! UTF-8 is a catchable host error.

use std::path::PathBuf;
use std::process::Command;

/// Builds `source` in an isolated directory, runs it and returns its stdout;
/// the build and the run must both succeed.
fn run(name: &str, source: &str) -> String {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("cljn-future-{name}-{}", std::process::id()));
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
    let run = Command::new(dir.join("app")).output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    String::from_utf8(run.stdout).unwrap()
}

#[test]
fn future_runs_its_body_before_returning() {
    let source = "(def log (atom []))\n\
                  (def f (future (swap! log conj :body) 42))\n\
                  (swap! log conj :after)\n\
                  (println @log (future? f) (future-done? f) (realized? f) @f (deref f))\n";
    assert_eq!(
        run("eager", source),
        "[:body :after] true true true 42 42\n"
    );
}

#[test]
fn a_failed_future_rethrows_on_deref_as_execution_exception() {
    let source = "(def f (future (throw (ex-info \"boom\" {:k 1}))))\n\
                  (println (future-done? f))\n\
                  (println (try @f (catch java.util.concurrent.ExecutionException e\n  \
                  [(ex-message (.getCause e)) (ex-data (.getCause e))])))\n\
                  (println (try (future-call 1) (catch Exception e (:kind (ex-data e)))))\n";
    assert_eq!(
        run("failed", source),
        "true\n[boom {:k 1}]\n:unsupported-host-call\n"
    );
}

#[test]
fn piped_streams_and_get_bytes_follow_the_native_contract() {
    let source = "(ns app (:import [java.io PipedInputStream PipedOutputStream]))\n\
                  (defn kind [f] (try (f) (catch java.io.IOException e (.getMessage e))\n  \
                  (catch Exception e (:kind (ex-data e)))))\n\
                  (def in (PipedInputStream.))\n\
                  (def out (PipedOutputStream.))\n\
                  (.connect in out)\n\
                  (future (try (.write out (.getBytes \"hé\")) (throw (ex-info \"late\" {}))\n  \
                  (finally (.close out))))\n\
                  (println (.read in) (.read in) (.read in) (.read in))\n\
                  (println (kind #(.read (PipedInputStream.)))\n  \
                  (kind #(.getBytes \"a\" \"Latin-1\")) (count (.getBytes \"\" \"utf8\")))\n";
    assert_eq!(
        run("piped", source),
        "104 195 169 -1\nPipe not connected :unsupported-host-call 0\n"
    );
}
