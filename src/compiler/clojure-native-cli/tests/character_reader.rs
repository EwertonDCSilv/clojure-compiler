//! Native Character entry points used by the upstream reader.

use std::process::Command;

#[test]
fn character_operations_match_the_jvm_on_reader_inputs() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("main.clj");
    let binary = dir.path().join("app");
    std::fs::write(
        &input,
        include_str!("fixtures/character_reader/program.clj"),
    )
    .unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(input)
        .arg("-o")
        .arg(&binary)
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
        b"true false true false\ntrue true true false\n15 15 2 -1 -1\n955 :bad-character\n"
    );
}
