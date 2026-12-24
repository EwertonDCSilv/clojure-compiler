//! Unit tests for the engine and context fields of a manifest (#1187).

use crate::manifest::discover_cases;
use crate::{CaseStatus, Context, Engine};
use std::fs;
use std::path::Path;
use tempfile::TempDir;

/// A pending-free level-B build-run manifest followed by `extra` lines.
fn manifest(extra: &str) -> String {
    format!(
        "id = \"b.test.parity\"\nlevel = \"B\"\narea = \"semantics/test\"\n\
         status = \"active\"\nclass = \"spec\"\ntarget = \"build-run\"\n\
         oracle = \"equal\"\ntimeout_ms = 100\ngc_stress = false\n\
         reason = \"test\"\ntracking = \"test\"\n{extra}"
    )
}

/// Writes one case with `toml` and `files` (name, text), then discovers it.
fn discover(toml: &str, files: &[(&str, &str)]) -> Result<crate::Case, String> {
    let temp = TempDir::new().expect("temp");
    let directory = temp.path().join("level-b-semantics/test/parity");
    fs::create_dir_all(&directory).expect("case directory");
    fs::write(directory.join("case.toml"), toml).expect("manifest");
    fs::write(directory.join("input.clj"), "(prn 1)").expect("input");
    fs::write(directory.join("expected.stdout"), "1\n").expect("expected");
    for (name, text) in files {
        fs::write(directory.join(name), text).expect("extra file");
    }
    discover_cases(temp.path()).map(|mut cases| cases.remove(0))
}

/// The error of discovering a case with `toml`.
fn error(toml: &str) -> String {
    discover(toml, &[]).expect_err("invalid manifest")
}

#[test]
fn a_manifest_without_the_fields_is_aot_in_the_direct_context() {
    let case = discover(&manifest(""), &[]).expect("valid");
    assert_eq!(case.manifest.run_engines(), [Engine::Aot]);
    assert_eq!(case.manifest.run_contexts(), [Context::Direct]);
    assert_eq!(
        case.manifest.engine_status(Engine::Bootstrap),
        CaseStatus::Active
    );
    assert!(case
        .manifest
        .expected_stdout(Path::new("d"), Engine::Aot)
        .ends_with("expected.stdout"));
}

#[test]
fn engines_contexts_and_expectations_are_parsed() {
    let toml = manifest(
        "engines = [\"aot\", \"bootstrap\"]\ncontexts = [\"direct\", \"macro-body\"]\n\
         [expectations.bootstrap]\nstatus = \"xfail\"\nreason = \"no lazy seqs\"\n\
         tracking = \"#1198\"\n",
    );
    let case = discover(&toml, &[]).expect("valid");
    assert_eq!(
        case.manifest.run_engines(),
        [Engine::Aot, Engine::Bootstrap]
    );
    assert_eq!(
        case.manifest.run_contexts(),
        [Context::Direct, Context::MacroBody]
    );
    assert_eq!(case.manifest.engine_status(Engine::Aot), CaseStatus::Active);
    assert_eq!(
        case.manifest.engine_status(Engine::Bootstrap),
        CaseStatus::Xfail
    );
    assert_eq!(Engine::Bootstrap.name(), "bootstrap");
    assert_eq!(Context::BuildTime.name(), "build-time");
}

#[test]
fn a_declared_difference_uses_the_engine_expected_output() {
    let toml = manifest(
        "engines = [\"aot\", \"bootstrap\"]\n[expectations.bootstrap]\nstatus = \"active\"\n\
         reason = \"&env values are nil\"\ndifference = \"AD2\"\n",
    );
    let case = discover(&toml, &[("expected.bootstrap.stdout", "nil\n")]).expect("valid");
    assert!(case
        .manifest
        .expected_stdout(Path::new("d"), Engine::Bootstrap)
        .ends_with("expected.bootstrap.stdout"));
    let missing = discover(&toml, &[]).expect_err("missing output");
    assert!(
        missing.contains("requires expected.bootstrap.stdout"),
        "{missing}"
    );
}

#[test]
fn invalid_engine_and_context_declarations_are_rejected() {
    let cases = [
        ("engines = [\"aot\", \"aot\"]\n", "must not repeat"),
        ("engines = [\"jvm\"]\n", "unknown variant"),
        (
            "contexts = [\"macro-body\"]\n",
            "require the bootstrap engine",
        ),
        (
            "[expectations.bootstrap]\nstatus = \"active\"\n",
            "names an engine the case does not run",
        ),
        (
            "engines = [\"bootstrap\"]\n[expectations.bootstrap]\nstatus = \"xfail\"\n",
            "requires reason and tracking",
        ),
        (
            "engines = [\"bootstrap\"]\n[expectations.bootstrap]\nstatus = \"active\"\n\
             reason = \"r\"\ndifference = \"AD9\"\n",
            "allowed difference",
        ),
        (
            "engines = [\"bootstrap\"]\n[expectations.bootstrap]\nstatus = \"active\"\n\
             difference = \"AD1\"\n",
            "requires a reason",
        ),
    ];
    for (extra, message) in cases {
        let found = error(&manifest(extra));
        assert!(found.contains(message), "{extra}: {found}");
    }
    let reader = manifest("engines = [\"bootstrap\"]\n").replace("build-run", "reader");
    assert!(error(&reader).contains("valid only for build-run"));
}

#[test]
fn the_build_time_context_is_rejected_until_the_runner_executes_it() {
    let toml = manifest("engines = [\"bootstrap\"]\ncontexts = [\"build-time\"]\n");
    assert!(error(&toml).contains("build-time context"));
}
