//! Compares positive fuzz reader reports using the conformance normalizer.
//!
//! JSON Lines are read from stdin and emitted in input order. Every verdict
//! retains the complete replay object. Reader or normalization failures remain
//! distinct from structural mismatches.

use clojure_test_support::structurally_equal;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::io::{self, BufRead, Write};
use std::process::ExitCode;

#[derive(Deserialize, Serialize)]
struct ReplayCase {
    case_id: String,
    source: String,
    #[serde(flatten)]
    parameters: Map<String, Value>,
}

#[derive(Deserialize)]
struct ReaderOutput {
    stdout: String,
}

#[derive(Deserialize)]
struct ReaderReport {
    case: ReplayCase,
    result: String,
    native: ReaderOutput,
    jvm: ReaderOutput,
}

#[derive(Serialize)]
#[serde(rename_all = "kebab-case")]
enum Verdict {
    Equivalent,
    StructuralMismatch,
    NormalizationError,
    ReaderFailure,
}

#[derive(Serialize)]
struct Comparison {
    case: ReplayCase,
    result: Verdict,
    reader_result: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
}

/// Compares successful outputs without converting reader errors to mismatches.
fn compare(report: ReaderReport) -> Comparison {
    let (result, detail) = if report.result != "accepted-by-both" {
        (Verdict::ReaderFailure, None)
    } else if report.native.stdout.trim().is_empty() || report.jvm.stdout.trim().is_empty() {
        (
            Verdict::NormalizationError,
            Some("o reader não produziu uma forma".to_owned()),
        )
    } else {
        match structurally_equal(&report.jvm.stdout, &report.native.stdout) {
            Ok(true) => (Verdict::Equivalent, None),
            Ok(false) => (Verdict::StructuralMismatch, None),
            Err(error) => (Verdict::NormalizationError, Some(error)),
        }
    };
    Comparison {
        case: report.case,
        result,
        reader_result: report.result,
        detail,
    }
}

/// Streams verdicts and reports whether every comparison was equivalent.
fn run(input: impl BufRead, mut output: impl Write) -> io::Result<bool> {
    let mut saw_case = false;
    let mut equivalent = true;
    for (index, line) in input.lines().enumerate() {
        let report = serde_json::from_str(&line?).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("relatório inválido na linha {}: {error}", index + 1),
            )
        })?;
        let comparison = compare(report);
        saw_case = true;
        equivalent &= matches!(comparison.result, Verdict::Equivalent);
        serde_json::to_writer(&mut output, &comparison)?;
        writeln!(output)?;
    }
    if !saw_case {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "relatório sem casos",
        ));
    }
    output.flush()?;
    Ok(equivalent)
}

fn main() -> ExitCode {
    if std::env::args_os().len() != 1 {
        eprintln!("uso: clojure-fuzz-reader-report < relatório.jsonl");
        return ExitCode::from(2);
    }
    match run(io::stdin().lock(), io::stdout().lock()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}
