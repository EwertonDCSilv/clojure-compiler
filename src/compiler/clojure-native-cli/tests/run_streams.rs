//! `clojure-native run` writes `*out*` and `*err*` to the process streams
//! (#1195).
//!
//! A `binding` of `*out*` to `*err*` sends the body's output to standard
//! error, and a dynamic Var's binding ends with its form. The expected
//! streams were generated with Clojure/JVM 1.12.5.

use std::path::Path;
use std::process::Command;

/// The fixture directory.
fn fixture() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/run_streams"
    ))
}

#[test]
fn run_writes_out_and_err_to_their_streams() {
    let output = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("run")
        .arg(fixture().join("main.clj"))
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let expected = |name: &str| std::fs::read_to_string(fixture().join(name)).unwrap();
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        expected("expected.stdout")
    );
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        expected("expected.stderr")
    );
}
