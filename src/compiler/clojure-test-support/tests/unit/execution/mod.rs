//! Unit tests for execution.rs.

use super::*;

#[test]
fn a_program_that_ignores_its_stdin_is_not_a_runner_error() {
    // More bytes than a pipe buffers, so the write outlives the program.
    let stdin = vec![b'x'; 4 << 20];
    let mut command = Command::new("sh");
    command.args(["-c", "exit 0"]);
    let output = run_process_with_stdin(&mut command, Duration::from_secs(10), Some(&stdin))
        .expect("the program ran");
    assert!(output.status.success());
    assert!(!output.timed_out);
}

#[test]
fn a_program_receives_its_whole_stdin() {
    let mut command = Command::new("wc");
    command.arg("-c");
    let output = run_process_with_stdin(&mut command, Duration::from_secs(10), Some(b"abc"))
        .expect("the program ran");
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "3");
}

/// A minimal build-run manifest with the GC keys `gc`.
fn build_run_manifest(gc: &str) -> CaseManifest {
    toml::from_str(&format!(
        "id = \"c.test.gc\"\nlevel = \"C\"\narea = \"stdlib/test\"\nstatus = \"active\"\n\
         class = \"spec\"\ntarget = \"build-run\"\noracle = \"equal\"\ntimeout_ms = 100\n\
         {gc}reason = \"test\"\ntracking = \"test\"\n"
    ))
    .expect("valid manifest")
}

/// What a case process sees of `CLJN_GC_STRESS` when the runner's own
/// environment sets it to 1.
fn inherited_gc_stress(gc: &str) -> String {
    let mut run = Command::new("sh");
    run.args(["-c", "printf %s \"${CLJN_GC_STRESS-unset}\""])
        .env(GC_STRESS, "1");
    apply_gc_stress(&mut run, &build_run_manifest(gc));
    let output = run.output().expect("the shell ran");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn an_exempt_case_drops_the_inherited_gc_stress() {
    // #1479: a matrix that exports CLJN_GC_STRESS reaches every case except
    // the exempt ones.
    assert_eq!(
        inherited_gc_stress("gc_stress = false\ngc_stress_exempt = true\n"),
        "unset"
    );
    assert_eq!(inherited_gc_stress("gc_stress = false\n"), "1");
    assert_eq!(inherited_gc_stress("gc_stress = true\n"), "1");
}

#[test]
fn a_stress_case_turns_the_gc_stress_on() {
    let mut run = Command::new("sh");
    run.args(["-c", "printf %s \"${CLJN_GC_STRESS-unset}\""])
        .env_remove(GC_STRESS);
    apply_gc_stress(&mut run, &build_run_manifest("gc_stress = true\n"));
    let output = run.output().expect("the shell ran");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "1");
}
