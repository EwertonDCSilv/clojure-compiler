//! Macros defined in one namespace and used from another (#213, ADR-0004).
//!
//! The expected output was produced by Clojure/JVM 1.12.5 with the fixture
//! directory on the classpath.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const LIB_MACROS: &str = include_str!("fixtures/cross_ns_macros/lib/macros.clj");
const LIB_MORE: &str = include_str!("fixtures/cross_ns_macros/lib/more.clj");
const MAIN: &str = include_str!("fixtures/cross_ns_macros/main.clj");
const EXPECTED: &str = include_str!("fixtures/cross_ns_macros/main.expected.txt");

/// Writes the library tree and `main` into an isolated project directory.
fn project(name: &str, main: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cljn-cross-ns-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("lib")).unwrap();
    std::fs::write(dir.join("lib/macros.clj"), LIB_MACROS).unwrap();
    std::fs::write(dir.join("lib/more.clj"), LIB_MORE).unwrap();
    std::fs::write(dir.join("main.clj"), main).unwrap();
    dir
}

/// Builds `main.clj` of `dir` into `dir/app`.
fn build(dir: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(dir.join("main.clj"))
        .arg("-o")
        .arg(dir.join("app"))
        .output()
        .unwrap()
}

#[test]
fn aliased_qualified_and_referred_macros_expand_in_their_own_namespace() {
    let dir = project("program", MAIN);
    let built = build(&dir);
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    for stress in ["0", "1"] {
        let run = Command::new(dir.join("app"))
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "stress={stress}: {}",
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(
            String::from_utf8(run.stdout).unwrap(),
            EXPECTED,
            "stress={stress}"
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_unqualified_special_form_is_never_a_same_name_macro() {
    let main = "(ns app.sf (:refer-clojure :exclude [def]))\n(def x 1)\n\
                (defmacro def [k] [:macro k])\n(def y 2)\n(println x y (app.sf/def 3))\n";
    let dir = project("special-form", main);
    let built = build(&dir);
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let run = Command::new(dir.join("app")).output().unwrap();
    assert_eq!(String::from_utf8(run.stdout).unwrap(), "1 2 [:macro 3]\n");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn private_macros_and_calls_before_definition_are_rejected() {
    let cases = [
        (
            "(ns app.private (:require [lib.macros :as m]))\n(println (m/secret))\n",
            "E0135",
            "2:10",
        ),
        (
            "(ns app.early)\n(defn f [] (later 1))\n(defmacro later [x] x)\n",
            "E0134",
            "2:12",
        ),
        (
            "(ns app.unrequired)\n(println (lib.macros/twice 1))\n",
            "E0101",
            "2:10",
        ),
    ];
    for (index, (main, code, position)) in cases.into_iter().enumerate() {
        let dir = project(&format!("error-{index}"), main);
        let built = build(&dir);
        let stderr = String::from_utf8_lossy(&built.stderr);
        assert_eq!(built.status.code(), Some(1), "{main}: {stderr}");
        assert!(
            stderr.contains(&format!("error[{code}]")),
            "{main}: {stderr}"
        );
        assert!(
            stderr.contains(&format!("main.clj:{position}")),
            "{main}: {stderr}"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn build_time_sequences_generate_parameters_and_binding_pairs() {
    let main = r#"(ns app.macro-seqs)
(defmacro paired [names]
  (let [params (repeatedly (count names) gensym)]
    `((fn [~@params] (let [~@(interleave names params)] [~@names])) 10 20)))
(println (paired [a b]))
"#;
    let dir = project("macro-seqs", main);
    let built = build(&dir);
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let run = Command::new(dir.join("app")).output().unwrap();
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, b"[10 20]\n");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn macro_can_construct_a_qualified_operator_from_two_strings() {
    let main = r#"(ns app.macro-symbol)
(defmacro increment [x] (list (symbol "clojure.core" "inc") x))
(println (increment 41))
"#;
    let dir = project("macro-symbol", main);
    let built = build(&dir);
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let run = Command::new(dir.join("app")).output().unwrap();
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, b"42\n");
    std::fs::remove_dir_all(dir).unwrap();
}
