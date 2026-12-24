//! The gate against new Bootstrap/AOT divergences (#1190): a measured
//! baseline compared with the committed one, case by case.
//!
//! ADR-0030 §5 requires that every case that agrees keeps agreeing. A case
//! that leaves `agree` is a new divergence; a case that reaches `agree` has
//! converged and must be promoted by regenerating the baseline. Any other
//! change (a new first blocker, a new or removed case) also needs the
//! regenerated baseline, so the committed file always states the measurement.

use super::table::{BaselineRow, Class};
use std::collections::BTreeMap;

/// How one case differs between the committed and the measured baseline.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ChangeKind {
    /// The case agreed and no longer does.
    NewDivergence,
    /// The case did not agree and now does: promote it.
    Converged,
    /// The case still diverges, with another outcome or cause.
    Changed,
    /// The case is new to the baseline.
    Added,
    /// The case left the baseline.
    Removed,
}

impl ChangeKind {
    /// The label that starts the change's report line.
    pub(crate) fn label(self) -> &'static str {
        match self {
            ChangeKind::NewDivergence => "NEW DIVERGENCE",
            ChangeKind::Converged => "CONVERGED",
            ChangeKind::Changed => "CHANGED",
            ChangeKind::Added => "ADDED",
            ChangeKind::Removed => "REMOVED",
        }
    }
}

/// The changes from `committed` to `measured`, ordered by case identifier.
pub(crate) fn compare(committed: &[BaselineRow], measured: &[BaselineRow]) -> Vec<String> {
    let before = by_id(committed);
    let after = by_id(measured);
    let mut ids = before.keys().chain(after.keys()).collect::<Vec<_>>();
    ids.sort();
    ids.dedup();
    ids.into_iter()
        .filter_map(|id| change(before.get(id).copied(), after.get(id).copied()))
        .collect()
}

/// The rows indexed by case identifier.
fn by_id(rows: &[BaselineRow]) -> BTreeMap<&str, &BaselineRow> {
    rows.iter().map(|row| (row.id.as_str(), row)).collect()
}

/// The report line of one case's change, or `None` when it did not change.
fn change(before: Option<&BaselineRow>, after: Option<&BaselineRow>) -> Option<String> {
    let (kind, id) = match (before, after) {
        (Some(old), Some(new)) if old == new => return None,
        (Some(old), Some(new)) => (kind_of(old.class, new.class), &new.id),
        (None, Some(new)) => (ChangeKind::Added, &new.id),
        (Some(old), None) => (ChangeKind::Removed, &old.id),
        (None, None) => return None,
    };
    let describe = |row: Option<&BaselineRow>| row.map_or_else(|| "-".to_string(), summary);
    Some(format!(
        "{} {id}: {} -> {}",
        kind.label(),
        describe(before),
        describe(after)
    ))
}

/// The kind of a change between two classes of the same case.
pub(crate) fn kind_of(before: Class, after: Class) -> ChangeKind {
    match (before == Class::Agree, after == Class::Agree) {
        (true, false) => ChangeKind::NewDivergence,
        (false, true) => ChangeKind::Converged,
        _ => ChangeKind::Changed,
    }
}

/// The class, outcomes and tracking of a row, on one line.
fn summary(row: &BaselineRow) -> String {
    let tracking = row.cause.as_ref().map_or(String::new(), |cause| {
        format!(" ({}: {})", cause.tracking, cause.pattern)
    });
    format!(
        "{} [{}]{tracking}",
        row.class.name(),
        row.outcomes.join(" ")
    )
}
