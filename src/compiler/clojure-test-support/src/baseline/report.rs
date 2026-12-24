//! The parity report (#1189): the metrics of one baseline, written as JSON,
//! text and CSV.
//!
//! ADR-0030 §5 reports strict parity, per-context support and the
//! declared-difference rate separately. Every case of the baseline is in each
//! denominator, pending and skipped cases included, and an `xfail` never
//! counts as agreement. The report is a pure function of the baseline text,
//! so two measurements that give the same baseline give the same report.

use super::table::{parse_baseline, BaselineRow, Class, CLASSES};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Revision of the [`ParityReport`] schema.
pub const PARITY_REPORT_SCHEMA_VERSION: u32 = 1;

/// The run names of the baseline's outcome columns, in column order.
const RUNS: [&str; 3] = ["aot/direct", "bootstrap/direct", "bootstrap/macro-body"];

/// A count out of a total, with the ratio rounded to four decimals.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Ratio {
    /// Cases counted.
    pub count: usize,
    /// Cases in the denominator.
    pub total: usize,
    /// `count / total`, rounded to four decimals; zero when `total` is zero.
    pub ratio: f64,
}

impl Ratio {
    /// `count` out of `total`.
    pub(crate) fn new(count: usize, total: usize) -> Ratio {
        let ratio = match total {
            0 => 0.0,
            _ => (count as f64 / total as f64 * 10_000.0).round() / 10_000.0,
        };
        Ratio {
            count,
            total,
            ratio,
        }
    }

    /// `count/total (pp.pp%)`.
    fn text(self) -> String {
        format!("{}/{} ({:.2}%)", self.count, self.total, self.ratio * 100.0)
    }
}

/// The metrics of one baseline.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ParityReport {
    /// Report-schema revision.
    pub schema_version: u32,
    /// Number of cases in the baseline.
    pub cases: usize,
    /// Cases per class, every class listed.
    pub classes: BTreeMap<&'static str, usize>,
    /// Cases on which JVM, AOT and the bootstrap agree in every context.
    pub strict_parity: Ratio,
    /// Cases that differ only by an ADR-0030 allowed difference.
    pub declared_difference_rate: Ratio,
    /// Cases each run passes, by `engine/context`.
    pub contexts: BTreeMap<&'static str, Ratio>,
    /// Divergent cases per tracking issue or allowed difference.
    pub tracking: BTreeMap<String, usize>,
}

/// The report of the baseline `text`.
///
/// # Errors
///
/// The message of a malformed baseline row.
pub fn parity_report(text: &str) -> Result<ParityReport, String> {
    let rows = parse_baseline(text)?;
    let cases = rows.len();
    let count = |class: Class| rows.iter().filter(|row| row.class == class).count();
    let classes = CLASSES
        .into_iter()
        .map(|class| (class.name(), count(class)))
        .collect();
    let contexts = RUNS
        .iter()
        .enumerate()
        .map(|(index, run)| (*run, Ratio::new(passes(&rows, index), cases)))
        .collect();
    Ok(ParityReport {
        schema_version: PARITY_REPORT_SCHEMA_VERSION,
        cases,
        classes,
        strict_parity: Ratio::new(count(Class::Agree), cases),
        declared_difference_rate: Ratio::new(count(Class::AllowedDifference), cases),
        contexts,
        tracking: tracking_counts(&rows),
    })
}

/// The number of rows whose outcome in column `index` is `pass`.
fn passes(rows: &[BaselineRow], index: usize) -> usize {
    rows.iter()
        .filter(|row| row.outcomes[index] == "pass")
        .count()
}

/// The number of rows per cause tracking.
fn tracking_counts(rows: &[BaselineRow]) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for cause in rows.iter().filter_map(|row| row.cause.as_ref()) {
        *counts.entry(cause.tracking.clone()).or_insert(0) += 1;
    }
    counts
}

/// The report as readable text.
pub fn parity_report_text(report: &ParityReport) -> String {
    let mut text = format!(
        "Bootstrap × AOT × JVM parity\ncases: {}\nstrict parity: {}\ndeclared differences: {}\n",
        report.cases,
        report.strict_parity.text(),
        report.declared_difference_rate.text()
    );
    for (class, count) in &report.classes {
        text.push_str(&format!("class {class}: {count}\n"));
    }
    for (run, ratio) in &report.contexts {
        text.push_str(&format!("passes {run}: {}\n", ratio.text()));
    }
    for (tracking, count) in &report.tracking {
        text.push_str(&format!("tracking {tracking}: {count}\n"));
    }
    text
}

/// The report as CSV: one `kind,name,count,total,ratio` row per metric.
pub fn parity_report_csv(report: &ParityReport) -> String {
    let mut text = String::from("kind,name,count,total,ratio\n");
    let mut row = |kind: &str, name: &str, ratio: Ratio| {
        text.push_str(&format!(
            "{kind},{name},{},{},{:.4}\n",
            ratio.count, ratio.total, ratio.ratio
        ));
    };
    row("metric", "strict-parity", report.strict_parity);
    row(
        "metric",
        "declared-differences",
        report.declared_difference_rate,
    );
    for (class, count) in &report.classes {
        row("class", class, Ratio::new(*count, report.cases));
    }
    for (run, ratio) in &report.contexts {
        row("passes", run, *ratio);
    }
    for (tracking, count) in &report.tracking {
        row("tracking", tracking, Ratio::new(*count, report.cases));
    }
    text
}

/// Writes `parity-report.json`, `.txt` and `.csv` in `directory`.
///
/// # Errors
///
/// A message when the directory or a file cannot be written.
pub fn write_parity_report(directory: &Path, report: &ParityReport) -> Result<(), String> {
    fs::create_dir_all(directory)
        .map_err(|error| format!("cannot create {}: {error}", directory.display()))?;
    let json = serde_json::to_string_pretty(report)
        .map_err(|error| format!("cannot serialize the parity report: {error}"))?;
    let files = [
        ("parity-report.json", format!("{json}\n")),
        ("parity-report.txt", parity_report_text(report)),
        ("parity-report.csv", parity_report_csv(report)),
    ];
    for (name, text) in files {
        let path = directory.join(name);
        fs::write(&path, text)
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    }
    Ok(())
}
