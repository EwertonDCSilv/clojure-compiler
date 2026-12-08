//! End-to-end contracts for generated shadow-stack frame restoration.

use std::path::PathBuf;
use std::process::Command;

fn cli() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_clojure-native"))
}

fn have_cc() -> bool {
    Command::new(std::env::var("CC").unwrap_or_else(|_| "cc".into()))
        .arg("--version")
        .output()
        .is_ok()
}

/// Compiles `source` into a fresh temporary directory and returns that
/// directory together with the native executable path.
fn build_native(name: &str, source: &str) -> (PathBuf, PathBuf) {
    let directory = std::env::temp_dir().join(format!("cljn-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("cria diretório temporário");
    let source_path = directory.join(format!("{name}.clj"));
    let executable = directory.join(name);
    std::fs::write(&source_path, source).expect("grava fonte");

    let build = Command::new(cli())
        .arg("build")
        .arg(&source_path)
        .arg("-o")
        .arg(&executable)
        .output()
        .expect("executa compilador");
    assert!(
        build.status.success(),
        "compilação falhou:\n{}",
        String::from_utf8_lossy(&build.stderr)
    );
    (directory, executable)
}

fn build_and_run(name: &str, source: &str) -> String {
    let (directory, executable) = build_native(name, source);
    let run = Command::new(&executable)
        .output()
        .expect("executa binário nativo");
    assert!(run.status.success(), "binário retornou erro");
    std::fs::remove_dir_all(directory).expect("remove diretório temporário");
    String::from_utf8(run.stdout).expect("stdout UTF-8")
}

#[test]
fn rootless_allocating_function_releases_its_gc_frame() {
    if !have_cc() {
        return;
    }
    // A zero-argument function has no local roots, but its returned string is
    // temporarily rooted. Every return must restore gc_sp.
    let source = r#"(ns g.frame)
(defn value [] "Hello, World!")
(defn exercise [rounds]
  (loop [i 0 checksum 0]
    (if (= i rounds)
      checksum
      (recur (inc i)
             (if (= (value) "Hello, World!") (inc checksum) checksum)))))
(defn -main [] (println (exercise 12500000)))
(-main)"#;
    assert_eq!(build_and_run("rootless_gc_frame", source), "12500000\n");
}

#[test]
fn inline_frame_entry_still_reports_shadow_stack_overflow() {
    if !have_cc() {
        return;
    }
    // Eight live parameters keep each frame on the inline entry path. An
    // unlimited C stack lets the shadow stack, not the C stack, overflow first.
    let source = r#"(ns g.overflow)
(defn deep [n a b c d e f g h]
  (if (= n 0)
    0
    (let [v [a b c d e f g h]]
      (+ 1 (deep (dec n) (nth v 0) b c d e f g h)))))
(println (deep 100000000 1 2 3 4 5 6 7 8))"#;
    let (directory, executable) = build_native("shadow_stack_overflow", source);
    let run = Command::new("sh")
        .arg("-c")
        .arg("ulimit -s unlimited 2>/dev/null || exit 77; exec \"$0\"")
        .arg(&executable)
        .output()
        .expect("executa binário nativo");
    std::fs::remove_dir_all(directory).expect("remove diretório temporário");
    if run.status.code() == Some(77) {
        return;
    }
    assert_eq!(
        run.status.code(),
        Some(1),
        "status inesperado: {:?}",
        run.status
    );
    assert!(
        String::from_utf8_lossy(&run.stderr).contains("erro: overflow do shadow-stack de GC"),
        "stderr: {}",
        String::from_utf8_lossy(&run.stderr)
    );
}
