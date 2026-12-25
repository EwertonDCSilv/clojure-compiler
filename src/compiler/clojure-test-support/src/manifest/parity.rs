//! Engines, contexts and per-engine expectations of a case (#1187, ADR-0030).
//!
//! A `case.toml` may list the native engines that run it and the contexts it
//! is evaluated in:
//!
//! ```toml
//! engines = ["aot", "bootstrap"]
//! contexts = ["direct", "macro-body"]
//!
//! [expectations.bootstrap]
//! status = "xfail"
//! reason = "the interpreter has no lazy sequences"
//! tracking = "https://github.com/EwertonDCSilv/clojure-compiler/issues/1198"
//! ```
//!
//! A manifest without these fields is the AOT engine in the direct context,
//! as before. An engine without an `[expectations.<engine>]` table inherits
//! the case's own `status`. An expectation that declares an ADR-0030 allowed
//! difference (`difference = "AD2"`) compares with `expected.<engine>.stdout`
//! instead of `expected.stdout`.

use super::{CaseManifest, CaseStatus, Target};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// A native engine that runs a case.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Engine {
    /// `clojure-native build`, then the generated executable.
    Aot,
    /// The bootstrap interpreter: `clojure-native run`, or a macro body.
    Bootstrap,
}

impl Engine {
    /// The engine's spelling in manifests, reports and file names.
    pub fn name(self) -> &'static str {
        match self {
            Engine::Aot => "aot",
            Engine::Bootstrap => "bootstrap",
        }
    }
}

/// Where a case's program is evaluated.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Context {
    /// The program runs as written.
    Direct,
    /// The program's forms are evaluated inside a macro body while it builds.
    MacroBody,
    /// Top-level effects while a namespace loads.
    BuildTime,
}

impl Context {
    /// The context's spelling in manifests and reports.
    pub fn name(self) -> &'static str {
        match self {
            Context::Direct => "direct",
            Context::MacroBody => "macro-body",
            Context::BuildTime => "build-time",
        }
    }
}

/// The ADR-0030 allowed differences a per-engine expectation may cite.
pub const ALLOWED_DIFFERENCES: [&str; 8] = ["AD1", "AD2", "AD3", "AD4", "AD5", "AD6", "AD7", "AD8"];

/// The expectation of one engine, overriding the case's own status.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EngineExpectation {
    /// Lifecycle state of the case on this engine.
    pub status: CaseStatus,
    /// Why the engine fails, or why its output differs; required unless active.
    #[serde(default)]
    pub reason: String,
    /// The issue or ADR that tracks a non-active state.
    #[serde(default)]
    pub tracking: String,
    /// An ADR-0030 allowed difference; the engine then has its own expected
    /// output, `expected.<engine>.stdout`.
    #[serde(default)]
    pub difference: Option<String>,
}

impl CaseManifest {
    /// The engines that run this case, `[aot]` by default.
    pub fn run_engines(&self) -> Vec<Engine> {
        match self.engines.as_slice() {
            [] => vec![Engine::Aot],
            engines => engines.to_vec(),
        }
    }

    /// The contexts this case is evaluated in, `[direct]` by default.
    pub fn run_contexts(&self) -> Vec<Context> {
        match self.contexts.as_slice() {
            [] => vec![Context::Direct],
            contexts => contexts.to_vec(),
        }
    }

    /// The status of this case on `engine`: its expectation's, else the case's.
    pub fn engine_status(&self, engine: Engine) -> CaseStatus {
        self.expectations
            .get(&engine)
            .map_or(self.status, |expectation| expectation.status)
    }

    /// The reason of this case on `engine`: its expectation's, when it has
    /// one, else the case's.
    pub fn engine_reason(&self, engine: Engine) -> &str {
        match self.expectations.get(&engine) {
            Some(expectation) if !expectation.reason.is_empty() => &expectation.reason,
            _ => &self.reason,
        }
    }

    /// The expected standard output of `engine` in case directory `directory`:
    /// `expected.<engine>.stdout` for a declared difference, else `expected.stdout`.
    pub fn expected_stdout(&self, directory: &Path, engine: Engine) -> PathBuf {
        let own = self
            .expectations
            .get(&engine)
            .is_some_and(|expectation| expectation.difference.is_some());
        match own {
            true => directory.join(format!("expected.{}.stdout", engine.name())),
            false => directory.join("expected.stdout"),
        }
    }
}

/// Checks the engine and context rules of `manifest` in `directory`.
///
/// # Errors
///
/// Returns the first violated rule: a repeated engine or context, a non-direct
/// context without the bootstrap engine, the build-time context, which the
/// runner does not execute yet, engines or contexts on a target other than
/// build-run, an expectation for an engine the case does not run, a
/// non-active expectation without reason and tracking, an unknown allowed
/// difference, or a declared difference without its expected output.
pub(crate) fn validate(manifest: &CaseManifest, directory: &Path) -> Result<(), String> {
    let engines = manifest.run_engines();
    let contexts = manifest.run_contexts();
    if has_repeats(&engines) || has_repeats(&contexts) {
        return Err("engines and contexts must not repeat an entry".into());
    }
    let declared = !manifest.engines.is_empty() || !manifest.contexts.is_empty();
    if declared && manifest.target != Target::BuildRun {
        return Err("engines and contexts are valid only for build-run cases".into());
    }
    if contexts.iter().any(|context| *context != Context::Direct)
        && !engines.contains(&Engine::Bootstrap)
    {
        return Err("macro-body and build-time contexts require the bootstrap engine".into());
    }
    if contexts.contains(&Context::BuildTime) {
        return Err("the runner does not execute the build-time context yet".into());
    }
    for (engine, expectation) in &manifest.expectations {
        validate_expectation(*engine, expectation, &engines, directory)?;
    }
    Ok(())
}

/// Checks one `[expectations.<engine>]` table.
fn validate_expectation(
    engine: Engine,
    expectation: &EngineExpectation,
    engines: &[Engine],
    directory: &Path,
) -> Result<(), String> {
    let name = engine.name();
    if !engines.contains(&engine) {
        return Err(format!(
            "expectations.{name} names an engine the case does not run"
        ));
    }
    let explained =
        !expectation.reason.trim().is_empty() && !expectation.tracking.trim().is_empty();
    if expectation.status != CaseStatus::Active && !explained {
        return Err(format!(
            "expectations.{name} requires reason and tracking unless active"
        ));
    }
    let Some(difference) = &expectation.difference else {
        return Ok(());
    };
    if !ALLOWED_DIFFERENCES.contains(&difference.as_str()) {
        return Err(format!(
            "expectations.{name}.difference must be an ADR-0030 allowed difference (AD1-AD8)"
        ));
    }
    if expectation.reason.trim().is_empty() {
        return Err(format!("expectations.{name}.difference requires a reason"));
    }
    if !directory.join(format!("expected.{name}.stdout")).is_file() {
        return Err(format!(
            "expectations.{name}.difference requires expected.{name}.stdout"
        ));
    }
    Ok(())
}

/// Whether `items` holds an entry twice.
fn has_repeats<T: Ord + Copy>(items: &[T]) -> bool {
    let mut sorted = items.to_vec();
    sorted.sort();
    sorted.windows(2).any(|pair| pair[0] == pair[1])
}

#[cfg(test)]
#[path = "../../tests/unit/parity/mod.rs"]
mod tests;
