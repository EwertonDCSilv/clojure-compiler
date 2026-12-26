//! Oracle transport and filesystem failures are checked without a real JVM.

use super::*;

/// Build a disposable build/run oracle fixture with a deterministic launcher.
fn fixture(body: &str) -> (TempDir, OracleOptions) {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("suite");
    create_case(
        &root,
        "run",
        "active",
        "build-run",
        "; fixture\n",
        Some("expected.stdout"),
        "1\n",
    );
    let helper = root.join("oracle/runner.clj");
    write(&helper, "; fixture\n");
    let java = temp.path().join("java");
    executable(
        &java,
        &format!(
            "#!/bin/sh\ncase \"$*\" in *clojure-version*) printf '1.12.5'; exit 0;; esac\n{body}\n"
        ),
    );
    let options = OracleOptions {
        mode: OracleMode::Check,
        report_directory: temp.path().join("reports"),
        classpath: "fixture".into(),
        java,
        helper,
        root,
        filters: Filters::default(),
    };
    (temp, options)
}

/// Binary stdin/output and nested filesystem snapshots survive oracle isolation.
#[test]
fn oracle_preserves_binary_streams_nested_files_and_symlinks() {
    let (_temp, options) = fixture("cat");
    let case = options.root.join("level-a-syntax/literals/run");
    write(
        &case.join("case.toml"),
        &(manifest_with_id("a.test.run", "active", "build-run") + "[run]\nstdin = \"stdin.bin\"\n"),
    );
    fs::remove_file(case.join("expected.stdout")).unwrap();
    fs::write(case.join("stdin.bin"), [0, 255, 10]).unwrap();
    fs::write(case.join("expected.stdout.bin"), [0, 255, 10]).unwrap();
    for directory in ["work.before", "work.after"] {
        write(&case.join(directory).join("nested/seed"), "seed\n");
        std::os::unix::fs::symlink("nested/seed", case.join(directory).join("link")).unwrap();
    }
    update_checksums(&options.root).unwrap();
    let report = run_oracle(&options).unwrap();
    assert!(report.success, "{report:?}");
    assert_eq!(report.summary.passed, 1);
    assert!(options
        .report_directory
        .join("oracle-report.json")
        .is_file());
}

/// Process, stderr and filesystem failures produce distinct case diagnostics.
#[test]
fn oracle_reports_transport_and_snapshot_failures() {
    for (body, expected) in [
        ("exit 7", "JVM oracle failed"),
        ("echo noise >&2; echo 1", "JVM oracle stderr mismatch"),
        ("touch unexpected; echo 1", "JVM oracle filesystem mismatch"),
    ] {
        let (_temp, options) = fixture(body);
        let case = options.root.join("level-a-syntax/literals/run");
        fs::create_dir(case.join("work.after")).unwrap();
        update_checksums(&options.root).unwrap();
        let report = run_oracle(&options).unwrap();
        assert!(!report.success);
        assert_eq!(report.summary.failed, 1);
        assert!(report.cases[0].message.contains(expected), "{report:?}");
    }
}

/// Expected JVM differences remain tracked and cannot rewrite native expectations.
#[test]
fn oracle_expected_differences_are_never_blessed() {
    let (_temp, mut options) = fixture("echo 2");
    let case = options.root.join("level-a-syntax/literals/run");
    let manifest = manifest_with_id("a.test.run", "xfail", "build-run")
        .replace("oracle = \"equal\"", "oracle = \"expected-diff\"");
    write(&case.join("case.toml"), &manifest);
    update_checksums(&options.root).unwrap();
    let checked = run_oracle(&options).unwrap();
    assert!(checked.success, "{checked:?}");
    assert_eq!(checked.summary.expected_failures, 1);
    options.mode = OracleMode::Bless;
    let blessed = run_oracle(&options).unwrap();
    assert_eq!(blessed.cases[0].result, ResultKind::Pending);
    assert_eq!(
        fs::read_to_string(case.join("expected.stdout")).unwrap(),
        "1\n"
    );
}

/// Missing setup and unusable report destinations fail before replacing data.
#[test]
fn oracle_rejects_missing_configuration_and_unusable_report_paths() {
    let (_temp, mut options) = fixture("echo 1");
    options.classpath.clear();
    assert!(run_oracle(&options)
        .unwrap_err()
        .contains("classpath is required"));
    options.classpath = "fixture".into();
    fs::remove_file(&options.helper).unwrap();
    assert!(run_oracle(&options)
        .unwrap_err()
        .contains("oracle helper does not exist"));
    write(&options.helper, "; fixture\n");
    update_checksums(&options.root).unwrap();
    fs::write(&options.report_directory, "occupied").unwrap();
    assert!(run_oracle(&options)
        .unwrap_err()
        .contains("cannot create report directory"));
}

/// Malformed fixture directories must fail instead of silently skipping snapshots.
#[test]
fn workspace_rejects_file_destinations_and_missing_snapshot_roots() {
    let (temp, options) = fixture("echo 1");
    let case = discover_cases(&options.root).unwrap().remove(0);
    let destination = temp.path().join("work");
    write(&case.directory.join("work.before"), "file");
    assert!(prepare_work_directory(&case, &destination)
        .unwrap_err()
        .contains("work.before must be a directory"));
    write(&case.directory.join("work.after"), "file");
    assert!(compare_work_directory(&case, &destination)
        .unwrap_err()
        .contains("work.after must be a directory"));
    assert!(snapshot_directory(&temp.path().join("missing"))
        .unwrap_err()
        .contains("cannot read"));
    assert!(
        copy_directory_contents(&case.directory.join("work.before"), &destination)
            .unwrap_err()
            .contains("cannot read")
    );
}

/// Snapshot mismatch diagnostics name expected paths; failed copies stay errors.
#[test]
fn workspace_reports_nested_copy_failures_and_escaped_snapshots() {
    let (temp, options) = fixture("echo 1");
    let case = discover_cases(&options.root).unwrap().remove(0);
    let actual = temp.path().join("actual");
    fs::create_dir(&actual).unwrap();
    write(&case.directory.join("work.after/expected"), "data");
    assert!(compare_work_directory(&case, &actual)
        .unwrap_err()
        .contains("expected"));
    let blocked = temp.path().join("blocked");
    write(&blocked, "preserve");
    let source = temp.path().join("source");
    write(&source.join("child/file"), "data");
    assert!(copy_directory_contents(&source, &blocked)
        .unwrap_err()
        .contains("cannot create"));
    fs::remove_dir_all(source.join("child")).unwrap();
    write(&source.join("file"), "data");
    assert!(copy_directory_contents(&source, &blocked)
        .unwrap_err()
        .contains("cannot copy"));
    let mut snapshot = BTreeMap::new();
    assert!(collect_snapshot(&blocked, &source, &mut snapshot)
        .unwrap_err()
        .contains("escaped"));
    assert_eq!(fs::read_to_string(blocked).unwrap(), "preserve");
}

/// Report write failures identify the failed format and preserve occupied paths.
#[test]
fn report_io_errors_distinguish_json_and_summary_destinations() {
    for (suffix, expected) in [
        ("json", "cannot write JSON report"),
        ("txt", "cannot write text report"),
    ] {
        let temp = TempDir::new().unwrap();
        let destination = if suffix == "json" {
            "report.json"
        } else {
            "report-summary.txt"
        };
        fs::create_dir(temp.path().join(destination)).unwrap();
        let report = VerifyReport {
            schema_version: 1,
            checksum: "fixture".into(),
            success: true,
            summary: Summary::default(),
            cases: vec![],
        };
        assert!(write_report(temp.path(), "report", &report)
            .unwrap_err()
            .contains(expected));
        assert!(temp.path().join(destination).is_dir());
    }
}

/// A vanished JVM difference is blocking, while a genuine mismatch stays a fail.
#[test]
fn oracle_distinguishes_mismatches_from_unexpected_passes() {
    for (body, oracle, expected) in [
        ("echo 2", "equal", ResultKind::Fail),
        ("echo 1", "expected-diff", ResultKind::UnexpectedPass),
    ] {
        let (_temp, options) = fixture(body);
        let case = options.root.join("level-a-syntax/literals/run");
        let manifest = manifest_with_id("a.test.run", "active", "build-run")
            .replace("oracle = \"equal\"", &format!("oracle = \"{oracle}\""));
        write(&case.join("case.toml"), &manifest);
        update_checksums(&options.root).unwrap();
        let report = run_oracle(&options).unwrap();
        assert!(!report.success, "{report:?}");
        assert_eq!(report.cases[0].result, expected);
    }
}

#[test]
fn oracle_reports_launcher_failures_before_running_cases() {
    let (_temp, options) = fixture("echo 1");
    executable(
        &options.java,
        "#!/bin/sh\necho launcher-failed >&2\nexit 7\n",
    );
    let error = run_oracle(&options).unwrap_err();
    assert!(
        error.contains("cannot start the Clojure/JVM oracle"),
        "{error}"
    );
    assert!(error.contains("launcher-failed"));
}

/// Conflicting fixture destinations must not replace existing files or links.
#[test]
fn workspace_preserves_files_when_directory_or_symlink_creation_fails() {
    let (temp, options) = fixture("echo 1");
    let case = discover_cases(&options.root).unwrap().remove(0);
    let blocked = temp.path().join("occupied");
    write(&blocked, "preserve");
    assert!(prepare_work_directory(&case, &blocked)
        .unwrap_err()
        .contains("cannot create"));
    let symlink = SymlinkFixture {
        path: "occupied/link".into(),
        target: "target".into(),
    };
    assert!(create_fixture_symlink(temp.path(), &symlink)
        .unwrap_err()
        .contains("cannot create symlink parent"));
    assert!(create_symlink(Path::new("target"), &blocked)
        .unwrap_err()
        .contains("cannot create symlink"));
    assert_eq!(fs::read_to_string(blocked).unwrap(), "preserve");
}

/// Worker bounds and missing executables fail before any fixture process starts.
#[test]
fn verification_rejects_invalid_worker_counts_and_missing_compilers() {
    let (temp, oracle) = fixture("echo 1");
    let mut options = VerifyOptions {
        root: oracle.root,
        compiler: oracle.java,
        report_directory: temp.path().join("reports"),
        jobs: 0,
        filters: Filters::default(),
        ir_optimization: None,
        ir_experiment: None,
    };
    for jobs in [0, MAX_JOBS + 1] {
        options.jobs = jobs;
        assert!(verify(&options)
            .unwrap_err()
            .contains("jobs must be between"));
    }
    options.jobs = 1;
    options.compiler = temp.path().join("missing");
    assert!(verify(&options)
        .unwrap_err()
        .contains("compiler executable does not exist"));
}

#[test]
fn oracle_timeout_is_a_blocking_case_failure() {
    let (_temp, options) = fixture("exec sleep 1");
    update_checksums(&options.root).unwrap();
    let report = run_oracle(&options).unwrap();
    assert!(!report.success);
    assert_eq!(report.cases[0].result, ResultKind::Fail);
    assert_eq!(report.cases[0].error_category.as_deref(), Some("timeout"));
    assert_eq!(report.cases[0].message, "JVM oracle timed out");
}

#[test]
fn text_oracle_streams_reject_invalid_utf8_in_either_direction() {
    let (_temp, options) = fixture("echo 1");
    let case = discover_cases(&options.root).unwrap().remove(0);
    fs::write(case.directory.join("expected.stdout"), [255]).unwrap();
    let error = crate::oracle::oracle_result(OracleMode::Check, &case, b"1\n").unwrap_err();
    assert!(error.contains("expected stdout is not UTF-8"));
    write(&case.directory.join("expected.stdout"), "1\n");
    let error = crate::oracle::oracle_result(OracleMode::Check, &case, &[255]).unwrap_err();
    assert!(error.contains("JVM stdout is not UTF-8"));
}

/// A build-error oracle fixture whose native diagnostic is `code` and whose
/// fake JVM prints `verdict`, the `reject` mode's single output line.
fn rejection_fixture(code: &str, verdict: &str) -> (TempDir, OracleOptions) {
    let (temp, options) = fixture(&format!(
        "case \"$*\" in *' reject '*) echo '{verdict}';; *) echo unexpected-mode;; esac"
    ));
    let case = options.root.join("level-a-syntax/literals/run");
    write(
        &case.join("case.toml"),
        &manifest_with_id("a.test.run", "active", "build-error"),
    );
    fs::remove_file(case.join("expected.stdout")).unwrap();
    write(
        &case.join("expected.stderr"),
        &format!("{code}\nmensagem\ninput.clj:1:1\n"),
    );
    update_checksums(&options.root).unwrap();
    (temp, options)
}

/// A build-error case with `oracle = equal` passes only when the JVM rejects
/// the input in the phase that matches the native diagnostic (#88).
#[test]
fn oracle_requires_the_jvm_to_reject_build_errors_in_the_same_phase() {
    for (code, verdict, passes) in [
        ("E0044", "rejected read-source", true),
        ("E0101", "rejected compile", true),
        ("E0044", "rejected compile", false),
        ("E0101", "rejected read-source", false),
        ("E0044", "rejected execution", false),
        ("E0044", "accepted", false),
    ] {
        let (_temp, options) = rejection_fixture(code, verdict);
        let report = run_oracle(&options).unwrap();
        assert_eq!(report.success, passes, "{code} {verdict}: {report:?}");
        assert_eq!(report.summary.passed, usize::from(passes));
        if !passes {
            assert!(report.cases[0].message.contains(verdict), "{report:?}");
        }
    }
}

/// Blessing never rewrites a build-error case; it only checks the rejection.
#[test]
fn oracle_bless_checks_build_errors_without_writing() {
    let (_temp, mut options) = rejection_fixture("E0044", "rejected read-source");
    options.mode = OracleMode::Bless;
    let report = run_oracle(&options).unwrap();
    assert!(report.success, "{report:?}");
    let stderr = options
        .root
        .join("level-a-syntax/literals/run/expected.stderr");
    assert!(fs::read_to_string(stderr).unwrap().starts_with("E0044\n"));
}

#[test]
fn oracle_pins_english_us_locale_when_checking_and_blessing() {
    for mode in [OracleMode::Check, OracleMode::Bless] {
        let (_temp, mut options) =
            fixture("test \"$1\" = -Duser.language=en && test \"$2\" = -Duser.country=US || exit 7; printf '1\\n'");
        options.mode = mode;
        update_checksums(&options.root).unwrap();
        let report = run_oracle(&options).unwrap();
        assert!(report.success, "{report:?}");
        assert_eq!(report.summary.passed, 1);
    }
}
