//! Compiled-core sequence functions and the `seq?` primitive (#225).
//!
//! The expected output was produced by Clojure/JVM 1.12.5 from the same fixture.

use std::process::Command;

const PROGRAM: &str = include_str!("fixtures/core_seqs/program.clj");
const EXPECTED: &str = include_str!("fixtures/core_seqs/program.expected.txt");

#[test]
fn sequence_functions_match_jvm_output_with_and_without_gc_stress() {
    assert_sequence_output(PROGRAM, EXPECTED);
}

#[test]
fn take_nth_rejects_steps_without_forward_progress() {
    assert_sequence_output(
        r#"(doseq [step [0 -1 nil 1.5]]
             (try (take-nth step [1 2])
                  (catch Exception e (println (:kind (ex-data e))))))"#,
        ":invalid-input\n:invalid-input\n:invalid-input\n:invalid-input\n",
    );
}

/// Builds a sequence fixture and checks its output under both GC modes.
fn assert_sequence_output(program: &str, expected: &str) {
    let project = tempfile::tempdir().unwrap();
    let dir = project.path();
    std::fs::write(dir.join("main.clj"), program).unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(dir.join("main.clj"))
        .arg("-o")
        .arg(dir.join("app"))
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    for stress in ["0", "1"] {
        let run = Command::new(dir.join("app"))
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "stress={stress}: {}",
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(
            String::from_utf8(run.stdout).unwrap(),
            expected,
            "stress={stress}"
        );
    }
}
