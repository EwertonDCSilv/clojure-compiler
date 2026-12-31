//! Unit tests for the bootstrap engine and its contexts (#1188).

use super::*;
use crate::runs::classify;
use crate::{update_checksums, verify, Filters, ResultKind, VerifyOptions};
use tempfile::TempDir;

/// A level-B build-run manifest with `status`, followed by `extra` lines.
fn manifest(status: &str, extra: &str) -> String {
    format!(
        "id = \"b.test.engines\"\nlevel = \"B\"\narea = \"semantics/test\"\n\
         status = \"{status}\"\nclass = \"spec\"\ntarget = \"build-run\"\n\
         oracle = \"equal\"\ntimeout_ms = 5000\ngc_stress = false\n\
         reason = \"test\"\ntracking = \"test\"\n{extra}"
    )
}

/// Parses `toml` as the manifest of a discovered case.
fn parsed(toml: &str) -> CaseManifest {
    let suite = TempDir::new().expect("temp");
    write_case(suite.path(), toml, "1\n");
    discover_cases(suite.path())
        .expect("valid case")
        .remove(0)
        .manifest
}

/// Writes the case `toml` with an input and `expected` stdout under `root`.
fn write_case(root: &Path, toml: &str, expected: &str) {
    let directory = root.join("level-b-semantics/test/engines");
    fs::create_dir_all(&directory).expect("case directory");
    fs::write(directory.join("case.toml"), toml).expect("manifest");
    fs::write(directory.join("input.clj"), "(prn 1)\n").expect("input");
    fs::write(directory.join("expected.stdout"), expected).expect("expected");
}

#[test]
fn a_plain_case_runs_once_on_aot_in_the_direct_context() {
    let runs = planned_runs(&parsed(&manifest("active", "")));
    assert_eq!(
        runs,
        [EngineRun {
            engine: Engine::Aot,
            context: Context::Direct
        }]
    );
}

#[test]
fn the_bootstrap_engine_runs_every_context_and_aot_only_the_direct_one() {
    let toml = manifest(
        "active",
        "engines = [\"aot\", \"bootstrap\"]\ncontexts = [\"direct\", \"macro-body\"]\n",
    );
    let runs = planned_runs(&parsed(&toml))
        .into_iter()
        .map(|run| (run.engine.name(), run.context.name()))
        .collect::<Vec<_>>();
    assert_eq!(
        runs,
        [
            ("aot", "direct"),
            ("bootstrap", "direct"),
            ("bootstrap", "macro-body")
        ]
    );
}

#[test]
fn failure_phases_follow_the_runner_messages() {
    assert_eq!(
        failure_phase("build failed: x", Some("E0101")),
        Phase::Build
    );
    assert_eq!(
        failure_phase("build timed out", Some("timeout")),
        Phase::Build
    );
    assert_eq!(
        failure_phase("exit status mismatch: expected 0", None),
        Phase::Run
    );
    assert_eq!(
        failure_phase("program timed out", Some("timeout")),
        Phase::Run
    );
    assert_eq!(failure_phase("reader failed: x", None), Phase::Run);
    assert_eq!(
        failure_phase("stdout mismatch", Some("output-mismatch")),
        Phase::Compare
    );
    assert_eq!(failure_phase("reader mismatch", None), Phase::Compare);
    assert_eq!(
        failure_phase("build failed", Some("runner-error")),
        Phase::Setup
    );
    assert_eq!(
        failure_phase("missing x", Some("fixture-error")),
        Phase::Setup
    );
    assert_eq!(Phase::Compare.name(), "compare");
}

#[test]
fn the_macro_body_wrapper_prints_what_the_body_printed() {
    let source = macro_body_source("(prn 1)");
    assert_eq!(
        source,
        "(defmacro __cljn-parity-macro-body [] (with-out-str (do\n(prn 1)\n)))\n\
         (print (__cljn-parity-macro-body))\n"
    );
}

#[test]
fn a_trailing_comment_cannot_swallow_the_wrapper() {
    let source = macro_body_source("(prn 1) ; end");
    assert!(source.contains("; end\n)))"));
}

#[test]
fn classification_applies_the_engine_status() {
    let mismatch = || MatchResult::Mismatch("stdout mismatch".into(), None);
    let matched = || MatchResult::Match("ok".into());
    assert_eq!(
        classify(CaseStatus::Active, "r", matched()).0,
        ResultKind::Pass
    );
    assert_eq!(
        classify(CaseStatus::Active, "r", mismatch()).0,
        ResultKind::Fail
    );
    let (kind, message, _) = classify(CaseStatus::Xfail, "no lazy seqs", mismatch());
    assert_eq!(kind, ResultKind::ExpectedFailure);
    assert!(message.starts_with("no lazy seqs: "));
    assert_eq!(
        classify(CaseStatus::Xfail, "r", matched()).0,
        ResultKind::UnexpectedPass
    );
}

#[test]
fn an_engine_expectation_overrides_the_reason() {
    let toml = manifest(
        "active",
        "engines = [\"aot\", \"bootstrap\"]\n[expectations.bootstrap]\nstatus = \"xfail\"\n\
         reason = \"no lazy seqs\"\ntracking = \"#1198\"\n",
    );
    let manifest = parsed(&toml);
    assert_eq!(manifest.engine_reason(Engine::Bootstrap), "no lazy seqs");
    assert_eq!(manifest.engine_reason(Engine::Aot), "test");
}

/// Writes `source` to `path` as an executable script, used as a fake compiler.
#[cfg(unix)]
fn executable(path: &Path, source: &str) {
    use std::os::unix::fs::PermissionsExt;
    // Write through a child process, so no writable descriptor of the script
    // stays open in this process while other tests fork.
    let status = Command::new("sh")
        .args(["-c", "printf '%s' \"$1\" > \"$2\"", "sh"])
        .arg(source)
        .arg(path)
        .status()
        .expect("write fixture");
    assert!(status.success(), "write fixture failed: {status}");
    let mut permissions = fs::metadata(path).expect("metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).expect("executable permissions");
}

/// A fake compiler: `run` prints `1`; `build` of the macro-body wrapper
/// writes a program that prints `2`; any other build prints `1`.
#[cfg(unix)]
const FAKE_COMPILER: &str = r#"#!/bin/sh
command="$1"
input="$2"
if [ "$command" = run ]; then
  printf '1\n'
  exit 0
fi
shift 2
while [ "$#" -gt 0 ]; do
  if [ "$1" = -o ]; then output="$2"; break; fi
  shift
done
case "$input" in
  *macro_body.clj) grep -q 'with-out-str' "$input" || exit 3; value=2 ;;
  *) value=1 ;;
esac
printf '#!/bin/sh\nprintf "%s\\n"\n' "$value" > "$output"
chmod +x "$output"
"#;

#[cfg(unix)]
#[test]
fn verify_reports_each_engine_and_context_with_its_phase() {
    let temp = TempDir::new().expect("temp");
    let root = temp.path().join("suite");
    let toml = manifest(
        "active",
        "engines = [\"aot\", \"bootstrap\"]\ncontexts = [\"direct\", \"macro-body\"]\n",
    );
    write_case(&root, &toml, "1\n");
    update_checksums(&root).expect("checksums");
    let compiler = temp.path().join("fake-compiler");
    executable(&compiler, FAKE_COMPILER);
    let report = verify(&VerifyOptions {
        root,
        compiler,
        report_directory: temp.path().join("reports"),
        jobs: 1,
        filters: Filters::default(),
        ir_optimization: None,
        ir_experiment: None,
        ir_pipeline: None,
    })
    .expect("verify");
    let runs = report
        .cases
        .iter()
        .map(|case| (case.engine, case.context, case.result, case.phase))
        .collect::<Vec<_>>();
    assert_eq!(
        runs,
        [
            ("aot", "direct", ResultKind::Pass, None),
            ("bootstrap", "direct", ResultKind::Pass, None),
            (
                "bootstrap",
                "macro-body",
                ResultKind::Fail,
                Some(Phase::Compare)
            ),
        ]
    );
    assert_eq!(report.summary.total, 3);
    assert!(!report.success);
}

#[cfg(unix)]
#[test]
fn a_bootstrap_xfail_does_not_change_the_aot_status() {
    let temp = TempDir::new().expect("temp");
    let root = temp.path().join("suite");
    let toml = manifest(
        "active",
        "engines = [\"aot\", \"bootstrap\"]\ncontexts = [\"macro-body\"]\n\
         [expectations.bootstrap]\nstatus = \"xfail\"\nreason = \"prints 2\"\n\
         tracking = \"#1188\"\n",
    );
    write_case(&root, &toml, "1\n");
    update_checksums(&root).expect("checksums");
    let compiler = temp.path().join("fake-compiler");
    executable(&compiler, FAKE_COMPILER);
    let report = verify(&VerifyOptions {
        root,
        compiler,
        report_directory: temp.path().join("reports"),
        jobs: 1,
        filters: Filters::default(),
        ir_optimization: None,
        ir_experiment: None,
        ir_pipeline: None,
    })
    .expect("verify");
    let results = report
        .cases
        .iter()
        .map(|case| (case.engine, case.status, case.result))
        .collect::<Vec<_>>();
    assert_eq!(
        results,
        [
            ("aot", CaseStatus::Active, ResultKind::Pass),
            ("bootstrap", CaseStatus::Xfail, ResultKind::ExpectedFailure),
        ]
    );
    assert!(report.success);
}

#[test]
fn the_interpreter_command_survives_the_work_directory_change() {
    let suite = TempDir::new().expect("temp");
    write_case(suite.path(), &manifest("active", ""), "1\n");
    let case = discover_cases(suite.path()).expect("valid case").remove(0);
    let command = interpreted(&case, Path::new("target/release/clojure-native"));
    assert!(Path::new(command.get_program()).is_absolute());
    let args = command.get_args().collect::<Vec<_>>();
    assert_eq!(args[0], "run");
    assert!(Path::new(args[1]).is_absolute());
}
