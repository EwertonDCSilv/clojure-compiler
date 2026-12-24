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
//! - `skipped`: the case does not target this platform.
//!
//! The cause of a divergence is the first rule of [`CAUSES_FILE`] whose text
//! occurs in the message of the first failing run; the rule names the issue
//! or allowed difference that owns it. A divergence that no rule matches is
//! an error, so every divergence in [`BASELINE_FILE`] is linked.

use crate::checksum::verify_checksums;
use crate::engines::Phase;
use crate::execution::*;
use crate::manifest::*;
use crate::report::*;
use crate::runs::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// The versioned baseline, relative to the conformance root.
pub const BASELINE_FILE: &str = "parity/baseline.tsv";
/// The cause rules, relative to the conformance root.
pub const CAUSES_FILE: &str = "parity/causes.tsv";

/// The column header of [`BASELINE_FILE`].
const HEADER: &str = "id\tclass\taot\tbootstrap-direct\tbootstrap-macro-body\ttracking\tcause";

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
}

/// The result of a baseline run.
#[derive(Clone, Debug)]
pub struct BaselineOutcome {
    /// Number of cases per class, by class name.
    pub classes: BTreeMap<&'static str, usize>,
    /// Lines that differ from the committed baseline, `-` for a committed
    /// line that is gone and `+` for a new one; empty after a write.
    pub changes: Vec<String>,
}

/// One rule of [`CAUSES_FILE`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Cause {
    /// The issue URL, `#N` reference, or `ADR-0030 ADn` that owns the cause.
    pub(crate) tracking: String,
    /// Text that occurs in the failing run's message.
    pub(crate) pattern: String,
}

/// The triangular class of a case.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Class {
    /// Every engine and context agrees with the JVM.
    Agree,
    /// AOT agrees with the JVM; the bootstrap does not.
    BootstrapGap,
    /// A bootstrap gap caused by an ADR-0030 allowed difference.
    AllowedDifference,
    /// The bootstrap agrees with the JVM; AOT does not.
    AotGap,
    /// Neither native engine agrees with the JVM.
    BothGap,
    /// The case does not run on this platform.
    Skipped,
}

impl Class {
    /// The class's spelling in the baseline.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Class::Agree => "agree",
            Class::BootstrapGap => "bootstrap-gap",
            Class::AllowedDifference => "allowed-difference",
            Class::AotGap => "aot-gap",
            Class::BothGap => "both-gap",
            Class::Skipped => "skipped",
        }
    }
}

/// One case of the baseline.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct BaselineRow {
    /// Case identifier.
    pub(crate) id: String,
    /// Triangular class.
    pub(crate) class: Class,
    /// Outcome of each run: AOT direct, bootstrap direct, bootstrap macro-body.
    pub(crate) outcomes: [String; 3],
    /// The matched cause, when the case diverges.
    pub(crate) cause: Option<Cause>,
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
    };
    let cases = surveyed_cases(&options.root)?;
    let reports = run_cases(cases, options.jobs, |case| execute_case(case, &native));
    write_survey(&options.report_directory, checksum, &reports)?;
    let rows = baseline_rows(&reports, &causes)?;
    let text = render(&rows);
    let path = options.root.join(BASELINE_FILE);
    let changes = match options.mode {
        BaselineMode::Write => {
            fs::write(&path, &text)
                .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
            Vec::new()
        }
        BaselineMode::Check => changes(&fs::read_to_string(&path).unwrap_or_default(), &text),
    };
    Ok(BaselineOutcome {
        classes: class_counts(&rows),
        changes,
    })
}

/// Reads `path` as text.
fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("cannot read {}: {error}", path.display()))
}

/// The active `build-run` cases below `root`, each set to run on AOT and
/// on the bootstrap engine in the direct and macro-body contexts, with the
/// case's own status on every engine.
pub(crate) fn surveyed_cases(root: &Path) -> Result<Vec<Case>, String> {
    let mut cases = discover_cases(root)?;
    cases.retain(|case| {
        case.manifest.status == CaseStatus::Active && case.manifest.target == Target::BuildRun
    });
    for case in &mut cases {
        case.manifest.engines = vec![Engine::Aot, Engine::Bootstrap];
        case.manifest.contexts = vec![Context::Direct, Context::MacroBody];
        case.manifest.expectations.clear();
    }
    Ok(cases)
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

/// One row per case of the sorted survey `reports`.
///
/// # Errors
///
/// Every divergence that no cause matches, one per line.
pub(crate) fn baseline_rows(
    reports: &[CaseReport],
    causes: &[Cause],
) -> Result<Vec<BaselineRow>, String> {
    let mut runs: BTreeMap<&str, Vec<&CaseReport>> = BTreeMap::new();
    for report in reports {
        runs.entry(report.id.as_str()).or_default().push(report);
    }
    let rows = runs
        .into_iter()
        .map(|(id, runs)| baseline_row(id, &runs, causes));
    let (rows, unmatched): (Vec<_>, Vec<_>) = rows.partition(Result::is_ok);
    if !unmatched.is_empty() {
        let lines = unmatched.into_iter().filter_map(Result::err);
        return Err(format!(
            "divergences without a rule in {CAUSES_FILE}:\n{}",
            lines.collect::<Vec<_>>().join("\n")
        ));
    }
    Ok(rows.into_iter().filter_map(Result::ok).collect())
}

/// The row of case `id` from its runs, in report order: AOT direct, then
/// bootstrap direct and macro-body.
///
/// # Errors
///
/// `<id>: <first message line>` when the case diverges and no cause matches.
pub(crate) fn baseline_row(
    id: &str,
    runs: &[&CaseReport],
    causes: &[Cause],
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
        Some(run) => Some(matching_cause(run, causes).ok_or_else(|| {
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

/// The outcome of one run: `pass`, `skipped` or `fail:<phase>`.
pub(crate) fn outcome(run: &CaseReport) -> String {
    match run.result {
        ResultKind::Pass => "pass".into(),
        ResultKind::Skipped => "skipped".into(),
        _ => format!("fail:{}", run.phase.map_or("unknown", Phase::name)),
    }
}

/// The first cause whose pattern occurs in the message of `run`.
pub(crate) fn matching_cause(run: &CaseReport, causes: &[Cause]) -> Option<Cause> {
    causes
        .iter()
        .find(|cause| run.message.contains(&cause.pattern))
        .cloned()
}

/// The class of a case from its three outcomes and its cause.
pub(crate) fn classify_case(outcomes: &[String; 3], cause: Option<&Cause>) -> Class {
    if outcomes.iter().any(|outcome| outcome == "skipped") {
        return Class::Skipped;
    }
    let aot = outcomes[0] == "pass";
    let bootstrap = outcomes[1] == "pass" && outcomes[2] == "pass";
    let allowed = cause.is_some_and(|cause| cause.tracking.starts_with("ADR-0030 AD"));
    match (aot, bootstrap) {
        (true, true) => Class::Agree,
        (true, false) if allowed => Class::AllowedDifference,
        (true, false) => Class::BootstrapGap,
        (false, true) => Class::AotGap,
        (false, false) => Class::BothGap,
    }
}

/// The baseline text: a comment, the header, then one line per row.
pub(crate) fn render(rows: &[BaselineRow]) -> String {
    let mut text = format!(
        "# Generated by `make parity-baseline` (#1186); do not edit. Causes: {CAUSES_FILE}.\n\
         {HEADER}\n"
    );
    for row in rows {
        let (tracking, pattern) = row.cause.as_ref().map_or(("-", "-"), |cause| {
            (cause.tracking.as_str(), cause.pattern.as_str())
        });
        let [aot, direct, macro_body] = &row.outcomes;
        text.push_str(&format!(
            "{}\t{}\t{aot}\t{direct}\t{macro_body}\t{tracking}\t{pattern}\n",
            row.id,
            row.class.name()
        ));
    }
    text
}

/// The lines that differ between the `committed` and the `measured` baseline.
pub(crate) fn changes(committed: &str, measured: &str) -> Vec<String> {
    let old = committed.lines().collect::<std::collections::BTreeSet<_>>();
    let new = measured.lines().collect::<std::collections::BTreeSet<_>>();
    let gone = old.difference(&new).map(|line| format!("-{line}"));
    let added = new.difference(&old).map(|line| format!("+{line}"));
    gone.chain(added).collect()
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
