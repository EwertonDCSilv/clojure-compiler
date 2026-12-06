//! The native slf4j provider (#367).
//!
//! The behavior shared with slf4j-simple 2.0.17 under the default level is
//! covered by the conformance case `e.java_interop.slf4j_logger_mdc`; these tests
//! cover the native-only contracts: the `CLJN_LOG_LEVEL` threshold, a Throwable
//! printed without frames, the unsupported slf4j format arguments, and the
//! reflection and array stubs that `maybe-init-java-util-log` compiles against.

use std::path::PathBuf;
use std::process::Command;

/// Builds `source` in an isolated directory and returns the executable path.
fn build(name: &str, source: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cljn-slf4j-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.clj"), source).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(dir.join("main.clj"))
        .arg("-o")
        .arg(dir.join("app"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    dir.join("app")
}

/// Runs `app` with `CLJN_LOG_LEVEL` set to `level` (unset for `None`) and
/// returns its success, stdout and stderr.
fn run(app: &PathBuf, level: Option<&str>) -> (bool, String, String) {
    let mut command = Command::new(app);
    command.env_remove("CLJN_LOG_LEVEL");
    if let Some(level) = level {
        command.env("CLJN_LOG_LEVEL", level);
    }
    let output = command.output().unwrap();
    (
        output.status.success(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

const LEVELS: &str = "(ns app (:import (org.slf4j LoggerFactory)))\n\
                      (def l (LoggerFactory/getLogger \"app\"))\n\
                      (println (.isTraceEnabled l) (.isDebugEnabled l) (.isInfoEnabled l)\n\
                      \x20        (.isWarnEnabled l) (.isErrorEnabled l))\n\
                      (.trace l \"t\") (.debug l \"d\") (.info l \"i\") (.warn l \"w\") (.error l nil)\n";

#[test]
fn the_threshold_comes_from_cljn_log_level() {
    let app = build("levels", LEVELS);
    let (ok, stdout, stderr) = run(&app, Some("DEBUG"));
    assert!(ok, "{stderr}");
    assert_eq!(stdout, "false true true true true\n");
    assert_eq!(
        stderr,
        "[main] DEBUG app - d\n[main] INFO app - i\n[main] WARN app - w\n[main] ERROR app - null\n"
    );
    let (_, stdout, stderr) = run(&app, Some("off"));
    assert_eq!(
        (stdout.as_str(), stderr.as_str()),
        ("false false false false false\n", "")
    );
    let (_, stdout, _) = run(&app, Some("trace"));
    assert_eq!(stdout, "true true true true true\n");
    for unknown in [None, Some("verbose")] {
        let (_, stdout, stderr) = run(&app, unknown);
        assert_eq!(stdout, "false false true true true\n", "{unknown:?}");
        assert_eq!(
            stderr,
            "[main] INFO app - i\n[main] WARN app - w\n[main] ERROR app - null\n"
        );
    }
}

#[test]
fn a_throwable_prints_its_text_without_frames() {
    let source = "(ns app (:import (org.slf4j LoggerFactory)))\n\
                  (def l (LoggerFactory/getLogger String))\n\
                  (println (.getName l) (.warn l \"boom\" (IllegalStateException. \"bad\")))\n\
                  (.debug l \"quiet\" (Exception.))\n";
    let (ok, stdout, stderr) = run(&build("throwable", source), None);
    assert!(ok, "{stderr}");
    assert_eq!(stdout, "java.lang.String nil\n");
    assert_eq!(
        stderr,
        "[main] WARN java.lang.String - boom\njava.lang.IllegalStateException: bad\n"
    );
}

#[test]
fn format_arguments_and_foreign_receivers_are_unsupported() {
    let source = "(ns app (:import (org.slf4j LoggerFactory MDC)))\n\
                  (def l (LoggerFactory/getLogger \"app\"))\n\
                  (println (try (.info l \"n={}\" 1) (catch Exception e (:kind (ex-data e)))))\n\
                  (println (try (.get (MDC/getMDCAdapter) 1) (catch Exception e :x))\n\
                  \x20        (try (.put \"s\" 1 2) (catch Exception e (:member (ex-data e))))\n\
                  \x20        (try (LoggerFactory/getLogger 7) (catch Exception e (:member (ex-data e)))))\n";
    let (ok, stdout, stderr) = run(&build("unsupported", source), None);
    assert!(ok, "{stderr}");
    assert_eq!(stdout, ":unsupported-host-call\nnil put getLogger\n");
    assert_eq!(stderr, "");
}

#[test]
fn reflection_and_arrays_throw_catchable_unsupported_errors() {
    let source = "(defn kind [f] (try (f) (catch Exception e [(:kind (ex-data e)) (:member (ex-data e))])))\n\
                  (println (kind #(make-array Class 0))\n\
                  \x20        (kind #(.getMethod String \"length\" nil))\n\
                  \x20        (kind #(.invoke :m nil nil))\n\
                  \x20        (kind #(.loadClass \"s\" \"a.B\"))\n\
                  \x20        (try (.loadClass (.getContextClassLoader (Thread/currentThread)) \"a.B\")\n\
                  \x20             (catch ReflectiveOperationException e (str e))))\n";
    let (ok, stdout, stderr) = run(&build("reflection", source), None);
    assert!(ok, "{stderr}");
    assert_eq!(
        stdout,
        "[:unsupported nil] [:unsupported-host-call getMethod] \
         [:unsupported-host-call invoke] [:unsupported-host-call loadClass] \
         java.lang.ClassNotFoundException: a.B\n"
    );
}
