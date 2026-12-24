//! The native engines and contexts a `build-run` case runs in (#1188,
//! ADR-0030).
//!
//! The AOT engine builds `input.clj` and runs the executable; it is the
//! runner's original path, in [`crate::execution`]. This module adds the
//! bootstrap engine:
//!
//! - `direct`: `clojure-native run input.clj`, the interpreter running the
//!   program as a script, in the same prepared work directory;
//! - `macro-body`: the program becomes the body of a macro, wrapped in
//!   `with-out-str`, and a one-line program prints the text the macro body
//!   printed while it expanded. The build interpreter evaluates every form.
//!
//! A bootstrap run compares the exit status, standard output and the final
//! work directory. Standard error is not compared: native messages differ by
//! engine (ADR-0030 AD3). `build-time` is rejected by the manifest until the
//! runner executes it.

use crate::execution::*;
use crate::manifest::*;
use crate::workspace::*;
use serde::Serialize;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;
use tempfile::TempDir;

/// Where a failing run stopped.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    /// Preparing the run: temporary directories, fixtures, processes.
    Setup,
    /// Building, or expanding a macro body during the build.
    Build,
    /// Running the program: its exit status or a timeout.
    Run,
    /// Comparing output or files with the fixture.
    Compare,
}

impl Phase {
    /// The phase's spelling in reports.
    pub fn name(self) -> &'static str {
        match self {
            Phase::Setup => "setup",
            Phase::Build => "build",
            Phase::Run => "run",
            Phase::Compare => "compare",
        }
    }
}

/// One engine and context in which a case runs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct EngineRun {
    /// The native engine.
    pub(crate) engine: Engine,
    /// The evaluation context.
    pub(crate) context: Context,
}

/// The name of the macro the `macro-body` wrapper defines.
pub(crate) const MACRO_BODY_NAME: &str = "__cljn-parity-macro-body";

/// The runs of `manifest`: AOT in the direct context, then bootstrap in each
/// of the case's contexts.
pub(crate) fn planned_runs(manifest: &CaseManifest) -> Vec<EngineRun> {
    let contexts = manifest.run_contexts();
    let mut runs = Vec::new();
    for engine in manifest.run_engines() {
        let own: &[Context] = match engine {
            Engine::Aot => &[Context::Direct],
            Engine::Bootstrap => &contexts,
        };
        runs.extend(own.iter().map(|&context| EngineRun { engine, context }));
    }
    runs
}

/// The phase a mismatch of the runner belongs to, from its message and
/// category.
///
/// INVARIANT: every message is written by this crate: build steps begin with
/// `build`, run steps report a timeout or an exit status, and setup failures
/// carry the `runner-error` or `fixture-error` category.
pub(crate) fn failure_phase(message: &str, category: Option<&str>) -> Phase {
    let run = [
        "program timed out",
        "exit status mismatch",
        "reader timed out",
        "reader failed",
    ];
    if matches!(category, Some("runner-error" | "fixture-error")) {
        Phase::Setup
    } else if message.starts_with("build") {
        Phase::Build
    } else if run.iter().any(|prefix| message.starts_with(prefix)) {
        Phase::Run
    } else {
        Phase::Compare
    }
}

/// The `macro-body` program for the source `program`: a macro whose body
/// evaluates the program's forms and returns what they printed, and a call
/// that prints that text at run time.
pub(crate) fn macro_body_source(program: &str) -> String {
    format!(
        "(defmacro {MACRO_BODY_NAME} [] (with-out-str (do\n{program}\n)))\n\
         (print ({MACRO_BODY_NAME}))\n"
    )
}

/// Runs `case` on the bootstrap engine in `context` and checks its contract.
pub(crate) fn execute_bootstrap(
    case: &Case,
    compiler: &Path,
    context: Context,
    timeout: Duration,
) -> MatchResult {
    let temporary = match TempDir::new() {
        Ok(value) => value,
        Err(error) => return setup_error(format!("cannot create temporary directory: {error}")),
    };
    let program = match context {
        Context::Direct => interpreted(case, compiler),
        Context::MacroBody => match macro_body_program(case, compiler, temporary.path(), timeout) {
            Ok(command) => command,
            Err(mismatch) => return mismatch,
        },
        Context::BuildTime => {
            return setup_error("the runner does not execute build-time cases".into())
        }
    };
    run_and_compare(case, program, &temporary.path().join("work"), timeout)
}

/// `clojure-native run input.clj`, with the case's source roots, from which
/// the interpreter loads the namespaces the case requires; the case
/// directory is the entry's own root.
///
/// Both paths are made absolute, since the program runs in the work
/// directory.
fn interpreted(case: &Case, compiler: &Path) -> Command {
    let mut command = Command::new(absolute(compiler));
    command
        .arg("run")
        .arg(absolute(&case.directory.join("input.clj")));
    for root in &case.source_roots {
        command.arg("--source-path").arg(absolute(root));
    }
    command
}

/// `path` made absolute against the current directory; `path` itself when
/// the current directory is unavailable.
fn absolute(path: &Path) -> std::path::PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Writes the `macro-body` wrapper of `case` into `scratch`, builds it, and
/// returns the command that runs the executable.
///
/// The program runs while the build expands, so the build runs in its own
/// copy of the case's work directory, where a relative `slurp` finds the
/// files the executable would find when it runs (#1228). Every path is made
/// absolute for that reason.
///
/// # Errors
///
/// A mismatch when the wrapper or the work directory cannot be written, or
/// the build fails.
fn macro_body_program(
    case: &Case,
    compiler: &Path,
    scratch: &Path,
    timeout: Duration,
) -> Result<Command, MatchResult> {
    let source = fs::read_to_string(case.directory.join("input.clj"))
        .map_err(|error| fixture_error(format!("cannot read input.clj: {error}")))?;
    let wrapper = scratch.join("macro_body.clj");
    fs::write(&wrapper, macro_body_source(&source))
        .map_err(|error| setup_error(format!("cannot write the macro-body wrapper: {error}")))?;
    let executable = scratch.join("program");
    let build_work = scratch.join("build-work");
    prepare_work_directory(case, &build_work).map_err(fixture_error)?;
    let mut build = Command::new(absolute(compiler));
    build.arg("build").arg(&wrapper).arg("-o").arg(&executable);
    build.arg("--source-path").arg(absolute(&case.directory));
    for root in &case.source_roots {
        build.arg("--source-path").arg(absolute(root));
    }
    build.current_dir(&build_work);
    build_step(case, &mut build, timeout)?;
    Ok(Command::new(executable))
}

/// Runs `build`, mapping a failure or a timeout to a build-phase mismatch.
///
/// # Errors
///
/// A mismatch when the build cannot start, times out or fails.
fn build_step(case: &Case, build: &mut Command, timeout: Duration) -> Result<(), MatchResult> {
    let output = run_process(build, timeout)
        .map_err(|error| MatchResult::Mismatch(error, Some("runner-error".into())))?;
    if output.timed_out {
        return Err(MatchResult::Mismatch(
            "build timed out".into(),
            Some("timeout".into()),
        ));
    }
    if output.status.success() {
        return Ok(());
    }
    let stderr = output_text(&output.stderr);
    Err(MatchResult::Mismatch(
        format!("build failed: {}", normalize_text(&stderr, case)),
        error_category(&stderr),
    ))
}

/// Runs `program` in a fresh `work` directory with the case's arguments,
/// environment and stdin, then compares exit status, stdout and files.
fn run_and_compare(
    case: &Case,
    mut program: Command,
    work: &Path,
    timeout: Duration,
) -> MatchResult {
    if let Err(error) = prepare_work_directory(case, work) {
        return fixture_error(error);
    }
    program
        .args(&case.manifest.run.args)
        .envs(&case.manifest.run.env)
        .current_dir(work);
    let stdin = match read_stdin(case) {
        Ok(bytes) => bytes,
        Err(error) => return fixture_error(error),
    };
    let output = match run_process_with_stdin(&mut program, timeout, stdin.as_deref()) {
        Ok(output) => output,
        Err(error) => return setup_error(error),
    };
    if output.timed_out {
        return MatchResult::Mismatch("program timed out".into(), Some("timeout".into()));
    }
    compare_run(case, &output, work)
}

/// The case's stdin bytes, when it declares a stdin file.
///
/// # Errors
///
/// A message when the declared file is unsafe or unreadable.
pub(crate) fn read_stdin(case: &Case) -> Result<Option<Vec<u8>>, String> {
    let Some(relative) = case.manifest.run.stdin.as_deref() else {
        return Ok(None);
    };
    let path = safe_join(&case.directory, relative)?;
    fs::read(&path)
        .map(Some)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))
}

/// Compares a finished bootstrap run with the case: exit status, the
/// bootstrap's expected stdout, and the work directory.
fn compare_run(case: &Case, output: &ProcessOutput, work: &Path) -> MatchResult {
    let expected_exit = case.manifest.run.expected_exit;
    if output.status.code() != Some(expected_exit) {
        let stderr = output_text(&output.stderr);
        return MatchResult::Mismatch(
            format!(
                "exit status mismatch: expected {expected_exit}, got {:?}; stderr: {}",
                output.status.code(),
                normalize_text(&stderr, case)
            ),
            error_category(&stderr),
        );
    }
    let expected = expected_stdout_name(case, Engine::Bootstrap);
    if let Err(error) = compare_stream(
        case,
        "stdout",
        &expected,
        "expected.stdout.bin",
        &output.stdout,
        true,
    ) {
        return MatchResult::Mismatch(error, Some("output-mismatch".into()));
    }
    if let Err(error) = compare_work_directory(case, work) {
        return MatchResult::Mismatch(error, Some("filesystem-mismatch".into()));
    }
    MatchResult::Match("bootstrap process contract matches".into())
}

/// The file name of `engine`'s expected stdout in `case`'s directory.
pub(crate) fn expected_stdout_name(case: &Case, engine: Engine) -> String {
    let path = case.manifest.expected_stdout(&case.directory, engine);
    path.file_name().map_or_else(
        || "expected.stdout".into(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// A setup-phase mismatch.
fn setup_error(message: String) -> MatchResult {
    MatchResult::Mismatch(message, Some("runner-error".into()))
}

/// A mismatch caused by an unreadable or invalid fixture.
fn fixture_error(message: String) -> MatchResult {
    MatchResult::Mismatch(message, Some("fixture-error".into()))
}

#[cfg(test)]
#[path = "../tests/unit/engines/mod.rs"]
mod tests;
