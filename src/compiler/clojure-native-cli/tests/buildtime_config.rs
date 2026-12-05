//! Build-time configuration read by user macros (#268).
//!
//! The `noisy` macro reads a JVM property and an environment variable while the
//! build expands, as `io.pedestal.internal/*suppress?*` does. The expected output was produced by Clojure/JVM 1.12.5
//! with the variable unset.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const LIB_CONFIG: &str = include_str!("fixtures/buildtime_config/lib/config.clj");
const MAIN: &str = include_str!("fixtures/buildtime_config/main.clj");
const EXPECTED: &str = include_str!("fixtures/buildtime_config/main.expected.txt");
const FLAG: &str = "CLJN_FIXTURE_QUIET_268";

/// Writes the library tree and `main` into an isolated project directory.
fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cljn-buildtime-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("lib")).unwrap();
    std::fs::write(dir.join("lib/config.clj"), LIB_CONFIG).unwrap();
    std::fs::write(dir.join("main.clj"), MAIN).unwrap();
    dir
}

/// Builds `main.clj` of `dir` into `dir/app` with `flag` as the build environment.
fn build(dir: &Path, flag: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_clojure-native"));
    command
        .arg("build")
        .arg(dir.join("main.clj"))
        .arg("-o")
        .arg(dir.join("app"));
    match flag {
        Some(value) => command.env(FLAG, value),
        None => command.env_remove(FLAG),
    };
    command.output().unwrap()
}

fn run(dir: &Path) -> String {
    let run = Command::new(dir.join("app")).output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    String::from_utf8(run.stdout).unwrap()
}

#[test]
fn macros_read_configuration_from_the_build_environment() {
    let dir = project("unset");
    let built = build(&dir, None);
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    assert_eq!(run(&dir), EXPECTED);
    std::fs::remove_dir_all(dir).unwrap();

    let dir = project("quiet");
    let built = build(&dir, Some("true"));
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    assert_eq!(
        run(&dir),
        ":done\n",
        "the macro expanded to nil at build time"
    );
    std::fs::remove_dir_all(dir).unwrap();
}
