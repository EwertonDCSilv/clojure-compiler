//! `java.io.StringWriter`, `File/createTempFile` and `Files/delete` (#970).
//!
//! The expected output was produced by Clojure/JVM 1.12.5 from the same
//! fixture; the program also runs under `CLJN_GC_STRESS=1`.

use std::process::Command;

#[test]
fn string_writers_and_temporary_files_follow_the_jvm() {
    let dir = std::env::temp_dir().join(format!("cljn-string-writer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("main.clj"),
        include_str!("fixtures/string_writer_temp_files/program.clj"),
    )
    .unwrap();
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
            include_str!("fixtures/string_writer_temp_files/expected.txt"),
            "stress={stress}"
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}
