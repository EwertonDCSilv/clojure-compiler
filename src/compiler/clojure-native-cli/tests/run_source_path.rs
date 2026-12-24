//! `clojure-native run` loads required namespaces from the source path
//! (#1193).
//!
//! The interpreter reads each file with its `ns` aliases, so `::t/kind`
//! resolves, and loads a required namespace from the entry's directory or a
//! `--source-path` root once. The expected output was generated with
//! Clojure/JVM 1.12.5, with `src` on the classpath.

use std::path::Path;
use std::process::Command;

/// The fixture project, whose namespaces are under `src`.
fn fixture() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/run_source_path"
    ))
}

/// Runs `clojure-native run` with `args` and returns its output.
fn run(args: &[&std::ffi::OsStr]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("run")
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn run_loads_required_namespaces_from_the_source_path() {
    let entry = fixture().join("src/app/main.clj");
    let root = fixture().join("src");
    let output = run(&[
        entry.as_os_str(),
        "--source-path".as_ref(),
        root.as_os_str(),
    ]);
    assert!(output.status.success(), "{output:?}");
    let expected = std::fs::read_to_string(fixture().join("expected.txt")).unwrap();
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
}

#[test]
fn a_required_namespace_without_a_file_is_not_loaded() {
    let project = tempfile::tempdir().unwrap();
    let entry = project.path().join("main.clj");
    std::fs::write(
        &entry,
        "(ns main (:require [clojure.string :as s] [no.such.lib :as x]))\n\
         (println (s/upper-case \"ok\"))\n",
    )
    .unwrap();
    let output = run(&[entry.as_os_str()]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "OK\n");
}
