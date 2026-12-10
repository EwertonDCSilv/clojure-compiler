//! Process contracts for reader and interpreter commands shipped in the image.

use std::path::Path;
use std::process::{Command, Output};

/// Invoke the installed command contract from a temporary project directory.
fn run(args: &[&str], root: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .args(args)
        .current_dir(root)
        .output()
        .expect("run native CLI")
}

#[test]
fn reader_emits_forms_and_reports_missing_files() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("input.clj"), "[:a 1]\n").unwrap();
    let output = run(&["read", "input.clj"], root.path());
    assert!(output.status.success());
    assert_eq!(output.stdout, b"[:a 1]\n");
    let output = run(&["read", "missing.clj"], root.path());
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("erro ao ler missing.clj"));
}

#[test]
fn eval_preserves_printed_output_and_reports_unbound_symbols() {
    let root = tempfile::tempdir().unwrap();
    let output = run(&["eval", "(do (println \"side\") (+ 1 2))"], root.path());
    assert!(output.status.success(), "{:?}", output);
    assert_eq!(output.stdout, b"side\n3\n");
    let output = run(&["eval", "missing-cli-symbol"], root.path());
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("missing-cli-symbol"));
}

/// Script loading and explicit -main dispatch have distinct observable output.
#[test]
fn run_calls_main_only_when_requested_and_preserves_output_on_error() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(
        root.path().join("script.clj"),
        "(defn -main [] (println \"main\")) (println \"load\")",
    )
    .unwrap();
    let output = run(&["run", "script.clj"], root.path());
    assert!(output.status.success());
    assert_eq!(output.stdout, b"load\n");
    let output = run(&["run", "script.clj", "--main"], root.path());
    assert!(output.status.success());
    assert_eq!(output.stdout, b"load\nmain\n");
    std::fs::write(
        root.path().join("bad.clj"),
        "(println \"before\") missing-cli-symbol",
    )
    .unwrap();
    let output = run(&["run", "bad.clj"], root.path());
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"before\n");
    assert!(String::from_utf8_lossy(&output.stderr).contains("missing-cli-symbol"));
}

#[test]
fn invalid_dispatch_and_missing_arguments_fail_with_usage() {
    let root = tempfile::tempdir().unwrap();
    for command in ["read", "eval", "run", "unknown-cli-command"] {
        let output = run(&[command], root.path());
        assert_eq!(output.status.code(), Some(1), "{command}");
        assert!(String::from_utf8_lossy(&output.stderr).contains(command));
    }
    assert!(run(&["--help"], root.path()).status.success());
}
