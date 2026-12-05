//! Java interop through the closed host-class registry (ADR-0021, #323).
//!
//! The JVM-matched member results are covered by the conformance case
//! `e.java_interop.string_members`; these tests cover the native-only contracts:
//! E0140/E0141 build diagnostics and the catchable `:unsupported-host-call` error.

use std::path::PathBuf;
use std::process::{Command, Output};

/// Writes `source` to an isolated directory and builds it into `app`.
fn build(name: &str, source: &str) -> (PathBuf, Output) {
    let dir = std::env::temp_dir().join(format!("cljn-host-{name}-{}", std::process::id()));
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

/// The build's stderr, which must report a failure.
fn build_error(name: &str, source: &str) -> String {
    let (_, output) = build(name, source);
    assert!(!output.status.success(), "build unexpectedly succeeded");
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn an_unregistered_class_is_e0140_with_its_span() {
    let stderr = build_error("class", "(defn f [] (StringBuffer.))\n(f)\n");
    assert!(
        stderr.contains("error[E0140]: classe do host não suportada: StringBuffer"),
        "{stderr}"
    );
    assert!(stderr.contains("main.clj:1:12"), "{stderr}");
    let stderr = build_error("static", "(println (Math/floorDiv 7 2))\n");
    assert!(
        stderr.contains("error[E0140]: classe do host não suportada: Math"),
        "{stderr}"
    );
}

#[test]
fn an_unregistered_member_is_e0141() {
    let stderr = build_error("member", "(defn f [s] (.reverse s))\n(f \"a\")\n");
    assert!(
        stderr.contains("error[E0141]: membro do host não suportado: .reverse com 0 argumento(s)"),
        "{stderr}"
    );
    let stderr = build_error("arity", "(println (.length \"a\" 1))\n");
    assert!(stderr.contains("error[E0141]"), "{stderr}");
}

#[test]
fn an_unsupported_receiver_throws_a_catchable_host_error() {
    let source = "(defn -main []\n  (println (try (.length [1 2]) (catch Exception e (ex-data e))))\n  \
                  (println (try (.charAt \"ab\" 5) (catch Exception e (:kind (ex-data e))))))\n(-main)\n";
    let (dir, output) = build("receiver", source);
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
        "{:kind :unsupported-host-call, :member length, :type clojure.lang.PersistentVector}\n:index-out-of-bounds\n"
    );
}

#[test]
fn string_builder_errors_are_catchable_host_errors() {
    let source = "(defn kind [f] (try (f) (catch Exception e (:kind (ex-data e)))))\n\
                  (defn -main []\n  \
                  (println (kind #(StringBuilder. -1)) (kind #(.capacity \"s\"))\n           \
                  (kind #(.append \"s\" \"x\")) (kind #(.toString nil)))\n  \
                  (println (try (.length (StringBuilder. :k)) (catch Exception e (:type (ex-data e))))\n           \
                  (type (StringBuilder.)) (.length (StringBuilder. (StringBuilder. \"ab\")))))\n(-main)\n";
    let (dir, output) = build("builder", source);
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
        ":negative-array-size :unsupported-host-call :unsupported-host-call :unsupported-host-call\n\
         clojure.lang.Keyword java.lang.StringBuilder 2\n"
    );
}
