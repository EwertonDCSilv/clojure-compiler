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

/// The bootstrap loads reducers from the embedded source without project roots.
#[test]
fn run_loads_embedded_reducers_namespace() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(
        root.path().join("script.clj"),
        "(ns script (:require [clojure.core.reducers :as r]))\n\
         (prn (r/reduce + (r/map inc [1 2 3])))",
    )
    .unwrap();
    let output = run(&["run", "script.clj"], root.path());
    assert!(output.status.success(), "{output:?}");
    assert_eq!(output.stdout, b"9\n");
}

/// An alias collision must report the two targets in both frontends.
#[test]
fn namespace_alias_collision_is_a_diagnostic() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(
        root.path().join("script.clj"),
        "(ns script (:require [clojure.set :as x] [clojure.string :as x]))",
    )
    .unwrap();
    for command in ["run", "build"] {
        let output = run(&[command, "script.clj"], root.path());
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("alias x já vinculado a clojure.set; recebido clojure.string"),
            "{command}: {stderr}"
        );
    }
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

#[test]
fn build_links_to_nested_and_parent_relative_outputs() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join("output")).unwrap();
    std::fs::write(root.path().join("input.clj"), "(println 42)").unwrap();

    for path in ["output/app", "output/../app"] {
        let result = run(&["build", "input.clj", "-o", path], root.path());
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let output = Command::new(root.path().join(path)).output().unwrap();
        assert!(output.status.success());
        assert_eq!(output.stdout, b"42\n");
    }
}

#[test]
fn simultaneous_builds_with_the_same_relative_name_are_isolated() {
    let root = tempfile::tempdir().unwrap();
    let children: Vec<_> = ["first", "second"]
        .iter()
        .map(|name| {
            let project = root.path().join(name);
            std::fs::create_dir(&project).unwrap();
            std::fs::write(project.join("input.clj"), format!("(println \"{name}\")")).unwrap();
            Command::new(env!("CARGO_BIN_EXE_clojure-native"))
                .args(["build", "input.clj", "-o", "app"])
                .env("TMPDIR", root.path())
                .current_dir(project)
                .spawn()
                .unwrap()
        })
        .collect();

    for (mut child, name) in children.into_iter().zip(["first", "second"]) {
        assert!(child.wait().unwrap().success());
        let output = Command::new(root.path().join(name).join("app"))
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(output.stdout, format!("{name}\n").as_bytes());
    }
    assert_eq!(root.path().read_dir().unwrap().count(), 2);
}
