//! Generic JVM-bridge lowering (ADR-0024 amendment, spike #437). **Spike tests.**
//!
//! Native verification must not require Java, so the bridged program is
//! `#[ignore]`d and runs only with `cargo test -- --ignored` on a machine with a
//! JDK. Its expected output was produced by Clojure 1.12.5 on the JVM. The
//! default-build test runs everywhere: without `CLJN_JVM_INTEROP`, an
//! unregistered class stays E0140.

use std::path::PathBuf;
use std::process::Command;

/// The spike program: `SimpleDateFormat`, `Date`, `TimeZone` and `Locale/US`
/// through the five generic operations, an overload (`format`), a caught
/// `ParseException`, a guarded registered member (`getMessage`) and 2000
/// short-lived handles for the collector to release.
const PROGRAM: &str = r#"(ns app.dates
  (:import (java.text SimpleDateFormat ParseException)
           (java.util Date TimeZone Locale)))

(defn formatter []
  (let [f (SimpleDateFormat. "EEE, dd MMM yyyy HH:mm:ss zzz" Locale/US)]
    (.setTimeZone f (TimeZone/getTimeZone "GMT"))
    f))

(let [f (formatter)
      d (Date. 0)]
  (println (.format f d))
  (println (.getTime (.parse f "Sun, 06 Nov 1994 08:49:37 GMT")))
  (println (instance? Date d) (instance? Date "x") (instance? java.lang.CharSequence "x"))
  (println (try (.parse f "not a date")
                (catch ParseException e (str "ParseException: " (.getMessage e)))))
  (println (try (Integer/parseInt "x")
                (catch NumberFormatException e (.getMessage e))))
  (println (count (map (fn [i] (.getTime (Date. (long i)))) (range 2000)))))
"#;

/// The JVM output of [`PROGRAM`] (Clojure 1.12.5, OpenJDK 21).
const EXPECTED: &str = "Thu, 01 Jan 1970 00:00:00 GMT\n784111777000\ntrue false true\n\
ParseException: Unparseable date: \"not a date\"\nFor input string: \"x\"\n2000\n";

/// A fresh scratch directory holding [`PROGRAM`].
fn program_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cljn-jvm-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("dates.clj"), PROGRAM).unwrap();
    dir
}

/// Builds [`PROGRAM`] with `interop` as `CLJN_JVM_INTEROP` (or unset).
fn build(dir: &std::path::Path, interop: Option<&str>) -> std::process::Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_clojure-native"));
    command
        .arg("build")
        .arg(dir.join("dates.clj"))
        .arg("-o")
        .arg(dir.join("app"));
    match interop {
        Some(value) => command.env("CLJN_JVM_INTEROP", value),
        None => command.env_remove("CLJN_JVM_INTEROP"),
    };
    command.output().unwrap()
}

#[test]
fn default_build_keeps_unregistered_classes_as_e0140() {
    let dir = program_dir("default");
    let output = build(&dir, None);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("E0140"), "{stderr}");
}

#[test]
#[ignore = "needs a JDK (javac and libjvm); run with --ignored (spike #437)"]
fn bridged_program_matches_the_jvm_under_gc_stress() {
    let dir = program_dir("bridge");
    let output = build(&dir, Some("1"));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    for stress in ["0", "1"] {
        let run = Command::new(dir.join("app"))
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(String::from_utf8(run.stdout).unwrap(), EXPECTED);
    }
}
