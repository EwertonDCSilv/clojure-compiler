//! Integration contracts for reusable native runtime objects.

use std::path::Path;
use std::process::{Child, Command};

/// Starts a native build using an isolated cache directory and output path.
fn build(source: &Path, output: &Path, cache: &Path) -> Child {
    Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(source)
        .arg("-o")
        .arg(output)
        .env_remove("CC")
        .env("CLJN_RUNTIME_CACHE_DIR", cache)
        .spawn()
        .unwrap()
}

/// The cache contains a single completed object for identical runtime inputs.
fn cached_object(cache: &Path) -> std::path::PathBuf {
    let objects: Vec<_> = std::fs::read_dir(cache)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "o"))
        .collect();
    assert_eq!(objects.len(), 1, "{objects:?}");
    objects.into_iter().next().unwrap()
}

#[test]
fn builds_share_a_runtime_object_and_publish_it_atomically() {
    let project = tempfile::tempdir().unwrap();
    let dir = project.path();
    let cache = dir.join("runtime-cache");
    let source = dir.join("source.clj");
    std::fs::write(&source, "(println (+ 20 22))").unwrap();
    let a = dir.join("app-a");
    let b = dir.join("app-b");
    let mut first = build(&source, &a, &cache);
    let mut second = build(&source, &b, &cache);
    assert!(first.wait().unwrap().success());
    assert!(second.wait().unwrap().success());

    let object = cached_object(&cache);
    let modified = object.metadata().unwrap().modified().unwrap();
    std::fs::write(&source, "(println (+ 19 23))").unwrap();
    let c = dir.join("app-c");
    assert!(build(&source, &c, &cache).wait().unwrap().success());
    assert_eq!(cached_object(&cache), object);
    assert_eq!(object.metadata().unwrap().modified().unwrap(), modified);

    for path in [a, b, c] {
        let run = Command::new(path).output().unwrap();
        assert!(run.status.success(), "{run:?}");
        assert_eq!(run.stdout, b"42\n");
    }
}

#[test]
fn explicit_c_compiler_preserves_direct_compilation() {
    let project = tempfile::tempdir().unwrap();
    let dir = project.path();
    let cache = dir.join("runtime-cache");
    let source = dir.join("source.clj");
    let output = dir.join("app");
    std::fs::write(&source, "(println 42)").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(source)
        .arg("-o")
        .arg(&output)
        .env("CC", "cc")
        .env("CLJN_RUNTIME_CACHE_DIR", &cache)
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(!cache.exists());
    assert_eq!(Command::new(output).output().unwrap().stdout, b"42\n");
}

#[test]
#[cfg(target_os = "linux")]
fn native_link_discards_unreferenced_functions_and_constants() {
    let project = tempfile::tempdir().unwrap();
    let dir = project.path();
    let cache = dir.join("runtime-cache");
    let source = dir.join("source.clj");
    let output = dir.join("app");
    let dead = "cljn-unreachable-function-constant-91e2";
    let live = "cljn-reachable-function-constant-abc4";
    std::fs::write(
        &source,
        format!("(defn unused [] \"{dead}\") (defn used [] \"{live}\") (println (apply used []))"),
    )
    .unwrap();
    assert!(build(&source, &output, &cache).wait().unwrap().success());
    let binary = std::fs::read(&output).unwrap();
    assert!(!binary
        .windows(dead.len())
        .any(|window| window == dead.as_bytes()));
    assert!(binary
        .windows(live.len())
        .any(|window| window == live.as_bytes()));
    let run = Command::new(output).output().unwrap();
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, format!("{live}\n").as_bytes());
}
