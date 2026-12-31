//! The Bootstrap × AOT × JVM divergence baseline (#1186, ADR-0030).
//!
//! The baseline runs every active `build-run` case on both native engines,
//! whatever its manifest lists: AOT in the direct context, and the bootstrap
//! engine in the direct and macro-body contexts. The JVM side is the case's
//! committed expectation, which the oracle checks. Each case gets one
//! triangular class:
//!
//! - `agree`: JVM, AOT and bootstrap agree in every context;
//! - `bootstrap-gap`: JVM and AOT agree, and the bootstrap differs;
//! - `allowed-difference`: a bootstrap gap whose cause is an ADR-0030
//!   allowed difference;
//! - `aot-gap`: the bootstrap agrees with the JVM, and AOT does not;
//! - `both-gap`: neither native engine agrees with the JVM;
//! - `skipped`: the case does not target this platform;
//! - `pending`: the case is inventory; it is not run, but it stays in every
//!   denominator (ADR-0030 §5).
//!
//! `active` and `xfail` cases run; an `xfail` case that fails on AOT takes
//! its manifest's tracking as cause. The baseline's text format is in
//! [`table`], the gate that compares two baselines in [`diff`] (#1190), and
//! the metrics report in [`report`] (#1189).
//!
//! The cause of a divergence is the first rule of [`CAUSES_FILE`] whose text
//! occurs in the message of the first failing run, or whose `case=<id>`
//! names the case; the rule names the issue
//! or allowed difference that owns it. A divergence that no rule matches is
//! an error, so every divergence in [`BASELINE_FILE`] is linked.
//!
//! With a [`Shard`], the baseline measures and checks only the cases and the
//! committed rows of that shard. A sharded write leaves [`BASELINE_FILE`]
//! alone: `scripts/conformance.sh` joins the measured rows of every shard.

use crate::checksum::verify_checksums;
use crate::engines::Phase;
use crate::execution::*;
use crate::manifest::*;
use crate::report::*;
use crate::runs::*;
use crate::shard::Shard;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

mod diff;
pub mod report;
mod table;

pub(crate) use table::*;

/// The versioned baseline, relative to the conformance root.
pub const BASELINE_FILE: &str = "parity/baseline.tsv";
/// The cause rules, relative to the conformance root.
pub const CAUSES_FILE: &str = "parity/causes.tsv";

/// Whether [`parity_baseline`] compares with the committed baseline or
/// replaces it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BaselineMode {
    /// Report the rows that differ from the committed baseline.
    Check,
    /// Write the measured baseline.
    Write,
}

/// Paths and settings of [`parity_baseline`].
#[derive(Clone, Debug)]
pub struct BaselineOptions {
    /// Conformance root, which holds [`BASELINE_FILE`] and [`CAUSES_FILE`].
    pub root: PathBuf,
    /// Native compiler executable.
    pub compiler: PathBuf,
    /// Directory that receives the `parity-survey` reports.
    pub report_directory: PathBuf,
    /// Worker count in the inclusive range `1..=MAX_JOBS`.
    pub jobs: usize,
    /// Check or write.
    pub mode: BaselineMode,
    /// The shard to measure, or `None` for every case.
    pub shard: Option<Shard>,
}

/// The result of a baseline run.
#[derive(Clone, Debug)]
pub struct BaselineOutcome {
    /// Number of cases per class, by class name.
    pub classes: BTreeMap<&'static str, usize>,
    /// One line per case that differs from the committed baseline, starting
    /// with `NEW DIVERGENCE`, `CONVERGED`, `CHANGED`, `ADDED` or `REMOVED`;
    /// empty after a write.
    pub changes: Vec<String>,
}

/// The declared status and tracking of a surveyed case.
#[derive(Clone, Debug)]
pub(crate) struct Declared {
    /// The case's own status.
    pub(crate) status: CaseStatus,
    /// The case's own tracking.
    pub(crate) tracking: String,
}

/// The cases a baseline measures.
pub(crate) struct Survey {
    /// The active and xfail cases, set to run on every engine and context.
    pub(crate) cases: Vec<Case>,
    /// The declared status and tracking of each case, pending ones included.
    pub(crate) declared: BTreeMap<String, Declared>,
}

/// Measures the baseline and checks or writes [`BASELINE_FILE`].
///
/// # Errors
///
/// Returns an error for invalid options, checksum, fixture or cause-file
/// failures, a divergence that no cause matches, and report or baseline I/O
/// errors. A difference from the committed baseline is reported in
/// [`BaselineOutcome::changes`] instead.
pub fn parity_baseline(options: &BaselineOptions) -> Result<BaselineOutcome, String> {
    check_native_options(options.jobs, &options.compiler)?;
    let checksum = verify_checksums(&options.root)?;
    let causes = parse_causes(&read(&options.root.join(CAUSES_FILE))?)?;
    let native = NativeTools {
        compiler: &options.compiler,
        ir_optimization: None,
        ir_experiment: None,
        ir_pipeline: None,
    };
    let survey = surveyed_cases(&options.root, options.shard)?;
    let reports = run_cases(survey.cases, options.jobs, |case| {
        execute_case(case, &native)
    });
    write_survey(&options.report_directory, checksum, &reports)?;
    let rows = baseline_rows(&reports, &causes, &survey.declared)?;
    let text = render(&rows);
    write_text(&options.report_directory.join("parity-baseline.tsv"), &text)?;
    let path = options.root.join(BASELINE_FILE);
    let changes = match options.mode {
        BaselineMode::Write => {
            if options.shard.is_none() {
                write_text(&path, &text)?;
            }
            Vec::new()
        }
        BaselineMode::Check => {
            let committed = fs::read_to_string(&path).unwrap_or_default();
            let mut committed = parse_baseline(&committed)?;
            committed.retain(|row| in_shard(options.shard, &row.id));
            diff::compare(&committed, &rows)
        }
    };
    Ok(BaselineOutcome {
        classes: class_counts(&rows),
        changes,
    })
}

/// Whether `id` belongs to `shard`; every id does without a shard.
fn in_shard(shard: Option<Shard>, id: &str) -> bool {
    match shard {
        Some(shard) => shard.contains(id),
        None => true,
    }
}

/// Writes `text` to `path`.
fn write_text(path: &Path, text: &str) -> Result<(), String> {
    fs::write(path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

/// Reads `path` as text.
fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("cannot read {}: {error}", path.display()))
}

/// The `build-run` cases below `root`, of `shard` when one is given. Active
/// and xfail cases are set to run as active on AOT and on the bootstrap
/// engine in the direct and macro-body contexts; pending cases are only
/// declared.
pub(crate) fn surveyed_cases(root: &Path, shard: Option<Shard>) -> Result<Survey, String> {
    let mut cases = discover_cases(root)?;
    cases.retain(|case| {
        case.manifest.target == Target::BuildRun && in_shard(shard, &case.manifest.id)
    });
    let declared = cases
        .iter()
        .map(|case| {
            let declared = Declared {
                status: case.manifest.status,
                tracking: case.manifest.tracking.clone(),
            };
            (case.manifest.id.clone(), declared)
        })
        .collect();
    cases.retain(|case| case.manifest.status != CaseStatus::Pending);
    for case in &mut cases {
        case.manifest.status = CaseStatus::Active;
        case.manifest.engines = vec![Engine::Aot, Engine::Bootstrap];
        case.manifest.contexts = vec![Context::Direct, Context::MacroBody];
        case.manifest.expectations.clear();
    }
    Ok(Survey { cases, declared })
}

/// Writes the survey's runs as `parity-survey.json` and its summary.
fn write_survey(directory: &Path, checksum: String, reports: &[CaseReport]) -> Result<(), String> {
    let summary = summarize(reports);
    let report = VerifyReport {
        schema_version: REPORT_SCHEMA_VERSION,
        checksum,
        success: summary.failed == 0,
        summary,
        cases: reports.to_vec(),
    };
    write_report(directory, "parity-survey", &report)
}

/// Parses [`CAUSES_FILE`]: one `<tracking>\t<pattern>` rule per line, with
/// blank lines and `# ` comments ignored.
///
/// # Errors
///
/// The line number of a rule without a tab, or with an empty field.
pub(crate) fn parse_causes(text: &str) -> Result<Vec<Cause>, String> {
    let rules = text
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty() && !is_comment(line));
    rules
        .map(|(index, line)| match line.split_once('\t') {
            Some((tracking, pattern)) if !tracking.is_empty() && !pattern.is_empty() => Ok(Cause {
                tracking: tracking.to_string(),
                pattern: pattern.to_string(),
            }),
            _ => Err(format!(
                "{CAUSES_FILE}:{}: expected `<tracking>\\t<pattern>`",
                index + 1
            )),
        })
        .collect()
}

/// Whether `line` of [`CAUSES_FILE`] is a comment: `#` alone or followed by
/// a space, so a `#1198` tracking reference is not one.
fn is_comment(line: &str) -> bool {
    line == "#" || line.starts_with("# ")
}

/// One row per case: the runs of the sorted survey `reports`, and a pending
/// row for each declared pending case.
///
/// # Errors
///
/// Every divergence that no cause matches, one per line.
pub(crate) fn baseline_rows(
    reports: &[CaseReport],
    causes: &[Cause],
    declared: &BTreeMap<String, Declared>,
) -> Result<Vec<BaselineRow>, String> {
    let mut runs: BTreeMap<&str, Vec<&CaseReport>> = BTreeMap::new();
    for report in reports {
        runs.entry(report.id.as_str()).or_default().push(report);
    }
    let mut rows = Vec::new();
    let mut unmatched = Vec::new();
    for (id, runs) in runs {
        match baseline_row(id, &runs, causes, declared.get(id)) {
            Ok(row) => rows.push(row),
            Err(line) => unmatched.push(line),
        }
    }
    if !unmatched.is_empty() {
        return Err(format!(
            "divergences without a rule in {CAUSES_FILE}:\n{}",
            unmatched.join("\n")
        ));
    }
    rows.extend(pending_rows(declared));
    rows.sort_by(|left, right| left.id.cmp(&right.id));
    Ok(rows)
}

/// A row for each declared pending case.
fn pending_rows(declared: &BTreeMap<String, Declared>) -> impl Iterator<Item = BaselineRow> + '_ {
    declared
        .iter()
        .filter(|(_, declared)| declared.status == CaseStatus::Pending)
        .map(|(id, _)| BaselineRow {
            id: id.clone(),
            class: Class::Pending,
            outcomes: ["pending".into(), "pending".into(), "pending".into()],
            cause: None,
        })
}

/// The row of case `id` from its runs, in report order: AOT direct, then
/// bootstrap direct and macro-body.
///
/// The cause is that of the first failing bootstrap run, else of the AOT
/// run. An xfail case that fails on AOT takes its own tracking as cause.
///
/// # Errors
///
/// `<id>: <first message line>` when the case diverges and no cause matches.
pub(crate) fn baseline_row(
    id: &str,
    runs: &[&CaseReport],
    causes: &[Cause],
    declared: Option<&Declared>,
) -> Result<BaselineRow, String> {
    let outcome = |index: usize| {
        runs.get(index)
            .map_or_else(|| "missing".into(), |run| outcome(run))
    };
    let outcomes = [outcome(0), outcome(1), outcome(2)];
    let failing = runs
        .iter()
        .skip(1)
        .chain(runs.first())
        .find(|run| run.result == ResultKind::Fail);
    let cause = match failing {
        Some(run) => Some(run_cause(run, causes, declared).ok_or_else(|| {
            let first = run.message.lines().next().unwrap_or("");
            format!("{id}: [{}/{}] {first}", run.engine, run.context)
        })?),
        None => None,
    };
    let class = classify_case(&outcomes, cause.as_ref());
    Ok(BaselineRow {
        id: id.to_string(),
        class,
        outcomes,
        cause,
    })
}

/// The cause of the failing `run`: the case's own tracking for an AOT
/// failure of an xfail case, else the first matching rule.
fn run_cause(run: &CaseReport, causes: &[Cause], declared: Option<&Declared>) -> Option<Cause> {
    let xfail = declared.filter(|declared| declared.status == CaseStatus::Xfail);
    match xfail {
        Some(declared) if run.engine == Engine::Aot.name() => Some(Cause {
            tracking: declared.tracking.clone(),
            pattern: "xfail".into(),
        }),
        _ => matching_cause(run, causes),
    }
}

/// The outcome of one run: `pass`, `skipped` or `fail:<phase>`.
pub(crate) fn outcome(run: &CaseReport) -> String {
    match run.result {
        ResultKind::Pass => "pass".into(),
        ResultKind::Skipped => "skipped".into(),
        _ => format!("fail:{}", run.phase.map_or("unknown", Phase::name)),
    }
}

/// The first cause that matches `run`: a `case=<id>` pattern names the
/// case itself, and any other pattern must occur in the run's message.
pub(crate) fn matching_cause(run: &CaseReport, causes: &[Cause]) -> Option<Cause> {
    causes
        .iter()
        .find(|cause| match cause.pattern.strip_prefix("case=") {
            Some(id) => run.id == id,
            None => run.message.contains(&cause.pattern),
        })
        .cloned()
}

/// The number of rows of each class.
fn class_counts(rows: &[BaselineRow]) -> BTreeMap<&'static str, usize> {
    let mut counts = BTreeMap::new();
    for row in rows {
        *counts.entry(row.class.name()).or_insert(0) += 1;
    }
    counts
}

#[cfg(test)]
#[path = "../tests/unit/baseline/mod.rs"]
mod tests;
