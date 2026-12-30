//! Scheduling of conformance runs: worker threads, one run per engine and
//! context of a case, and classification of each run against its status.
//!
//! [`crate::verify`] and [`crate::parity_baseline`] share this layer; the
//! target runners live in [`crate::execution`] and [`crate::engines`].

use crate::engines::*;
use crate::execution::*;
use crate::manifest::*;
use crate::MAX_JOBS;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::{mpsc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// Checks the worker count and the compiler path of a native run.
///
/// # Errors
///
/// A message when `jobs` is outside `1..=MAX_JOBS` or `compiler` is not a file.
pub(crate) fn check_native_options(jobs: usize, compiler: &Path) -> Result<(), String> {
    if !(1..=MAX_JOBS).contains(&jobs) {
        return Err(format!("jobs must be between 1 and {MAX_JOBS}, got {jobs}"));
    }
    if !compiler.is_file() {
        return Err(format!(
            "compiler executable does not exist: {}",
            compiler.display()
        ));
    }
    Ok(())
}

/// Runs `execute` on every case with `jobs` worker threads and returns the
/// reports in a deterministic order (see [`sort_reports`]).
pub(crate) fn run_cases<F>(cases: Vec<Case>, jobs: usize, execute: F) -> Vec<CaseReport>
where
    F: Fn(&Case) -> Vec<CaseReport> + Sync,
{
    let queue = Mutex::new(VecDeque::from(cases));
    let (sender, receiver) = mpsc::channel();
    thread::scope(|scope| {
        for _ in 0..jobs {
            let sender = sender.clone();
            let (queue, execute) = (&queue, &execute);
            scope.spawn(move || loop {
                // INVARIANT: no worker panics while it holds the queue lock.
                let case = queue.lock().expect("case queue poisoned").pop_front();
                let Some(case) = case else {
                    break;
                };
                if sender.send(execute(&case)).is_err() {
                    break;
                }
            });
        }
    });
    drop(sender);
    let mut reports = receiver.into_iter().flatten().collect::<Vec<_>>();
    sort_reports(&mut reports);
    reports
}

/// Runs every planned engine and context of one case (see
/// [`planned_runs`]) and returns one report per run.
pub(crate) fn execute_case(case: &Case, native: &NativeTools) -> Vec<CaseReport> {
    planned_runs(&case.manifest)
        .into_iter()
        .map(|run| execute_run(case, run, native))
        .collect()
}

/// The compiler and the IR settings that every native build of a run uses.
pub(crate) struct NativeTools<'a> {
    /// The `clojure-native` executable.
    pub(crate) compiler: &'a Path,
    /// The IR profile passed to AOT builds.
    pub(crate) ir_optimization: Option<&'a str>,
    /// The IR experiment passed to AOT builds.
    pub(crate) ir_experiment: Option<&'a str>,
    /// The IR pipeline passed to AOT builds.
    pub(crate) ir_pipeline: Option<&'a str>,
}

/// Runs `case` on one engine in one context and classifies the result
/// against that engine's status.
///
/// Pending runs and cases for other platforms are reported without running.
/// An active run passes on a match; an xfail run reports an unexpected pass
/// on a match and an expected failure otherwise.
fn execute_run(case: &Case, run: EngineRun, native: &NativeTools) -> CaseReport {
    let started = Instant::now();
    let manifest = &case.manifest;
    let mut report = CaseReport::new(manifest, run.engine.name(), run.context.name());
    report.status = manifest.engine_status(run.engine);
    let reason = manifest.engine_reason(run.engine);
    if report.status == CaseStatus::Pending {
        report.message = reason.to_string();
        return report;
    }
    if !platform_matches(&manifest.run.platforms) {
        report.result = ResultKind::Skipped;
        report.message = format!(
            "case is restricted to platforms: {}",
            manifest.run.platforms.join(", ")
        );
        return report;
    }
    report.gc_stress_exempted =
        matches!(run.engine, Engine::Aot) && drops_inherited_gc_stress(manifest);
    let outcome = match run.engine {
        Engine::Aot => execute_target(case, native),
        Engine::Bootstrap => {
            let timeout = Duration::from_millis(manifest.timeout_ms);
            execute_bootstrap(case, native.compiler, run.context, timeout)
        }
    };
    if let MatchResult::Mismatch(message, category) = &outcome {
        report.phase = Some(failure_phase(message, category.as_deref()));
    }
    (report.result, report.message, report.error_category) =
        classify(report.status, reason, outcome);
    report.duration_ms = started.elapsed().as_millis();
    report
}

/// The result, message and category of an outcome under `status`.
///
/// `status` is never pending: pending runs are reported before executing.
pub(crate) fn classify(
    status: CaseStatus,
    reason: &str,
    outcome: MatchResult,
) -> (ResultKind, String, Option<String>) {
    match (status, outcome) {
        (CaseStatus::Xfail, MatchResult::Mismatch(message, category)) => (
            ResultKind::ExpectedFailure,
            format!("{reason}: {message}"),
            category,
        ),
        (CaseStatus::Xfail, MatchResult::Match(message)) => (
            ResultKind::UnexpectedPass,
            format!("xfail passed and must be promoted: {message}"),
            None,
        ),
        (_, MatchResult::Match(message)) => (ResultKind::Pass, message, None),
        (_, MatchResult::Mismatch(message, category)) => (ResultKind::Fail, message, category),
    }
}

/// Orders reports by case identifier, then engine, then context, so worker
/// scheduling cannot affect a serialized report.
pub(crate) fn sort_reports(reports: &mut [CaseReport]) {
    reports.sort_by(|left, right| {
        (&left.id, left.engine, left.context).cmp(&(&right.id, right.engine, right.context))
    });
}
