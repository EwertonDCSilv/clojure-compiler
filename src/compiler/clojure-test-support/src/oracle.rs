//! Optional Clojure/JVM oracle: checking or refreshing eligible expectations.

use crate::checksum::*;
use crate::comparison::*;
use crate::execution::*;
use crate::manifest::*;
use crate::normalize::normalized;
use crate::report::*;
use crate::runs::sort_reports;
use crate::workspace::*;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};
use tempfile::TempDir;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
/// Operation performed by the optional Clojure/JVM oracle.
pub enum OracleMode {
    /// Compare JVM results with committed expectations without modifying them.
    Check,
    /// Replace eligible committed expectations with JVM results.
    Bless,
}

/// Paths, JVM configuration, and selectors for [`run_oracle`].
#[derive(Clone, Debug)]
pub struct OracleOptions {
    /// Whether expectations are checked or rewritten.
    pub mode: OracleMode,
    /// Conformance suite root.
    pub root: PathBuf,
    /// Directory that receives oracle JSON and text reports.
    pub report_directory: PathBuf,
    /// Classpath containing the pinned Clojure/JVM distribution.
    pub classpath: String,
    /// Java launcher executable.
    pub java: PathBuf,
    /// Clojure helper script invoked in the JVM process.
    pub helper: PathBuf,
    /// Case selectors applied before oracle eligibility rules.
    pub filters: Filters,
}

/// Runs the explicit Clojure/JVM comparison or blessing workflow.
///
/// Pending cases, cases with [`Oracle::NotApplicable`], and project cases are
/// skipped. A build-error case passes when the JVM rejects its input in the
/// phase its native diagnostic names: a read failure for a reader diagnostic,
/// a compile failure otherwise; nothing is blessed for it. The function
/// verifies the oracle's Clojure version before processing fixtures.
///
/// # Errors
///
/// Returns an error for missing JVM configuration, a version mismatch, fixture
/// validation failures, process failures, unsafe blessing targets, or report
/// I/O errors. Per-case semantic differences are represented in the report.
pub fn run_oracle(options: &OracleOptions) -> Result<VerifyReport, String> {
    if options.classpath.trim().is_empty() {
        return Err(
            "Clojure/JVM classpath is required; set CLOJURE_CLASSPATH or pass --classpath"
                .to_string(),
        );
    }
    if !options.helper.is_file() {
        return Err(format!(
            "oracle helper does not exist: {}",
            options.helper.display()
        ));
    }
    verify_oracle_version(options)?;
    let cases = discover_cases(&options.root)?;
    let started = Instant::now();
    let mut reports = Vec::new();
    for case in cases.into_iter().filter(|case| {
        options.filters.matches(case)
            && case.manifest.status != CaseStatus::Pending
            && case.manifest.oracle != Oracle::NotApplicable
            && oracle_mode_of(case.manifest.target).is_some()
    }) {
        let case_started = Instant::now();
        if !platform_matches(&case.manifest.run.platforms) {
            let mut report = CaseReport::new(&case.manifest, JVM_ENGINE, Context::Direct.name());
            report.result = ResultKind::Skipped;
            report.message = "case does not target this platform".to_string();
            reports.push(report);
            continue;
        }
        // INVARIANT: the filter above keeps only targets with an oracle mode.
        let oracle_mode = oracle_mode_of(case.manifest.target).unwrap_or_default();
        let input = case
            .directory
            .join("input.clj")
            .canonicalize()
            .map_err(|error| {
                format!(
                    "cannot resolve oracle input for {}: {error}",
                    case.manifest.id
                )
            })?;
        let temporary = TempDir::new().map_err(|error| error.to_string())?;
        let work_directory = temporary.path().join("work");
        prepare_work_directory(&case, &work_directory)?;
        // The case directory is a source root, as for the native build, so
        // multi-file cases can require namespaces stored beside `input.clj`;
        // `run.source_roots` follow it, as `--source-path` does natively.
        let classpath = std::env::join_paths(
            std::env::split_paths(&options.classpath)
                .chain([case.directory.clone()])
                .chain(case.source_roots.iter().cloned()),
        )
        .map_err(|error| error.to_string())?;
        let mut command = oracle_java(options);
        command
            .arg("-cp")
            .arg(&classpath)
            .arg("clojure.main")
            .arg(&options.helper)
            .arg(oracle_mode)
            .arg(input)
            .args(&case.manifest.run.args)
            .envs(&case.manifest.run.env)
            .current_dir(&work_directory);
        let stdin = match case.manifest.run.stdin.as_deref() {
            Some(relative) => Some(fs::read(safe_join(&case.directory, relative)?).map_err(
                |error| format!("cannot read oracle stdin for {}: {error}", case.manifest.id),
            )?),
            None => None,
        };
        let output = run_process_with_stdin(
            &mut command,
            Duration::from_millis(case.manifest.timeout_ms),
            stdin.as_deref(),
        )?;
        let (result, message, category) = if output.timed_out {
            (
                ResultKind::Fail,
                "JVM oracle timed out".to_string(),
                Some("timeout".to_string()),
            )
        } else if case.manifest.target == Target::BuildError {
            rejection_result(&case, &output.stdout)?
        } else if output.status.code() != Some(case.manifest.run.expected_exit) {
            let stderr = output_text(&output.stderr);
            (
                ResultKind::Fail,
                format!("JVM oracle failed: {}", normalize_text(&stderr, &case)),
                error_category(&stderr),
            )
        } else if let Err(error) = compare_stream(
            &case,
            "stderr",
            "expected.stderr",
            "expected.stderr.bin",
            &output.stderr,
            false,
        ) {
            let stderr = output_text(&output.stderr);
            (
                ResultKind::Fail,
                format!("JVM oracle stderr mismatch: {error}"),
                error_category(&stderr),
            )
        } else if let Err(error) = compare_work_directory(&case, &work_directory) {
            (
                ResultKind::Fail,
                format!("JVM oracle filesystem mismatch: {error}"),
                Some("filesystem-mismatch".to_string()),
            )
        } else {
            oracle_result(options.mode, &case, &output.stdout)?
        };
        let mut report = CaseReport::new(&case.manifest, JVM_ENGINE, Context::Direct.name());
        report.result = result;
        report.duration_ms = case_started.elapsed().as_millis();
        report.message = message;
        report.error_category = category;
        reports.push(report);
    }
    if options.mode == OracleMode::Bless {
        update_checksums(&options.root)?;
    }
    sort_reports(&mut reports);
    let mut summary = summarize(&reports);
    summary.duration_ms = started.elapsed().as_millis();
    let success = summary.failed == 0 && summary.unexpected_passes == 0;
    let report = VerifyReport {
        schema_version: REPORT_SCHEMA_VERSION,
        checksum: verify_checksums(&options.root)?,
        success,
        summary,
        cases: reports,
    };
    write_report(&options.report_directory, "oracle-report", &report)?;
    Ok(report)
}

/// Starts an oracle JVM with a fixed locale for locale-sensitive fixtures.
fn oracle_java(options: &OracleOptions) -> Command {
    let mut command = Command::new(&options.java);
    command.args(["-Duser.language=en", "-Duser.country=US"]);
    command
}

/// Checks that the oracle classpath runs Clojure/JVM 1.12.5.
///
/// # Errors
///
/// Returns a message when Java cannot run within ten seconds or reports
/// another version.
pub(crate) fn verify_oracle_version(options: &OracleOptions) -> Result<(), String> {
    let mut command = oracle_java(options);
    command
        .arg("-cp")
        .arg(&options.classpath)
        .arg("clojure.main")
        .arg("-e")
        .arg("(print (clojure-version))");
    let output = run_process(&mut command, Duration::from_secs(10))?;
    if output.timed_out {
        return Err("timed out while checking the Clojure/JVM oracle version".to_string());
    }
    if !output.status.success() {
        let stderr = output_text(&output.stderr);
        return Err(format!(
            "cannot start the Clojure/JVM oracle: {}",
            normalize_newlines(&stderr)
        ));
    }
    let stdout = output_text(&output.stdout);
    if stdout.trim() != "1.12.5" {
        return Err(format!(
            "oracle version must be Clojure/JVM 1.12.5, found `{}`",
            stdout.trim()
        ));
    }
    Ok(())
}

/// Compares the oracle's stdout with the case's expected file, or rewrites that
/// file in bless mode.
///
/// Binary files compare bytes, reader cases compare forms structurally, and
/// other cases compare text after newline normalization.
///
/// # Errors
///
/// Returns a message when the expected file cannot be read or written.
pub(crate) fn oracle_result(
    mode: OracleMode,
    case: &Case,
    stdout: &[u8],
) -> Result<(ResultKind, String, Option<String>), String> {
    let expected_path = match case.manifest.target {
        Target::Reader => case.directory.join("expected.edn"),
        Target::BuildRun if case.directory.join("expected.stdout.bin").is_file() => {
            case.directory.join("expected.stdout.bin")
        }
        Target::BuildRun => case.directory.join("expected.stdout"),
        _ => unreachable!(),
    };
    if mode == OracleMode::Bless {
        if case.manifest.oracle != Oracle::Equal {
            return Ok((
                ResultKind::Pending,
                "expected-diff case is never blessed from the JVM".to_string(),
                None,
            ));
        }
        let output = if expected_path.extension().and_then(|value| value.to_str()) == Some("bin") {
            stdout.to_vec()
        } else {
            normalize_newlines(
                std::str::from_utf8(stdout)
                    .map_err(|error| format!("JVM oracle stdout is not UTF-8: {error}"))?,
            )
            .into_bytes()
        };
        fs::write(&expected_path, output)
            .map_err(|error| format!("cannot bless {}: {error}", expected_path.display()))?;
        return Ok((
            ResultKind::Pass,
            "expectation updated from Clojure/JVM 1.12.5".to_string(),
            None,
        ));
    }

    let expected = fs::read(&expected_path)
        .map_err(|error| format!("cannot read {}: {error}", expected_path.display()))?;
    let equal = if expected_path.extension().and_then(|value| value.to_str()) == Some("bin") {
        expected == stdout
    } else if case.manifest.target == Target::Reader {
        structurally_equal(
            std::str::from_utf8(&expected)
                .map_err(|error| format!("expected reader output is not UTF-8: {error}"))?,
            std::str::from_utf8(stdout)
                .map_err(|error| format!("JVM reader output is not UTF-8: {error}"))?,
        )?
    } else {
        let text = |bytes: &[u8], what: &str| {
            std::str::from_utf8(bytes)
                .map(|text| normalized(&normalize_newlines(text), &case.manifest.normalize))
                .map_err(|error| format!("{what} is not UTF-8: {error}"))
        };
        text(&expected, "expected stdout")? == text(stdout, "JVM stdout")?
    };
    Ok(classify(case.manifest.oracle, equal))
}

/// The case result for a JVM outcome that does (`equal`) or does not match the
/// committed expectation of a case whose oracle relationship is `oracle`.
fn classify(oracle: Oracle, equal: bool) -> (ResultKind, String, Option<String>) {
    match (oracle, equal) {
        (Oracle::Equal, true) => (
            ResultKind::Pass,
            "Clojure/JVM oracle matches".to_string(),
            None,
        ),
        (Oracle::Equal, false) => (
            ResultKind::Fail,
            "Clojure/JVM oracle differs from the committed expectation".to_string(),
            Some("oracle-mismatch".to_string()),
        ),
        (Oracle::ExpectedDiff, false) => (
            ResultKind::ExpectedFailure,
            "declared JVM/native difference observed".to_string(),
            None,
        ),
        (Oracle::ExpectedDiff, true) => (
            ResultKind::UnexpectedPass,
            "declared JVM/native difference disappeared".to_string(),
            None,
        ),
        // INVARIANT: run_oracle never runs a not-applicable case.
        (Oracle::NotApplicable, _) => unreachable!(),
    }
}

/// The helper mode that runs a case of `target` in the JVM: `reader` reads
/// and prints the forms, `run` loads the file, and `reject` loads it and
/// prints where the JVM rejected it (#88). Other targets have no oracle.
fn oracle_mode_of(target: Target) -> Option<&'static str> {
    match target {
        Target::Reader => Some("reader"),
        Target::BuildRun => Some("run"),
        Target::BuildError => Some("reject"),
        Target::Project => None,
    }
}

/// The verdict the `reject` helper must print for a build-error case: a
/// reader diagnostic (`E00xx`) must be a JVM read failure and any other
/// diagnostic a JVM compile failure, never an execution failure.
///
/// # Errors
///
/// Returns an error when `expected.stderr` cannot be read or does not start
/// with a diagnostic code.
fn expected_rejection(case: &Case) -> Result<&'static str, String> {
    let path = case.directory.join("expected.stderr");
    let text = fs::read_to_string(&path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let code = text.lines().next().unwrap_or_default().trim();
    let is_code = code.len() == 5
        && code.starts_with('E')
        && code[1..].bytes().all(|byte| byte.is_ascii_digit());
    if !is_code {
        return Err(format!(
            "{} must start with a diagnostic code",
            path.display()
        ));
    }
    Ok(if code.starts_with("E00") {
        "rejected read-source"
    } else {
        "rejected compile"
    })
}

/// Compares the `reject` helper's verdict line in `stdout` with the phase the
/// native diagnostic of build-error `case` requires.
///
/// # Errors
///
/// Returns an error when the expected verdict cannot be derived.
fn rejection_result(
    case: &Case,
    stdout: &[u8],
) -> Result<(ResultKind, String, Option<String>), String> {
    let expected = expected_rejection(case)?;
    let observed = String::from_utf8_lossy(stdout);
    let observed = observed.trim();
    let (result, message, category) = classify(case.manifest.oracle, observed == expected);
    if result == ResultKind::Pass {
        return Ok((result, message, category));
    }
    Ok((
        result,
        format!("{message}: expected `{expected}`, JVM printed `{observed}`"),
        category,
    ))
}
