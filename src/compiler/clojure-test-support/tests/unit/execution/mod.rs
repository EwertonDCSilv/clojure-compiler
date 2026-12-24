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
