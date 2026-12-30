//! Execution engine and manifest model for the compiler conformance suite.
//!
//! A conformance case is a directory containing a strict `case.toml` manifest,
//! source files, and committed expectations. [`discover_cases`] validates that
//! schema, while [`verify`] copies each selected case to an isolated temporary
//! directory, invokes the native compiler, and compares process output and
//! filesystem effects with the fixture.
//!
//! Normal verification is deterministic and has no JVM or network dependency.
//! [`run_oracle`] is a separate maintainer operation for checking or refreshing
//! eligible expectations against the pinned Clojure/JVM implementation.
//!
//! This crate is split by responsibility: `manifest` (schema, discovery,
//! filtering), `execution` (process spawning and dispatch), `workspace`
//! (isolated directories, symlinks, snapshots), `comparison` (structural
//! source-form equality), `checksum` (fixture-integrity manifest),
//! `runs` (worker threads and per-engine classification), `engines` (the
//! bootstrap engine and its contexts, ADR-0030), `baseline`
//! (the Bootstrap × AOT × JVM divergence baseline), `report`
//! (versioned reports), `shard` (the slice of the suite one parallel
//! process runs), and `oracle` (the optional JVM check).
//! Submodules share crate-internal helpers freely; only the historical public
//! surface below is re-exported outside the crate.

mod reader_coverage;
mod runs;

pub use reader_coverage::{
    load_reader_coverage, reader_coverage_summary, CapabilityCoverage, ReaderCoverageReport,
    ScenarioCoverage,
};

mod baseline;
mod checksum;
mod comparison;
mod engines;
mod execution;
mod manifest;
mod normalize;
mod oracle;
mod report;
mod shard;
mod workspace;

pub use baseline::report::{
    parity_report, parity_report_csv, parity_report_text, write_parity_report, ParityReport, Ratio,
    PARITY_REPORT_SCHEMA_VERSION,
};
pub use baseline::{
    parity_baseline, BaselineMode, BaselineOptions, BaselineOutcome, BASELINE_FILE, CAUSES_FILE,
};
pub use checksum::{checksum_entries, update_checksums, verify_checksums};
pub use comparison::structurally_equal;
pub use engines::Phase;
pub use execution::{
    error_category, normalize_newlines, verify, CaseReport, ResultKind, Summary, VerifyOptions,
};
pub use manifest::{
    discover_cases, list_cases, parse_level, parse_status, Case, CaseClass, CaseManifest,
    CaseStatus, Context, Engine, EngineExpectation, Filters, Level, Oracle, RunConfig,
    SymlinkFixture, Target, ALLOWED_DIFFERENCES,
};
pub use normalize::{normalize_generated_names, Normalization};
pub use oracle::{run_oracle, OracleMode, OracleOptions};
pub use report::{
    blocking_case_lines, gc_stress_exemption_lines, human_summary, VerifyReport,
    REPORT_SCHEMA_VERSION,
};
pub use shard::Shard;

/// Maximum number of case workers accepted by [`verify`].
pub const MAX_JOBS: usize = 4;
/// Name of the fixture-integrity manifest stored at the suite root.
pub const CHECKSUM_FILE: &str = "checksums.sha256";

#[cfg(test)]
pub(crate) use checksum::*;
#[cfg(test)]
pub(crate) use execution::*;
#[cfg(test)]
pub(crate) use report::*;
#[cfg(test)]
pub(crate) use std::collections::{BTreeMap, HashSet};
#[cfg(test)]
pub(crate) use std::fs;
#[cfg(test)]
pub(crate) use std::path::{Path, PathBuf};
#[cfg(test)]
pub(crate) use std::process::Command;
#[cfg(test)]
pub(crate) use std::time::Duration;
#[cfg(test)]
pub(crate) use tempfile::TempDir;
#[cfg(test)]
pub(crate) use workspace::*;

#[cfg(test)]
#[path = "../tests/unit/lib/mod.rs"]
mod tests;
