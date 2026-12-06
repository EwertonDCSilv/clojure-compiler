//! CLI regex reading, bootstrap data, and native compilation of regex literals:
//! a literal in the ADR-0022 dialect builds into a Pattern, and one outside it
//! or invalid is a build error at the literal (E0150, E0151).

use std::process::{Command, Output};

/// Builds `source` from an isolated file; returns the build output and the
/// path of the source.
fn build(name: &str, source: &str) -> (Output, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("cljn-regex-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("main.clj");
    std::fs::write(&path, source).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(&path)
        .arg("-o")
        .arg(dir.join("app"))
        .output()
        .unwrap();
    (output, path)
}

#[test]
fn a_literal_outside_the_dialect_is_e0150_at_the_literal() {
    let (output, path) = build(
        "dialect",
        "(ns app.main)\n(println (re-find #\"(?=a)\" \"a\"))\n",
    );
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("E0150"), "{stderr}");
    assert!(
        stderr.contains("construção regex fora do dialeto suportado: lookaround, grupo nomeado ou atômico perto do índice 2"),
        "{stderr}"
    );
    assert!(
        stderr.contains(&format!("{}:2:19", path.display())),
        "{stderr}"
    );
}

#[test]
fn an_invalid_literal_is_e0151() {
    let (output, _) = build("invalid", "(ns app.main)\n(def p #\"a{3,2}\")\n");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("E0151"), "{stderr}");
    assert!(
        stderr.contains("padrão regex inválido: intervalo de repetição inválido perto do índice 6"),
        "{stderr}"
    );
}

#[test]
fn regex_can_be_read_evaluated_and_compiled() {
    let path = std::env::temp_dir().join(format!("cljn-regex-{}.clj", std::process::id()));
    std::fs::write(&path, r##"#"\d+""##).unwrap();
    let compiler = env!("CARGO_BIN_EXE_clojure-native");
    let read = Command::new(compiler)
        .arg("read")
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        read.status.success(),
        "{}",
        String::from_utf8_lossy(&read.stderr)
    );
    assert!(String::from_utf8(read.stdout)
        .unwrap()
        .contains(r##"#"\d+""##));
    let eval = Command::new(compiler)
        .arg("eval")
        .arg(r##"'#"\d+""##)
        .output()
        .unwrap();
    assert!(
        eval.status.success(),
        "{}",
        String::from_utf8_lossy(&eval.stderr)
    );
    assert_eq!(
        String::from_utf8(eval.stdout).unwrap().trim(),
        r##"#"\d+""##
    );
    let build = Command::new(compiler)
        .arg("build")
        .arg(&path)
        .arg("-o")
        .arg(path.with_extension("bin"))
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    std::fs::remove_file(path.with_extension("bin")).unwrap();
    std::fs::remove_file(path).unwrap();
}

/// Builds and runs `source`, returning its stdout; the build and run must succeed.
fn run(name: &str, source: &str) -> String {
    let (output, path) = build(name, source);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let run = Command::new(path.with_file_name("app")).output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    String::from_utf8(run.stdout).unwrap()
}

#[test]
fn a_runtime_pattern_outside_the_dialect_throws_pattern_syntax_exception() {
    let stdout = run(
        "runtime-dialect",
        "(ns app.main (:import (java.util.regex Pattern PatternSyntaxException)))\n\
         (println (try (re-pattern \"(?<=a)b\") (catch PatternSyntaxException e (.getMessage e))))\n\
         (println (try (Pattern/compile \"a{1001}\") (catch IllegalArgumentException e :limit)))\n",
    );
    assert_eq!(
        stdout,
        "construção regex fora do dialeto suportado: lookaround, grupo nomeado ou atômico \
         perto do índice 2 no padrão \"(?<=a)b\"\n:limit\n"
    );
}

#[test]
fn replacement_errors_without_a_jvm_class_are_explicit() {
    let stdout = run(
        "replacement-errors",
        "(ns app.main (:require [clojure.string :as str]))\n\
         (println (try (str/replace \"a\" #\"a\" \"$2\") (catch Exception e (ex-data e))))\n\
         (println (try (str/replace \"a\" #\"a\" (fn [_] 1)) (catch Exception e (:kind (ex-data e)))))\n",
    );
    assert_eq!(
        stdout,
        "{:kind :index-out-of-bounds}\n:unsupported-host-call\n"
    );
}
