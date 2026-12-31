//! Process-level contracts for the offline conformance CLI and its reports.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

/// Invoke the built CLI without inheriting an optional JVM oracle classpath.
fn run(args: &[&str], directory: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_clojure-conformance"))
        .args(args)
        .current_dir(directory)
        .env_remove("CLOJURE_CLASSPATH")
        .output()
        .expect("run conformance CLI")
}

#[test]
fn help_succeeds_but_missing_command_fails_with_usage() {
    let directory = tempfile::tempdir().unwrap();
    for args in [vec!["help"], vec!["-h"], vec!["--help"], vec![]] {
        let output = run(&args, directory.path());
        assert_eq!(output.status.success(), !args.is_empty());
        assert!(String::from_utf8_lossy(&output.stdout).contains("Usage:"));
    }
}

#[test]
/// Invalid invocations must fail with the option or command that needs correction.
fn invalid_commands_and_filters_report_actionable_errors() {
    let directory = tempfile::tempdir().unwrap();
    let cases: &[(&[&str], &str)] = &[
        (&["unknown"], "unknown command `unknown`"),
        (&["list", "--level"], "--level requires a value"),
        (&["list", "--unknown", "x"], "unknown option `--unknown`"),
        (&["list", "--jobs", "x"], "invalid --jobs value `x`"),
        (&["list", "--ir-opt", "x"], "invalid --ir-opt value `x`"),
        (
            &["list", "--ir-experiment", "x"],
            "invalid --ir-experiment value `x`",
        ),
        (
            &["list", "--ir-pipeline", "safe"],
            "invalid --ir-pipeline value `safe`; expected direct or integral",
        ),
        (
            &["list", "--ir-experiment", "adr15"],
            "requires --ir-opt safe",
        ),
        (&["oracle"], "oracle requires --check or --bless"),
        (
            &["oracle", "--unknown"],
            "oracle requires --check or --bless",
        ),
        (&["oracle", "--check"], "set CLOJURE_CLASSPATH"),
        (
            &["parity-baseline"],
            "parity-baseline requires --check or --write",
        ),
        (
            &["parity-report", "--baseline", "missing.tsv"],
            "cannot read missing.tsv",
        ),
        (&["reader-coverage", "--root"], "--root requires a value"),
        (
            &["reader-coverage", "--unknown", "x"],
            "unknown reader-coverage option",
        ),
    ];
    for (args, expected) in cases {
        let output = run(args, directory.path());
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(error.contains(expected), "{args:?}: {error}");
    }
}

#[test]
/// Default fixture paths work outside the checkout and both filters affect output.
fn list_applies_filters_from_outside_the_repository() {
    let directory = tempfile::tempdir().unwrap();
    let output = run(
        &["list", "--level", "A", "--status", "active"],
        directory.path(),
    );
    assert!(output.status.success(), "{:?}", output);
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.starts_with("STATUS   LEVEL AREA"));
    let cases: Vec<_> = text
        .lines()
        .skip(1)
        .filter(|line| !line.contains("case(s)"))
        .collect();
    assert!(!cases.is_empty());
    assert!(cases.iter().all(|line| line.starts_with("active   A")));

    let output = run(
        &["list", "--area", "no-such-conformance-area"],
        directory.path(),
    );
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).ends_with("0 case(s)\n"));
}

/// The command's stdout and files must describe the same validated reader catalog.
#[test]
fn reader_coverage_writes_consistent_json_and_text_reports() {
    for json in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let reports = directory.path().join("reports");
        let mut args = vec![
            "reader-coverage",
            "--report-directory",
            reports.to_str().unwrap(),
        ];
        if json {
            args.push("--json");
        }
        let output = run(&args, directory.path());
        assert!(output.status.success(), "{:?}", output);
        let document = fs::read_to_string(reports.join("reader-syntax-coverage.json")).unwrap();
        let report: serde_json::Value = serde_json::from_str(&document).unwrap();
        assert_eq!(report["clojure_version"], "1.12.5");
        assert!(report["capabilities"]["total"].as_u64().unwrap() > 0);
        let expected = if json {
            document
        } else {
            fs::read_to_string(reports.join("reader-syntax-coverage.txt")).unwrap()
        };
        assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
    }
}

#[test]
/// A report error must preserve an existing file at the requested directory path.
fn report_destination_failure_returns_a_diagnostic() {
    let directory = tempfile::tempdir().unwrap();
    let destination = directory.path().join("file");
    fs::write(&destination, "occupied").unwrap();
    let output = run(
        &[
            "reader-coverage",
            "--report-directory",
            destination.to_str().unwrap(),
        ],
        directory.path(),
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("cannot create"));
    assert_eq!(fs::read_to_string(destination).unwrap(), "occupied");
}

/// An empty filtered selection writes reports without invoking the compiler.
#[test]
fn verify_reports_an_empty_selection_without_compiler_work() {
    let directory = tempfile::tempdir().unwrap();
    let reports = directory.path().join("reports");
    let output = run(
        &[
            "verify",
            "--area",
            "no-such-conformance-area",
            "--jobs",
            "1",
            "--compiler",
            env!("CARGO_BIN_EXE_clojure-conformance"),
            "--report-directory",
            reports.to_str().unwrap(),
        ],
        directory.path(),
    );
    assert!(output.status.success(), "{:?}", output);
    let report: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(reports.join("report.json")).unwrap()).unwrap();
    assert_eq!(report["success"], true);
    assert_eq!(report["summary"]["total"], 0);
    assert!(report["cases"].as_array().unwrap().is_empty());
}

/// The default parity report reads the committed baseline, wherever the CLI
/// runs, and prints the text form it writes.
#[test]
fn parity_report_reads_the_committed_baseline() {
    let directory = tempfile::tempdir().unwrap();
    let reports = directory.path().join("reports");
    let output = run(
        &[
            "parity-report",
            "--report-directory",
            reports.to_str().unwrap(),
        ],
        directory.path(),
    );
    assert!(output.status.success(), "{:?}", output);
    let text = fs::read_to_string(reports.join("parity-report.txt")).unwrap();
    assert_eq!(String::from_utf8(output.stdout).unwrap(), text);
    assert!(text.starts_with("Bootstrap × AOT × JVM parity\ncases: "));
    let report: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(reports.join("parity-report.json")).unwrap())
            .unwrap();
    assert!(report["strict_parity"]["count"].as_u64().unwrap() > 0);
    assert!(reports.join("parity-report.csv").is_file());
}
