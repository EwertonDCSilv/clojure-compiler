//! `:refer`, `:refer :all` and `:use ... :only` of functions and vars (#244).
//!
//! Referred names resolve after the namespace's own definitions and before
//! `clojure.core`, as on the JVM. The expected output was produced by
//! Clojure/JVM 1.12.5 with the fixture directory on the classpath.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const LIB_UTIL: &str = include_str!("fixtures/refer_functions/lib/util.clj");
const LIB_MORE: &str = include_str!("fixtures/refer_functions/lib/more.clj");
const LIB_EXTRA: &str = include_str!("fixtures/refer_functions/lib/extra.clj");
const MAIN: &str = include_str!("fixtures/refer_functions/main.clj");
const EXPECTED: &str = include_str!("fixtures/refer_functions/main.expected.txt");

/// Writes the library tree and `main` into an isolated project directory.
fn project(name: &str, main: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cljn-refer-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("lib")).unwrap();
    std::fs::write(dir.join("lib/util.clj"), LIB_UTIL).unwrap();
    std::fs::write(dir.join("lib/more.clj"), LIB_MORE).unwrap();
    std::fs::write(dir.join("lib/extra.clj"), LIB_EXTRA).unwrap();
    std::fs::write(dir.join("main.clj"), main).unwrap();
    dir
}

/// Builds `main.clj` of `dir` into `dir/app`.
fn build(dir: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(dir.join("main.clj"))
        .arg("-o")
        .arg(dir.join("app"))
        .output()
        .unwrap()
}

#[test]
fn referred_functions_and_vars_resolve_like_the_jvm() {
    let dir = project("program", MAIN);
    let built = build(&dir);
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    for stress in ["0", "1"] {
        let run = Command::new(dir.join("app"))
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "stress={stress}: {}",
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(
            String::from_utf8(run.stdout).unwrap(),
            EXPECTED,
            "stress={stress}"
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_referred_name_the_target_does_not_define_is_diagnosed() {
    let main = "(ns app.missing (:require [lib.util :refer [missing]]))\n(println (missing 1))\n";
    let dir = project("missing", main);
    let built = build(&dir);
    assert!(!built.status.success());
    let stderr = String::from_utf8_lossy(&built.stderr);
    assert!(stderr.contains("E0101"), "{stderr}");
    assert!(stderr.contains("referido de lib.util"), "{stderr}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn referred_calls_take_precedence_over_core_primitives() {
    let main = r#"(ns app.reader (:require [lib.util :refer [read-char read-line ->FixedReader]]))
(println (read-char (->FixedReader \a)) (read-line "line"))
(println (clojure.core/read-char))
"#;
    let dir = project("reader", main);
    let built = build(&dir);
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let run = Command::new(dir.join("app"))
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, b"a line\nnil\n");
    std::fs::remove_dir_all(dir).unwrap();
}
