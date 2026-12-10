//! Reader-eval `#=` is a security boundary: building or reading a source that
//! contains it fails with E0032, and the embedded form never runs.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Writes a source whose `#=` form would create `marker` if it were evaluated.
///
/// Returns the source path and the marker path inside a fresh directory.
fn write_source(name: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("cljn-reader-eval-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let marker = dir.join("reader-eval-ran.txt");
    let source = format!(
        "(ns app.main)\n(def x #=(spit {:?} \"ran\"))\n(println x)\n",
        marker.display().to_string()
    );
    let path = dir.join("main.clj");
    std::fs::write(&path, source).unwrap();
    (path, marker)
}

/// Asserts the E0032 diagnostic at `#=` (line 2, column 8) and no side effect.
fn assert_rejected(output: &Output, path: &Path, marker: &Path) {
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("E0032"), "{stderr}");
    assert!(
        stderr.contains(&format!("{}:2:8", path.display())),
        "{stderr}"
    );
    assert!(!marker.exists(), "o form de #= não pode ser avaliado");
}

#[test]
fn building_reader_eval_fails_without_running_the_form() {
    let (path, marker) = write_source("build");
    let program = path.with_file_name("app");
    let output = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(&path)
        .arg("-o")
        .arg(&program)
        .output()
        .unwrap();
    assert_rejected(&output, &path, &marker);
    assert!(!program.exists());
}

#[test]
fn reading_reader_eval_fails_without_running_the_form() {
    let (path, marker) = write_source("read");
    let output = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("read")
        .arg(&path)
        .output()
        .unwrap();
    assert_rejected(&output, &path, &marker);
}
