//! Native mutable fields on deftype and deftype* instances through protocol calls.

use std::{
    path::Path,
    process::{Command, Output},
};

/// Builds a program through the compiler CLI in an isolated directory.
fn build(dir: &Path, source: &str) -> Output {
    let input = dir.join("main.clj");
    std::fs::write(&input, source).unwrap();
    Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(input)
        .arg("-o")
        .arg(dir.join("app"))
        .output()
        .unwrap()
}

#[test]
fn mutable_fields_keep_identity_and_observe_successive_writes() {
    let dir = tempfile::tempdir().unwrap();
    let built = build(
        dir.path(),
        include_str!("fixtures/mutable_deftype/program.clj"),
    );
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    for stress in ["0", "1"] {
        let run = Command::new(dir.path().join("app"))
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert!(run.status.success(), "{run:?}");
        assert_eq!(
            run.stdout,
            include_bytes!("fixtures/mutable_deftype/program.expected.txt")
        );
    }
}

#[test]
fn set_rejects_immutable_fields_and_locals_shadowing_mutable_fields() {
    let cases = [
        "(deftype Box [field] P (put! [_] (set! field 1)))",
        "(deftype Box [^:unsynchronized-mutable field] P (put! [_] (let [field 0] (set! field 1))))",
        "(deftype Box [^:unsynchronized-mutable field] P (put! [_] (fn [] (set! field 1))))",
        "(deftype Box [^:unsynchronized-mutable field] P (put! [_] (loop [field 0] (set! field 1))))",
    ];
    for source in cases {
        let dir = tempfile::tempdir().unwrap();
        let built = build(dir.path(), &format!("(defprotocol P (put! [x]))\n{source}"));
        assert_eq!(built.status.code(), Some(1));
        let stderr = String::from_utf8_lossy(&built.stderr);
        assert!(
            stderr.contains("E0100") && stderr.contains("set! requer campo mutável"),
            "{stderr}"
        );
        assert!(stderr.contains("main.clj:2:"), "{stderr}");
    }
}
