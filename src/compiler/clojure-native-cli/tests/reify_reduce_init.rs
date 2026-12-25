//! Native-only contracts of `reify` (#462).
//!
//! The JVM-matched results are covered by the conformance case
//! `b.records_protocols.extend_object_map_reify`; these tests cover the build
//! diagnostic for an unsupported interface and the catchable error of reducing
//! a reified `IReduceInit` without an init value.

use std::path::PathBuf;
use std::process::{Command, Output};

/// Writes `source` to an isolated directory and builds it into `app`.
fn build(name: &str, source: &str) -> (PathBuf, Output) {
    let dir = std::env::temp_dir().join(format!("cljn-reify-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.clj"), source).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(dir.join("main.clj"))
        .arg("-o")
        .arg(dir.join("app"))
        .output()
        .unwrap();
    (dir, output)
}

#[test]
fn reify_of_another_interface_is_a_build_error_naming_it() {
    let (_, output) = build(
        "runnable",
        "(def r (reify java.lang.Runnable (run [_] 1)))\n",
    );
    assert!(!output.status.success(), "build unexpectedly succeeded");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains(
            "reify não suportado para java.lang.Runnable: só protocolos do programa ou \
             clojure.lang.IReduceInit"
        ),
        "{stderr}"
    );
    assert!(stderr.contains("main.clj:1:8"), "{stderr}");
}

#[test]
fn reducing_a_reified_reduce_init_without_init_throws() {
    let source = "(def r (reify clojure.lang.IReduceInit (reduce [_ f init] (f init 1))))\n\
                  (println (reduce + 1 r)\n         \
                  (try (reduce + r) (catch Exception e (:kind (ex-data e)))))\n";
    let (dir, output) = build("no-init", source);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let run = Command::new(dir.join("app")).output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        String::from_utf8(run.stdout).unwrap(),
        "2 :unsupported-host-call\n"
    );
}
