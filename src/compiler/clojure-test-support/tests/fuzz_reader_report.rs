//! CLI contracts for structural comparison of fuzz reader reports.

use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Output, Stdio};

/// Runs the comparator on an in-memory JSON Lines report.
fn compare(input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_clojure-fuzz-reader-report"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

/// Makes one P2 result record with the supplied outputs.
fn record(index: u64, status: &str, native: &str, jvm: &str) -> Value {
    json!({
        "case": { "case_id": format!("case-{index}"), "source": "nil", "seed": 42, "index": index },
        "result": status,
        "native": { "stdout": native },
        "jvm": { "stdout": jvm }
    })
}

#[test]
fn structural_results_preserve_replay_and_distinguish_failures() {
    let cases = [
        record(
            0,
            "accepted-by-both",
            "{:a #{1 2} :b 3}",
            "{:b 3, :a #{2 1}}",
        ),
        record(1, "accepted-by-both", "[1 2]", "[2 1]"),
        record(2, "accepted-by-both", "^:marked [1]", "[1]"),
        record(3, "accepted-by-both", "[", "[1]"),
        record(4, "timeout", "", ""),
        record(5, "accepted-by-both", "", ""),
        record(6, "accepted-by-both", "(1)", "[1]"),
    ];
    let input = cases
        .iter()
        .map(|row| format!("{row}\n"))
        .collect::<String>();
    let output = compare(&input);
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let rows: Vec<Value> = stdout
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(rows.len(), cases.len());
    for (row, expected) in rows.iter().zip(&cases) {
        assert_eq!(row["case"], expected["case"]);
    }
    assert_eq!(
        rows.iter()
            .map(|row| row["result"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "equivalent",
            "structural-mismatch",
            "structural-mismatch",
            "normalization-error",
            "reader-failure",
            "normalization-error",
            "structural-mismatch"
        ]
    );
    assert_eq!(rows[4]["reader_result"], "timeout");
}

#[test]
fn success_and_invalid_input_have_different_exit_codes() {
    let row = record(0, "accepted-by-both", "#{1 2}", "#{2 1}");
    assert!(compare(&format!("{row}\n")).status.success());

    let invalid = compare(&format!("{row}\n{{}}\n"));
    assert_eq!(invalid.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("linha 2"));
    assert_eq!(compare("").status.code(), Some(2));
}

#[test]
fn symbol_text_cannot_imitate_a_sequence_boundary() {
    let row = record(0, "accepted-by-both", "[a|symbol:b]", "[a b]");
    let output = compare(&format!("{row}\n"));
    assert_eq!(output.status.code(), Some(1));
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["result"], "structural-mismatch");
}
