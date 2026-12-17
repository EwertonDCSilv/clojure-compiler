//! `var`, Var objects and `eval` (#366).
//!
//! The JVM-matched Var behavior is covered by the conformance case
//! `b.references.var_objects`; these tests cover the native-only contracts: the
//! catchable `:unsupported` error of `eval`, an uncaught `eval` failing the
//! process, the build diagnostics of `var` operands without a Var, and the
//! native `with-bindings` rules (#380): any `def` can be bound, as with
//! `binding`, and every key is checked before any Var changes.

use std::path::PathBuf;
use std::process::{Command, Output};

/// Writes `source` to an isolated directory and builds it into `app`.
fn build(name: &str, source: &str) -> (PathBuf, Output) {
    let dir = std::env::temp_dir().join(format!("cljn-var-{name}-{}", std::process::id()));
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

/// Builds and runs `source`, returning its success, stdout and stderr; the
/// build must succeed.
fn run(name: &str, source: &str) -> (bool, String, String) {
    let (dir, output) = build(name, source);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let run = Command::new(dir.join("app")).output().unwrap();
    (
        run.status.success(),
        String::from_utf8(run.stdout).unwrap(),
        String::from_utf8(run.stderr).unwrap(),
    )
}

#[test]
fn eval_throws_a_catchable_unsupported_error() {
    let source = "(println (try (eval '(+ 1 2)) (catch Exception e (ex-data e))))\n\
                  (eval [:x])\n";
    let (ok, stdout, stderr) = run("eval", source);
    assert!(!ok, "an uncaught eval error must fail the process");
    assert_eq!(stdout, "{:kind :unsupported, :form (+ 1 2)}\n");
    assert!(
        stderr.contains("eval não é suportado em código nativo"),
        "{stderr}"
    );
}

#[test]
fn var_names_the_top_level_definition_not_a_shadowing_local() {
    let source = "(def answer 42)\n\
                  (println (let [answer 1] [answer @#'answer]) (var? 'answer))\n";
    let (ok, stdout, stderr) = run("shadow", source);
    assert!(ok, "{stderr}");
    assert_eq!(stdout, "[1 42] false\n");
}

#[test]
fn var_without_a_top_level_definition_is_a_build_error() {
    for (name, source, message) in [
        ("local", "(defn f [x] (var x))\n", "var não resolvida: x"),
        ("literal", "(println (var 1))\n", "var requer um símbolo"),
        (
            "arity",
            "(println (var))\n",
            "var requer exatamente um símbolo",
        ),
    ] {
        let (_, output) = build(name, source);
        assert!(
            !output.status.success(),
            "{name}: build unexpectedly succeeded"
        );
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.contains("error[E0100]"), "{name}: {stderr}");
        assert!(stderr.contains(message), "{name}: {stderr}");
    }
}

#[test]
fn with_bindings_binds_any_def_and_checks_every_key_first() {
    let source = "(def ^:dynamic *a* 1)\n(def plain 2)\n\
                  (println (with-bindings {#'plain 20} plain) plain)\n\
                  (println (try (with-bindings {#'*a* 10 :k 3} *a*)\n\
                  \x20             (catch Exception e (:kind (ex-data e))))\n\
                  \x20        *a*)\n";
    let (ok, stdout, stderr) = run("with-bindings", source);
    assert!(ok, "{stderr}");
    assert_eq!(stdout, "20 2\n:unsupported-host-call 1\n");
}

/// #956: a Var invoked directly, through `apply` or as a higher-order argument
/// calls its current value, including an active dynamic binding, as the JVM's
/// `Var.invoke` does (Clojure 1.12.5 oracle output).
#[test]
fn invoking_a_var_calls_its_current_value() {
    let source = "(defn f [x] (inc x))\n(def ^:dynamic *g* inc)\n\
                  (println (#'f 1) ((var f) 2) (apply #'f [3]) (map #'f [4 5])\n\
                  \x20        (#'*g* 6) (binding [*g* dec] (#'*g* 6)) (#'f 7))\n";
    let (ok, stdout, stderr) = run("var-invoke", source);
    assert!(ok, "{stderr}");
    assert_eq!(stdout, "2 3 4 (5 6) 7 5 8\n");
}
