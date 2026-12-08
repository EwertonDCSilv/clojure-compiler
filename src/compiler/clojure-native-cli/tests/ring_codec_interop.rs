//! Native-only contracts of the ring.util.codec host members (#452, #453).
//!
//! The JVM-matched results are covered by the conformance cases
//! `e.java_interop.ring_codec_bytes` and `e.java_interop.ring_codec_tokens`;
//! these tests cover where the native registry deliberately differs from the
//! JVM: only UTF-8 is a supported charset, the Charset value prints without an
//! identity hash, and byte arrays are the only native arrays.

use std::path::PathBuf;
use std::process::Command;

/// Builds `source` in an isolated directory and runs it, returning whether it
/// succeeded with its stdout and stderr.
fn run(name: &str, source: &str) -> (bool, String, String) {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("cljn-codec-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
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
    let run = Command::new(dir.join("app")).output().unwrap();
    (
        run.status.success(),
        String::from_utf8(run.stdout).unwrap(),
        String::from_utf8(run.stderr).unwrap(),
    )
}

#[test]
fn only_utf_8_is_a_supported_charset() {
    let source = "(ns app.main (:import java.nio.charset.Charset))\n\
                  (defn attempt [f]\n  \
                  (try (f)\n       \
                  (catch java.nio.charset.UnsupportedCharsetException e [:charset (.getMessage e)])\n       \
                  (catch java.io.UnsupportedEncodingException e [:encoding (.getMessage e)])\n       \
                  (catch IllegalArgumentException e [:iae (.getMessage e)])\n       \
                  (catch Exception e (:kind (ex-data e)))))\n\
                  (def cs (Charset/forName \"UTF-8\"))\n\
                  (println (class cs) (pr-str cs) (instance? Charset cs) (= cs (Charset/forName \"utf8\")))\n\
                  (println (attempt #(Charset/forName \"ISO-8859-1\")) (attempt #(Charset/forName nil)))\n\
                  (println (attempt #(String. (byte-array 1) \"ISO-8859-1\")) (attempt #(String. 5)))\n\
                  (println (attempt #(.getBytes \"a\" \"US-ASCII\")))\n";
    let (ok, stdout, stderr) = run("charsets", source);
    assert!(ok, "{stderr}");
    assert_eq!(
        stdout,
        "sun.nio.cs.UTF_8 #object[sun.nio.cs.UTF_8 \"UTF-8\"] true true\n\
         [:charset ISO-8859-1] [:iae Null charset name]\n\
         [:encoding ISO-8859-1] :unsupported-host-call\n\
         :unsupported-host-call\n"
    );
}

#[test]
fn byte_arrays_are_the_only_native_arrays() {
    let source = "(defn attempt [f] (try (f) (catch Exception e (:member (ex-data e)))))\n\
                  (def bs (byte-array 2))\n\
                  (println (attempt #(aset bs 0 5)) (attempt #(aget [1 2] 0))\n         \
                  (attempt #(alength \"ab\")) (attempt #(byte-array -1)) (vec bs))\n\
                  (println (attempt #(.byteValue \"1\")) (attempt #(Integer/valueOf \"1\" :x)))\n";
    let (ok, stdout, stderr) = run("arrays", source);
    assert!(ok, "{stderr}");
    assert_eq!(
        stdout,
        "aset aget alength byte-array [0 0]\nbyteValue valueOf\n"
    );
}
