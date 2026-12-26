//! `clojure-native build --ir-dump` (#494): the optimization IR of every scalar
//! island before and after each safe pass, deterministic and without effect on
//! the executable.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROGRAM: &str = "(defn f [x] (+ x (* 2 3)))\n(defn g [] (inc 4))\n(println (f 1) (g))\n";

/// Runs `clojure-native build` on `source` with `extra` flags.
fn build(dir: &Path, source: &Path, output: &str, extra: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(source)
        .arg("-o")
        .arg(dir.join(output))
        .args(extra)
        .env_remove("CC")
        .env("CLJN_RUNTIME_CACHE_DIR", dir.join("cache"))
        .output()
        .unwrap()
}

/// A project directory with `PROGRAM` as its source.
fn project() -> (tempfile::TempDir, PathBuf) {
    let project = tempfile::tempdir().unwrap();
    let source = project.path().join("source.clj");
    std::fs::write(&source, PROGRAM).unwrap();
    (project, source)
}

/// The dump names each pass and the source span of each island, repeats
/// byte for byte, and leaves the executable as a build without it.
#[test]
fn dump_is_deterministic_and_does_not_change_the_executable() {
    let (project, source) = project();
    let dir = project.path();
    let dump_flags = |name: &str| ["--ir-opt", "safe", "--ir-dump", name].map(str::to_string);
    for (output, dump) in [("a", "one.ir"), ("b", "two.ir")] {
        let flags = dump_flags(&dir.join(dump).to_string_lossy());
        let flags: Vec<&str> = flags.iter().map(String::as_str).collect();
        let built = build(dir, &source, output, &flags);
        assert!(built.status.success(), "{built:?}");
    }
    let plain = build(dir, &source, "plain", &["--ir-opt", "safe"]);
    assert!(plain.status.success(), "{plain:?}");
    let one = std::fs::read_to_string(dir.join("one.ir")).unwrap();
    assert_eq!(one, std::fs::read_to_string(dir.join("two.ir")).unwrap());
    assert_eq!(
        std::fs::read(dir.join("a")).unwrap(),
        std::fs::read(dir.join("plain")).unwrap()
    );
    assert!(one.starts_with(";; clojure-native ir-dump v1\n"), "{one}");
    assert!(one.contains(";; function user__f method 0\n"), "{one}");
    assert!(one.contains("== input\nfn scalar @"), "{one}");
    assert!(one.contains("== checked-constant-folding\n"), "{one}");
    assert!(one.contains("== local-cse (unchanged)\n"), "{one}");
    assert!(one.contains("== root-planning"), "{one}");
    assert!(
        !one.contains(&dir.to_string_lossy().to_string()),
        "no temporary path"
    );
}

/// `--ir-dump-fn` keeps only the islands of the named function.
#[test]
fn dump_function_selects_one_function() {
    let (project, source) = project();
    let dir = project.path();
    let dump = dir.join("g.ir").to_string_lossy().to_string();
    let built = build(
        dir,
        &source,
        "app",
        &[
            "--ir-opt",
            "safe",
            "--ir-dump",
            &dump,
            "--ir-dump-fn",
            "user/g",
        ],
    );
    assert!(built.status.success(), "{built:?}");
    let text = std::fs::read_to_string(&dump).unwrap();
    assert!(text.contains(";; function user__g method 0\n"), "{text}");
    assert!(!text.contains("user__f"), "{text}");
}

/// Without the optimization IR there is nothing to dump: the build fails
/// before compiling.
#[test]
fn dump_without_safe_ir_is_rejected() {
    let (project, source) = project();
    let dir = project.path();
    let built = build(dir, &source, "app", &["--ir-dump", "d.ir"]);
    assert_eq!(built.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&built.stderr),
        "--ir-dump requer --ir-opt safe\n"
    );
    assert!(!dir.join("app").exists());
}
