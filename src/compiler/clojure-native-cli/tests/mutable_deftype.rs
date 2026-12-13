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

#[test]
fn hinted_reader_fields_compile_and_advance_independently() {
    let dir = tempfile::tempdir().unwrap();
    let built = build(
        dir.path(),
        include_str!("fixtures/mutable_deftype/hinted.clj"),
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
        assert_eq!(run.stdout, b"\\a \\a \\b nil\n1 \\b\n\\z \\z nil\n");
    }
}

#[test]
fn hinted_internal_type_coerces_writes_and_preserves_field_on_error() {
    let dir = tempfile::tempdir().unwrap();
    let built = build(
        dir.path(),
        r#"(ns hinted-box)
(defprotocol BoxOps (read-position [b]) (write-position [b v]))
(deftype* hinted-box/Box hinted_box.Box [^:unsynchronized-mutable ^long position] :implements []
  (read-position [_] position)
  (write-position [_ value] (set! position value)))
(let [box (Box. 4.9)]
  (prn (read-position box))
  (prn (write-position box -2.9))
  (prn (try (write-position box 4611686018427387904.0)
         (catch Exception e (:kind (ex-data e)))) (read-position box))
  (prn (try (write-position box \a)
         (catch Exception e (:kind (ex-data e)))) (read-position box)))"#,
    );
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let run = Command::new(dir.path().join("app"))
        .env("CLJN_GC_STRESS", "1")
        .output()
        .unwrap();
    assert!(run.status.success(), "{run:?}");
    assert_eq!(
        run.stdout,
        b"4\n-2\n:invalid-field-value -2\n:invalid-field-value -2\n"
    );
}

#[test]
fn inline_closeable_uses_the_method_for_direct_close_and_with_open() {
    let dir = tempfile::tempdir().unwrap();
    let built = build(
        dir.path(),
        include_str!("fixtures/mutable_deftype/closeable.clj"),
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
            b"true true false false\nnil 1\n1 2\n\"body\" 3\n"
        );
    }
}
