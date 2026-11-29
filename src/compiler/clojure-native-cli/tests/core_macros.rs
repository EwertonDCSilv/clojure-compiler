//! Conditional, threading and `condp` macros, `declare` and variadic `comp` (#226).
//!
//! The expected output was produced by Clojure/JVM 1.12.5 from the same fixture.

use std::process::Command;

const PROGRAM: &str = include_str!("fixtures/core_macros/program.clj");
const EXPECTED: &str = include_str!("fixtures/core_macros/program.expected.txt");

#[test]
fn conditional_and_threading_macros_match_jvm_output_with_and_without_gc_stress() {
    let dir = std::env::temp_dir().join(format!("cljn-core-macros-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.clj"), PROGRAM).unwrap();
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
            EXPECTED,
            "stress={stress}"
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}
