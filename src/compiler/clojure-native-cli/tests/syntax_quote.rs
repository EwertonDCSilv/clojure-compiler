//! Native CLI syntax-quote reading and scalar execution contracts.

use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

fn read_source(source: &str) -> String {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let path = std::env::temp_dir().join(format!(
        "cljn-syntax-quote-{}-{}.clj",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&path, source).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("read")
        .arg(&path)
        .output()
        .unwrap();
    std::fs::remove_file(path).unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn source_context_resolves_core_vars_and_default_class_identities() {
    let expanded = read_source("(ns example) `[map inc xs String. String/valueOf .length if]");
    for expected in [
        "(quote clojure.core/map)",
        "(quote clojure.core/inc)",
        "(quote example/xs)",
        "(quote java.lang.String.)",
        "(quote java.lang.String/valueOf)",
        "(quote .length)",
        "(quote if)",
    ] {
        assert!(
            expanded.contains(expected),
            "missing {expected}: {expanded}"
        );
    }
}

#[test]
fn compiled_scalar_templates_and_unquote_execute_with_gc_stress() {
    let dir = std::env::temp_dir().join(format!("cljn-syntax-quote-build-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let input = dir.join("main.clj");
    let binary = dir.join("app");
    std::fs::write(
        &input,
        "(println `42) (println `~(+ 1 2)) (println `:ready)",
    )
    .unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(&input)
        .arg("-o")
        .arg(&binary)
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    for stress in ["0", "1"] {
        let output = Command::new(&binary)
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(String::from_utf8(output.stdout).unwrap(), "42\n3\n:ready\n");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// #961: a macro whose template holds `#(...)`, as rewrite-clj's `subedit->`,
/// expands to a function whose parameters are template gensyms; the output is
/// the Clojure 1.12.5 oracle output.
#[test]
fn anonymous_function_templates_expand_to_callable_functions() {
    let dir = std::env::temp_dir().join(format!("cljn-syntax-quote-anon-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let input = dir.join("main.clj");
    std::fs::write(
        &input,
        "(defmacro th-> [x & body] `((fn [f#] (f# ~x)) #(-> % ~@body)))\n\
         (println (th-> 1 inc (* 10)))\n(println (#(th-> % inc) 5))\n",
    )
    .unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(&input)
        .arg("-o")
        .arg(dir.join("app"))
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let output = Command::new(dir.join("app")).output().unwrap();
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "20\n6\n");
    std::fs::remove_dir_all(dir).unwrap();
}
