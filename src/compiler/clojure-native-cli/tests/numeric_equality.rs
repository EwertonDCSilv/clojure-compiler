//! Compiled numeric equality across integer, byte and double representations.

use std::process::Command;

#[test]
fn numeric_equality_matches_jvm_and_preserves_value_equality() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("main.clj");
    let binary = dir.path().join("app");
    std::fs::write(
        &input,
        include_str!("fixtures/numeric_equality/program.clj"),
    )
    .unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .args([
            "build",
            input.to_str().unwrap(),
            "-o",
            binary.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let run = Command::new(binary).output().unwrap();
    assert!(run.status.success(), "{run:?}");
    assert_eq!(
        run.stdout,
        b"true false true false\nfalse true\ntrue false :invalid-number\ntrue [:shadowed true]\n"
    );
}
