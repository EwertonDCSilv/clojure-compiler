//! Diagnostics locate lines ended by LF, CR, or CRLF, as Clojure's
//! `LineNumberingPushbackReader` does.

use std::path::PathBuf;
use std::process::Command;

/// Writes `source` to a fresh directory and returns the file path.
fn write_source(name: &str, source: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cljn-diagnostic-lines-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("main.clj");
    std::fs::write(&path, source).unwrap();
    path
}

/// Reads `path` and returns the diagnostic output of the failed read.
fn read_failure(path: &PathBuf) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("read")
        .arg(path)
        .output()
        .unwrap();
    assert!(!output.status.success());
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn diagnostics_in_cr_only_and_crlf_sources_point_at_the_right_line() {
    for (name, newline) in [("cr", "\r"), ("crlf", "\r\n"), ("lf", "\n")] {
        let source = ["(ns app.main)", "; comentário", "(def x {:a})", ""].join(newline);
        let path = write_source(name, &source);
        let stderr = read_failure(&path);
        assert!(stderr.contains("E0006"), "{name}: {stderr}");
        assert!(
            stderr.contains(&format!("{}:3:8", path.display())),
            "{name}: {stderr}"
        );
        assert!(stderr.contains("3 | (def x {:a})\n"), "{name}: {stderr}");
    }
}
