//! Case execution: process spawning, comparison dispatch, and summarization.

use crate::checksum::*;
use crate::comparison::*;
use crate::engines::*;
use crate::manifest::*;
use crate::normalize::{normalized, Normalization};
use crate::report::*;
use crate::runs::*;
use crate::workspace::*;
use serde::Serialize;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use tempfile::TempDir;
use wait_timeout::ChildExt;

/// Paths, concurrency, and selection settings for [`verify`].
#[derive(Clone, Debug)]
pub struct VerifyOptions {
    /// Root directory containing level directories and [`crate::CHECKSUM_FILE`].
    pub root: PathBuf,
    /// Native compiler executable used for build targets.
    pub compiler: PathBuf,
    /// Directory that receives JSON and text reports.
    pub report_directory: PathBuf,
    /// Worker count in the inclusive range `1..=MAX_JOBS`.
    pub jobs: usize,
    /// Case selectors applied before execution.
    pub filters: Filters,
    /// Optional compiler-owned IR profile passed to build targets.
    ///
    /// Reader targets do not use the code-generation pipeline and therefore
    /// do not receive this option.
    pub ir_optimization: Option<String>,
    /// Optional candidate bundle forwarded only to native build targets.
    pub ir_experiment: Option<String>,
    /// Optional `--ir-pipeline` forwarded only to native build targets: the
    /// integral IR, the diagnostic route of #508 that no public mode selects.
    pub ir_pipeline: Option<String>,
}

/// Interpreted outcome of one conformance case.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ResultKind {
    /// Required behavior matched its expectation.
    Pass,
    /// An `xfail` or declared difference failed as expected.
    ExpectedFailure,
    /// The case is declared but not executable.
    Pending,
    /// The case does not target the current platform.
    Skipped,
    /// Required behavior did not match its expectation.
    Fail,
    /// An expected failure passed and should be reviewed for promotion.
    UnexpectedPass,
}

/// Machine-readable result for one run of a case: one engine in one context.
#[derive(Clone, Debug, Serialize)]
pub struct CaseReport {
    /// Stable case identifier.
    pub id: String,
    /// The engine that ran the case: `aot`, `bootstrap` or, for the oracle, `jvm`.
    pub engine: &'static str,
    /// The evaluation context: `direct`, `macro-body` or `build-time`.
    pub context: &'static str,
    /// Conformance tier copied from the manifest.
    pub level: Level,
    /// Feature area copied from the manifest.
    pub area: String,
    /// Lifecycle status declared for this engine.
    pub status: CaseStatus,
    /// Outcome after applying status semantics.
    pub result: ResultKind,
    /// Wall-clock case duration in milliseconds.
    pub duration_ms: u128,
    /// Concise comparison or execution explanation.
    pub message: String,
    /// Stable diagnostic category when one can be extracted.
    pub error_category: Option<String>,
    /// Where the run stopped, when it did not match its expectation.
    pub phase: Option<Phase>,
    /// Whether the run dropped a `CLJN_GC_STRESS` inherited from the runner,
    /// because the case is `gc_stress_exempt` (#1479).
    pub gc_stress_exempted: bool,
}

impl CaseReport {
    /// A report for `manifest` with an empty outcome, to be filled in.
    pub(crate) fn new(
        manifest: &CaseManifest,
        engine: &'static str,
        context: &'static str,
    ) -> Self {
        CaseReport {
            id: manifest.id.clone(),
            engine,
            context,
            level: manifest.level,
            area: manifest.area.clone(),
            status: manifest.status,
            result: ResultKind::Pending,
            duration_ms: 0,
            message: String::new(),
            error_category: None,
            phase: None,
            gc_stress_exempted: false,
        }
    }
}

/// The variable that turns on the runtime's GC stress mode.
const GC_STRESS: &str = "CLJN_GC_STRESS";

/// Sets the GC stress mode of the case process `run`: on for a `gc_stress`
/// case, removed for a `gc_stress_exempt` one, so that it does not inherit
/// the runner's (#1479), and inherited otherwise.
pub(crate) fn apply_gc_stress(run: &mut Command, manifest: &CaseManifest) {
    if manifest.gc_stress {
        run.env(GC_STRESS, "1");
    } else if manifest.gc_stress_exempt {
        run.env_remove(GC_STRESS);
    }
}

/// Whether an AOT run of `manifest` drops a `CLJN_GC_STRESS` that the runner
/// would otherwise pass on.
pub(crate) fn drops_inherited_gc_stress(manifest: &CaseManifest) -> bool {
    manifest.gc_stress_exempt && std::env::var_os(GC_STRESS).is_some()
}

/// Aggregate counters for a verification or oracle run.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Summary {
    /// Number of selected cases.
    pub total: usize,
    /// Number of selected active cases.
    pub active: usize,
    /// Number of selected expected-failure cases.
    pub xfail: usize,
    /// Number of selected pending cases.
    pub pending: usize,
    /// Number of passing cases.
    pub passed: usize,
    /// Number of failures matching an `xfail` or expected difference.
    pub expected_failures: usize,
    /// Number of cases excluded by their platform allowlist.
    pub skipped: usize,
    /// Number of required cases that failed.
    pub failed: usize,
    /// Number of expected failures that now pass.
    pub unexpected_passes: usize,
    /// Wall-clock duration of the complete run in milliseconds.
    pub duration_ms: u128,
}

/// Captured result of a child process run with a timeout.
#[derive(Clone, Debug)]
pub(crate) struct ProcessOutput {
    /// Exit status; after a timeout, the status of the killed process.
    pub(crate) status: ExitStatus,
    /// Complete standard output.
    pub(crate) stdout: Vec<u8>,
    /// Complete standard error.
    pub(crate) stderr: Vec<u8>,
    /// Whether the process was killed at the timeout.
    pub(crate) timed_out: bool,
}

/// Outcome of comparing one execution with its fixture contract.
#[derive(Clone, Debug)]
pub(crate) enum MatchResult {
    /// The contract holds; the text describes what matched.
    Match(String),
    /// The contract does not hold: the explanation and the report's error category.
    Mismatch(String, Option<String>),
}

/// Executes selected fixtures and writes versioned JSON and text reports.
///
/// The checksum and every manifest are validated before worker threads start.
/// Each executable case runs in an isolated temporary directory. Reports are
/// sorted by identifier, so worker scheduling cannot affect serialized output.
///
/// An `xfail` that passes is reported as [`ResultKind::UnexpectedPass`] and
/// makes [`VerifyReport::success`] false; callers must promote it explicitly.
///
/// # Errors
///
/// Returns an error for invalid options, checksum or fixture failures, process
/// setup failures, and report I/O errors. A compiler or expectation mismatch is
/// represented in the returned report instead.
pub fn verify(options: &VerifyOptions) -> Result<VerifyReport, String> {
    check_native_options(options.jobs, &options.compiler)?;
    let checksum = verify_checksums(&options.root)?;
    let all_cases = discover_cases(&options.root)?;
    let selected = all_cases
        .into_iter()
        .filter(|case| options.filters.matches(case))
        .collect::<Vec<_>>();
    let started = Instant::now();
    let native = NativeTools {
        compiler: &options.compiler,
        ir_optimization: options.ir_optimization.as_deref(),
        ir_experiment: options.ir_experiment.as_deref(),
        ir_pipeline: options.ir_pipeline.as_deref(),
    };
    let cases = run_cases(selected, options.jobs, |case| execute_case(case, &native));
    let mut summary = summarize(&cases);
    summary.duration_ms = started.elapsed().as_millis();
    let success = summary.failed == 0 && summary.unexpected_passes == 0;
    let report = VerifyReport {
        schema_version: REPORT_SCHEMA_VERSION,
        checksum,
        success,
        summary,
        cases,
    };
    write_report(&options.report_directory, "report", &report)?;
    Ok(report)
}

/// Whether the case may run on this host: `platforms` is empty or names the
/// current OS.
pub(crate) fn platform_matches(platforms: &[String]) -> bool {
    platforms.is_empty()
        || platforms
            .iter()
            .any(|platform| platform == std::env::consts::OS)
}

/// Dispatches the case to the runner of its target, with the manifest timeout.
pub(crate) fn execute_target(case: &Case, native: &NativeTools) -> MatchResult {
    let timeout = Duration::from_millis(case.manifest.timeout_ms);
    match case.manifest.target {
        Target::Reader => execute_reader(case, native.compiler, timeout),
        Target::BuildRun => execute_build_run(case, native, timeout),
        Target::BuildError => execute_build_error(case, native, timeout),
        Target::Project => MatchResult::Mismatch(
            "project execution is not implemented".to_string(),
            Some("unsupported".to_string()),
        ),
    }
}

/// Runs `clojure-native read input.clj` and compares its output structurally
/// with `expected.edn`.
pub(crate) fn execute_reader(case: &Case, compiler: &Path, timeout: Duration) -> MatchResult {
    let input = case.directory.join("input.clj");
    let mut command = Command::new(compiler);
    command.arg("read").arg(&input);
    let output = match run_process(&mut command, timeout) {
        Ok(output) => output,
        Err(error) => {
            return MatchResult::Mismatch(error, Some("runner-error".to_string()));
        }
    };
    if output.timed_out {
        return MatchResult::Mismatch("reader timed out".to_string(), Some("timeout".to_string()));
    }
    if !output.status.success() {
        let stderr = output_text(&output.stderr);
        return MatchResult::Mismatch(
            format!("reader failed: {}", normalize_text(&stderr, case)),
            error_category(&stderr),
        );
    }
    let stdout = match std::str::from_utf8(&output.stdout) {
        Ok(value) => value,
        Err(error) => {
            return MatchResult::Mismatch(
                format!("reader stdout is not valid UTF-8: {error}"),
                Some("runner-error".to_string()),
            );
        }
    };
    let expected = match fs::read_to_string(case.directory.join("expected.edn")) {
        Ok(value) => value,
        Err(error) => {
            return MatchResult::Mismatch(
                format!("cannot read expected.edn: {error}"),
                Some("fixture-error".to_string()),
            );
        }
    };
    match structurally_equal(&expected, stdout) {
        Ok(true) => MatchResult::Match("reader forms match structurally".to_string()),
        Ok(false) => MatchResult::Mismatch(
            format!(
                "reader mismatch\nexpected:\n{}\nactual:\n{}",
                normalize_newlines(&expected),
                normalize_newlines(stdout)
            ),
            Some("output-mismatch".to_string()),
        ),
        Err(error) => MatchResult::Mismatch(error, Some("fixture-error".to_string())),
    }
}

/// Builds `input.clj`, runs the executable in a prepared work directory and
/// checks the whole process contract.
///
/// The contract is the exit status, stdout, stderr and the final work directory.
/// Build failures, timeouts and fixture errors carry their own error category.
pub(crate) fn execute_build_run(
    case: &Case,
    native: &NativeTools,
    timeout: Duration,
) -> MatchResult {
    let temporary = match TempDir::new() {
        Ok(value) => value,
        Err(error) => {
            return MatchResult::Mismatch(
                format!("cannot create temporary directory: {error}"),
                Some("runner-error".to_string()),
            );
        }
    };
    let executable = temporary.path().join("program");
    let mut build = build_command(case, native, &executable);
    let build_output = match run_process(&mut build, timeout) {
        Ok(output) => output,
        Err(error) => {
            return MatchResult::Mismatch(error, Some("runner-error".to_string()));
        }
    };
    if build_output.timed_out {
        return MatchResult::Mismatch("build timed out".to_string(), Some("timeout".to_string()));
    }
    if !build_output.status.success() {
        let stderr = output_text(&build_output.stderr);
        return MatchResult::Mismatch(
            format!("build failed: {}", normalize_text(&stderr, case)),
            error_category(&stderr),
        );
    }

    let work_directory = temporary.path().join("work");
    if let Err(error) = prepare_work_directory(case, &work_directory) {
        return MatchResult::Mismatch(error, Some("fixture-error".to_string()));
    }
    let mut run = Command::new(&executable);
    run.args(&case.manifest.run.args)
        .envs(&case.manifest.run.env)
        .current_dir(&work_directory);
    apply_gc_stress(&mut run, &case.manifest);
    let stdin = match read_stdin(case) {
        Ok(bytes) => bytes,
        Err(error) => {
            return MatchResult::Mismatch(error, Some("fixture-error".to_string()));
        }
    };
    let run_output = match run_process_with_stdin(&mut run, timeout, stdin.as_deref()) {
        Ok(output) => output,
        Err(error) => {
            return MatchResult::Mismatch(error, Some("runner-error".to_string()));
        }
    };
    if run_output.timed_out {
        return MatchResult::Mismatch("program timed out".to_string(), Some("timeout".to_string()));
    }
    let actual_exit = run_output.status.code();
    if actual_exit != Some(case.manifest.run.expected_exit) {
        let stderr = output_text(&run_output.stderr);
        return MatchResult::Mismatch(
            format!(
                "exit status mismatch: expected {}, got {:?}; stderr: {}",
                case.manifest.run.expected_exit,
                actual_exit,
                normalize_text(&stderr, case)
            ),
            error_category(&stderr),
        );
    }

    if let Err(error) = compare_stream(
        case,
        "stdout",
        &expected_stdout_name(case, Engine::Aot),
        "expected.stdout.bin",
        &run_output.stdout,
        true,
    ) {
        return MatchResult::Mismatch(error, Some("output-mismatch".to_string()));
    }
    if let Err(error) = compare_stream(
        case,
        "stderr",
        "expected.stderr",
        "expected.stderr.bin",
        &run_output.stderr,
        false,
    ) {
        let stderr = output_text(&run_output.stderr);
        return MatchResult::Mismatch(error, error_category(&stderr));
    }
    if let Err(error) = compare_work_directory(case, &work_directory) {
        return MatchResult::Mismatch(error, Some("filesystem-mismatch".to_string()));
    }
    MatchResult::Match("native process contract matches".to_string())
}

/// Compares one output stream with its expected file.
///
/// A `binary_name` file is compared byte for byte; otherwise `text_name` is
/// compared as UTF-8 after newline normalization. When `required` is false, a
/// missing text file accepts empty output.
///
/// # Errors
///
/// Returns a message describing the mismatch or the unreadable file.
pub(crate) fn compare_stream(
    case: &Case,
    label: &str,
    text_name: &str,
    binary_name: &str,
    actual: &[u8],
    required: bool,
) -> Result<(), String> {
    let text_path = case.directory.join(text_name);
    let binary_path = case.directory.join(binary_name);
    if binary_path.is_file() {
        let expected = fs::read(&binary_path)
            .map_err(|error| format!("cannot read {}: {error}", binary_path.display()))?;
        if expected != actual {
            return Err(format!(
                "{label} binary mismatch: expected {} bytes, got {} bytes",
                expected.len(),
                actual.len()
            ));
        }
        return Ok(());
    }
    if !text_path.is_file() {
        if !required && actual.is_empty() {
            return Ok(());
        }
        return Err(format!("missing {}", text_path.display()));
    }
    let expected = fs::read_to_string(&text_path)
        .map_err(|error| format!("cannot read {}: {error}", text_path.display()))?;
    let actual = std::str::from_utf8(actual)
        .map_err(|error| format!("{label} is not valid UTF-8: {error}"))?;
    let normalize: &[Normalization] = match label {
        "stdout" => &case.manifest.normalize,
        _ => &[],
    };
    let expected = normalized(&normalize_newlines(&expected), normalize);
    let actual = normalized(&normalize_newlines(actual), normalize);
    if expected != actual {
        return Err(format!(
            "{label} mismatch\nexpected:\n{expected}\nactual:\n{actual}"
        ));
    }
    Ok(())
}

/// The `build` command of `case`'s `input.clj` into `executable`, with the
/// case's source roots and every IR option `native` sets.
fn build_command(case: &Case, native: &NativeTools, executable: &Path) -> Command {
    let mut build = Command::new(native.compiler);
    build
        .arg("build")
        .arg(case.directory.join("input.clj"))
        .arg("-o")
        .arg(executable);
    for root in &case.source_roots {
        build.arg("--source-path").arg(root);
    }
    for (flag, value) in [
        ("--ir-opt", native.ir_optimization),
        ("--ir-experiment", native.ir_experiment),
        ("--ir-pipeline", native.ir_pipeline),
    ] {
        if let Some(value) = value {
            build.arg(flag).arg(value);
        }
    }
    build
}

/// Builds `input.clj`, which must fail, and checks that the normalized compiler
/// stderr contains every non-empty line of `expected.stderr`.
pub(crate) fn execute_build_error(
    case: &Case,
    native: &NativeTools,
    timeout: Duration,
) -> MatchResult {
    let temporary = match TempDir::new() {
        Ok(value) => value,
        Err(error) => {
            return MatchResult::Mismatch(
                format!("cannot create temporary directory: {error}"),
                Some("runner-error".to_string()),
            );
        }
    };
    let executable = temporary.path().join("program");
    let mut command = build_command(case, native, &executable);
    let output = match run_process(&mut command, timeout) {
        Ok(output) => output,
        Err(error) => {
            return MatchResult::Mismatch(error, Some("runner-error".to_string()));
        }
    };
    if output.timed_out {
        return MatchResult::Mismatch("build timed out".to_string(), Some("timeout".to_string()));
    }
    if output.status.success() {
        return MatchResult::Mismatch(
            "build unexpectedly succeeded".to_string(),
            Some("unexpected-success".to_string()),
        );
    }
    let expected = match fs::read_to_string(case.directory.join("expected.stderr")) {
        Ok(value) => value,
        Err(error) => {
            return MatchResult::Mismatch(
                format!("cannot read expected.stderr: {error}"),
                Some("fixture-error".to_string()),
            );
        }
    };
    let stderr = output_text(&output.stderr);
    let actual = normalize_text(&stderr, case);
    let missing = missing_diagnostic_fragments(&expected, &actual);
    if missing.is_empty() {
        MatchResult::Match(format!(
            "build failed in category {}",
            error_category(&actual).unwrap_or_else(|| "compiler-error".to_string())
        ))
    } else {
        MatchResult::Mismatch(
            format!(
                "build failed, but expected diagnostic fragments were missing: {}",
                missing.join(", ")
            ),
            error_category(&actual),
        )
    }
}

/// Returns the non-empty, trimmed lines of `expected` that `actual` lacks.
///
/// `actual` is stderr already passed through [`normalize_text`], which turns
/// every `\` into `/`. Each expected line gets the same separator rewrite
/// before the search, so a fragment that quotes a reader escape such as `\o`
/// still matches. Missing lines are returned verbatim, as written in the fixture.
pub(crate) fn missing_diagnostic_fragments<'a>(expected: &'a str, actual: &str) -> Vec<&'a str> {
    expected
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !actual.contains(&line.replace('\\', "/")))
        .collect()
}

/// Runs `command` with closed stdin; see [`run_process_with_stdin`].
pub(crate) fn run_process(
    command: &mut Command,
    timeout: Duration,
) -> Result<ProcessOutput, String> {
    run_process_with_stdin(command, timeout, None)
}

/// Runs `command`, feeding `stdin` when given, and kills it at `timeout`.
///
/// Stdout and stderr are drained on their own threads, so a full pipe cannot
/// block the child.
///
/// # Errors
///
/// Returns a message when the process cannot start, be waited for or be
/// killed, or when a pipe thread panics.
pub(crate) fn run_process_with_stdin(
    command: &mut Command,
    timeout: Duration,
    stdin: Option<&[u8]>,
) -> Result<ProcessOutput, String> {
    command
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|error| format!("cannot start {:?}: {error}", command.get_program()))?;
    let stdin_writer = match stdin {
        Some(bytes) => {
            let mut pipe = child
                .stdin
                .take()
                .ok_or_else(|| "cannot open process stdin".to_string())?;
            let bytes = bytes.to_vec();
            Some(thread::spawn(move || feed_stdin(&mut pipe, &bytes)))
        }
        None => None,
    };
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "cannot capture process stdout".to_string())?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "cannot capture process stderr".to_string())?;
    let stdout_reader = thread::spawn(move || read_pipe(stdout));
    let stderr_reader = thread::spawn(move || read_pipe(stderr));

    let status = match child
        .wait_timeout(timeout)
        .map_err(|error| format!("cannot wait for process: {error}"))?
    {
        Some(status) => (status, false),
        None => {
            child
                .kill()
                .map_err(|error| format!("cannot kill timed-out process: {error}"))?;
            let status = child
                .wait()
                .map_err(|error| format!("cannot reap timed-out process: {error}"))?;
            (status, true)
        }
    };
    let stdout = stdout_reader
        .join()
        .map_err(|_| "stdout reader thread panicked".to_string())?
        .map_err(|error| format!("cannot read process stdout: {error}"))?;
    let stderr = stderr_reader
        .join()
        .map_err(|_| "stderr reader thread panicked".to_string())?
        .map_err(|error| format!("cannot read process stderr: {error}"))?;
    if let Some(writer) = stdin_writer {
        writer
            .join()
            .map_err(|_| "stdin writer thread panicked".to_string())?
            .map_err(|error| format!("cannot write process stdin: {error}"))?;
    }
    Ok(ProcessOutput {
        status: status.0,
        stdout,
        stderr,
        timed_out: status.1,
    })
}

/// Writes `bytes` to a program's stdin `pipe`. A program may exit without
/// reading all of its input, as a shell pipeline allows, so a closed pipe is
/// not an error.
///
/// # Errors
///
/// Returns any other write error.
fn feed_stdin(pipe: &mut impl Write, bytes: &[u8]) -> io::Result<()> {
    match pipe.write_all(bytes).and_then(|()| pipe.flush()) {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => result,
    }
}

/// Reads `pipe` to its end.
///
/// # Errors
///
/// Returns the read error.
pub(crate) fn read_pipe(mut pipe: impl Read) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    pipe.read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Process output as text, replacing invalid UTF-8.
pub(crate) fn output_text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Converts CRLF and lone carriage returns to line feeds.
///
/// This is the only platform-dependent normalization applied before textual
/// fixture comparison.
pub fn normalize_newlines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Normalizes newlines, replaces the case directory with `<case>` and uses `/`
/// as path separator, so diagnostics compare across hosts.
pub(crate) fn normalize_text(text: &str, case: &Case) -> String {
    normalize_newlines(text)
        .replace(&case.directory.to_string_lossy().to_string(), "<case>")
        .replace('\\', "/")
}

/// Extracts the stable category used in conformance reports.
///
/// Timeout text has precedence, followed by the first `[Edddd]` compiler
/// diagnostic code. Other non-empty output is classified as `runtime-error`.
pub fn error_category(stderr: &str) -> Option<String> {
    if stderr.to_ascii_lowercase().contains("timed out") {
        return Some("timeout".to_string());
    }
    let bytes = stderr.as_bytes();
    for index in 0..bytes.len().saturating_sub(6) {
        if bytes[index] == b'['
            && bytes[index + 1] == b'E'
            && bytes[index + 2..index + 6].iter().all(u8::is_ascii_digit)
            && bytes[index + 6] == b']'
        {
            return Some(stderr[index + 1..index + 6].to_string());
        }
    }
    if !stderr.trim().is_empty() {
        Some("runtime-error".to_string())
    } else {
        None
    }
}

#[cfg(test)]
#[path = "../tests/unit/execution/mod.rs"]
mod tests;
