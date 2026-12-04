//! `*ns*`, `ns-name` and `dissoc` in build-time macros (#256).
//!
//! As on the JVM, `*ns*` names the namespace being compiled while a macro expands,
//! not the namespace that defines the macro. The expected output was produced by
//! Clojure/JVM 1.12.5 with the fixture directory on the classpath.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const LIB_TAGGER: &str = include_str!("fixtures/ns_macros/lib/tagger.clj");
const MAIN: &str = include_str!("fixtures/ns_macros/main.clj");
const EXPECTED: &str = include_str!("fixtures/ns_macros/main.expected.txt");

/// Writes the library tree and `main` into an isolated project directory.
fn project() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cljn-ns-macros-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("lib")).unwrap();
    std::fs::write(dir.join("lib/tagger.clj"), LIB_TAGGER).unwrap();
    std::fs::write(dir.join("main.clj"), MAIN).unwrap();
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
fn star_ns_is_the_namespace_being_compiled() {
    let dir = project();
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
