//! Build-time `slurp` and `clojure.java.io/resource` (#1228).
//!
//! A helper that a macro calls while it expands reads a resource of the
//! declared `--resource-path` roots, as cljfmt's `read-resource` does. The
//! expected output was generated with Clojure/JVM 1.12.5, with `src` and `res`
//! on the classpath.

use std::path::Path;
use std::process::Command;

/// The fixture project: `src` holds the namespaces, `res` the resources.
fn fixture() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/buildtime_resources"
    ))
}

#[test]
fn macros_read_resources_at_build_time() {
    let project = tempfile::tempdir().unwrap();
    let output = project.path().join("app");
    let build = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(fixture().join("src/app/main.clj"))
        .arg("--source-path")
        .arg(fixture().join("src"))
        .arg("--resource-path")
        .arg(fixture().join("res"))
        .arg("-o")
        .arg(&output)
        .output()
        .unwrap();
    assert!(build.status.success(), "{build:?}");
    let expected = std::fs::read_to_string(fixture().join("expected.txt")).unwrap();
    for stress in ["0", "1"] {
        let run = Command::new(&output)
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert!(run.status.success(), "{run:?}");
        assert_eq!(String::from_utf8(run.stdout).unwrap(), expected);
    }
}

#[test]
fn a_missing_resource_root_file_fails_the_expansion() {
    let project = tempfile::tempdir().unwrap();
    let source = project.path().join("main.clj");
    std::fs::write(
        &source,
        "(defmacro text [] (slurp \"no-such-file.txt\")) (println (text))",
    )
    .unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(&source)
        .arg("-o")
        .arg(project.path().join("app"))
        .current_dir(project.path())
        .output()
        .unwrap();
    assert!(!build.status.success());
    let stderr = String::from_utf8(build.stderr).unwrap();
    assert!(stderr.contains("E0130"), "{stderr}");
    assert!(stderr.contains("no-such-file.txt"), "{stderr}");
}
