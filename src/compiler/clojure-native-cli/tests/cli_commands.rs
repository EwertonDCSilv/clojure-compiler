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

/// `depth` copies of `open`, then `inner`, then `depth` copies of `close`.
fn nested(open: &str, inner: &str, close: &str, depth: usize) -> String {
    format!("{}{inner}{}", open.repeat(depth), close.repeat(depth))
}

/// #93: adversarial depth is reader error E0046 with exit status 1, not a stack
/// overflow, in every command; `run` reports reader errors without the code.
#[test]
fn adversarial_nesting_is_a_diagnostic_not_a_crash() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("deep.clj"), nested("[", "", "]", 100_000)).unwrap();
    for args in [
        ["read", "deep.clj"],
        ["run", "deep.clj"],
        ["build", "deep.clj"],
    ] {
        let output = run(&args, root.path());
        assert_eq!(output.status.code(), Some(1), "{args:?}: {output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("aninhamento acima do limite de 2048 níveis"),
            "{args:?}"
        );
        assert_eq!(
            args[0] != "run",
            stderr.contains("error[E0046]"),
            "{args:?}"
        );
    }
}

/// #93: every form within the reader's nesting limit compiles, including a
/// syntax quote, whose expansion is several times deeper than its source.
#[test]
fn forms_within_the_nesting_limit_build_and_run() {
    let root = tempfile::tempdir().unwrap();
    let quoted = nested("[:a ", "", "]", 1500);
    let code = nested("(inc ", "0", ")", 1500);
    let source = format!("(println (count (str `{quoted})) {code})\n");
    std::fs::write(root.path().join("within.clj"), source).unwrap();
    let output = run(&["build", "within.clj", "-o", "within"], root.path());
    assert!(output.status.success(), "{output:?}");
    let program = Command::new(root.path().join("within"))
        .output()
        .expect("run program");
    assert_eq!(String::from_utf8_lossy(&program.stdout), "7499 1500\n");
    let output = run(&["run", "within.clj"], root.path());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "7499 1500\n",
        "{output:?}"
    );
}
