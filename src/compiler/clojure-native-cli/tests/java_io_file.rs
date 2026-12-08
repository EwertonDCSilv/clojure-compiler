//! `java.io.File` over native paths and `instance? java.io.Closeable` (#431).
//!
//! The JVM-matched results are covered by the conformance case
//! `e.java_interop.java_io_file`; these tests cover the native-only contracts
//! over a real directory: `listFiles` order, second-precision `lastModified`,
//! the lexical canonical path of a missing file and `delete` results.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A fresh directory named after `name` and the process id.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cljn-file-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Builds `source` in `dir`, runs it with `dir` as its working directory and
/// returns its stdout; the build and the run must both succeed.
fn run(dir: &Path, source: &str) -> String {
    std::fs::write(dir.join("main.clj"), source).unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(dir.join("main.clj"))
        .arg("-o")
        .arg(dir.join("app"))
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(dir.join("app"))
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    String::from_utf8(run.stdout).unwrap()
}

#[test]
fn file_metadata_reads_the_native_file_system() {
    let dir = scratch("meta");
    std::fs::create_dir_all(dir.join("www/sub")).unwrap();
    std::fs::write(dir.join("www/index.html"), "hello").unwrap();
    std::fs::write(dir.join("www/a.txt"), "").unwrap();
    let source = "(ns app (:import [java.io File]))\n\
                  (def www (File. \"www\"))\n\
                  (def index (File. www \"index.html\"))\n\
                  (println (.exists index) (.isFile index) (.isDirectory www) (.length index)\n  \
                  (.length (File. \"missing\")) (.lastModified (File. \"missing\")))\n\
                  (println (zero? (mod (.lastModified index) 1000)) (pos? (.lastModified index)))\n\
                  (println (mapv #(.getName %) (.listFiles www)) (.listFiles index))\n\
                  (println (= (.getCanonicalPath (File. \"www/sub/../x\"))\n  \
                  (str (.getAbsolutePath www) \"/x\")))\n\
                  (println (.delete (File. www \"a.txt\")) (.delete (File. www \"a.txt\"))\n  \
                  (.exists (File. www \"a.txt\")))\n";
    assert_eq!(
        run(&dir, source),
        "true true true 5 0 0\ntrue true\n[a.txt index.html sub] nil\ntrue\ntrue false false\n"
    );
}

#[test]
fn native_streams_and_host_streams_are_closeable() {
    let dir = scratch("closeable");
    let source = "(ns app (:import [java.io ByteArrayInputStream PipedInputStream\n  \
                  PushbackInputStream File]))\n\
                  (def in (ByteArrayInputStream. (.getBytes \"x\")))\n\
                  (println (instance? java.io.Closeable in)\n  \
                  (instance? java.io.Closeable (PushbackInputStream. in))\n  \
                  (instance? java.io.Closeable (PipedInputStream.))\n  \
                  (instance? java.io.Closeable \"x\") (instance? java.io.Closeable (File. \"x\"))\n  \
                  (instance? File (File. \"x\")) (instance? File \"x\"))\n";
    assert_eq!(run(&dir, source), "true true true false false true false\n");
}
