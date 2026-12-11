//! Multi-value response headers (#646).
//!
//! A response header whose value is a vector of strings, such as several
//! `set-cookie` values, emits one `name: value` line per element, in vector
//! order and at the name's lexical position. An empty vector, a non-string
//! element or an element with CR, LF or NUL throws `:invalid-header`.

use std::path::PathBuf;
use std::process::Command;

const PROGRAM: &str = r#"(ns m.core)
(defn kind [f] (try (do (f) :ok) (catch Throwable e (get e :kind))))
(defn ser [headers] (serialize-http-response {:status 200 :headers headers :body nil}))
(defn -main []
  (print (serialize-http-response {:status 200
                                   :headers {:x-a "1" :set-cookie ["sid=1; HttpOnly" "theme=dark"]}
                                   :body "ok"}))
  (println "|")
  (println (kind #(ser {:set-cookie []}))
           (kind #(ser {:set-cookie ["a" 1]}))
           (kind #(ser {:set-cookie ["a" "b\r\nc"]}))
           (kind #(ser {:content-length ["5"]}))))
(-main)"#;

const EXPECTED: &str =
    "HTTP/1.1 200 OK\r\nset-cookie: sid=1; HttpOnly\r\nset-cookie: theme=dark\r\n\
                        x-a: 1\r\ncontent-length: 2\r\nconnection: close\r\n\r\nok|\n\
                        :invalid-header :invalid-header :invalid-header :reserved-header\n";

/// Builds `source` in an isolated directory, runs it with `env` and returns its
/// stdout; the build and the run must both succeed.
fn run(name: &str, source: &str, env: &[(&str, &str)]) -> String {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("cljn-multi-header-{name}-{}", std::process::id()));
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
    let run = Command::new(dir.join("app"))
        .envs(env.iter().copied())
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let _ = std::fs::remove_dir_all(&dir);
    String::from_utf8(run.stdout).unwrap()
}

#[test]
fn vector_header_values_emit_one_line_per_element() {
    assert_eq!(run("plain", PROGRAM, &[]), EXPECTED);
}

#[test]
fn vector_header_values_survive_gc_stress() {
    assert_eq!(run("gc", PROGRAM, &[("CLJN_GC_STRESS", "1")]), EXPECTED);
}
