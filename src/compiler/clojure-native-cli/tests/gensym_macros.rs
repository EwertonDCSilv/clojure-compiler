//! `gensym` in build-time macros of several namespaces (#247).
//!
//! Each namespace expands macros in its own interpreter. `lib.outer/bind-scaled`
//! passes its generated local to `lib.scale/scale`, which generates another local:
//! names drawn from per-interpreter counters would collide and make the inner
//! binding capture the outer one. The expected output was produced by
//! Clojure/JVM 1.12.5 with the fixture directory on the classpath.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const LIB_SCALE: &str = include_str!("fixtures/gensym_macros/lib/scale.clj");
const LIB_OUTER: &str = include_str!("fixtures/gensym_macros/lib/outer.clj");
const MAIN: &str = include_str!("fixtures/gensym_macros/main.clj");
const EXPECTED: &str = include_str!("fixtures/gensym_macros/main.expected.txt");

/// Writes the library tree and `main` into an isolated project directory.
fn project() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cljn-gensym-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("lib")).unwrap();
    std::fs::write(dir.join("lib/scale.clj"), LIB_SCALE).unwrap();
    std::fs::write(dir.join("lib/outer.clj"), LIB_OUTER).unwrap();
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
fn generated_names_stay_distinct_across_namespace_interpreters() {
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
