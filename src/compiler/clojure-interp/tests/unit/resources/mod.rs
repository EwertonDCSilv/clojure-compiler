//! Build-time `slurp` and `clojure.java.io/resource`.

use crate::Interp;
use clojure_value::{pr_str, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A process-unique directory, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let unique = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "cljn-interp-resources-{}-{unique}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// An interpreter whose resource roots are `roots`, with `io` aliased.
fn interp(roots: &[&Path]) -> Interp {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    it.declare_resource_roots(roots.iter().map(|root| root.to_path_buf()).collect());
    it.eval_source("ns", "(ns t (:require [clojure.java.io :as io]))")
        .expect("ns");
    it
}

fn eval(it: &mut Interp, src: &str) -> Value {
    it.eval_source("test", src).expect("deve avaliar")
}

#[test]
fn resources_resolve_in_the_first_root_that_holds_them() {
    let first = TempDir::new();
    let second = TempDir::new();
    std::fs::create_dir_all(first.path().join("app")).unwrap();
    std::fs::write(first.path().join("app/a.edn"), "{:a 1}").unwrap();
    std::fs::write(second.path().join("b.txt"), "segundo").unwrap();
    std::fs::write(first.path().join("b.txt"), "primeiro").unwrap();
    let mut it = interp(&[first.path(), second.path()]);
    let read = "((comp read-string slurp io/resource) \"app/a.edn\")";
    assert_eq!(pr_str(&eval(&mut it, read)), "{:a 1}");
    assert_eq!(
        pr_str(&eval(&mut it, "(slurp (io/resource \"b.txt\"))")),
        "\"primeiro\""
    );
    let url = eval(&mut it, "(io/resource \"b.txt\")");
    assert!(pr_str(&url).starts_with("\"file:/"), "{}", pr_str(&url));
}

#[test]
fn missing_absolute_or_escaping_names_are_not_resources() {
    let root = TempDir::new();
    let inner = root.path().join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    std::fs::write(root.path().join("outside.txt"), "x").unwrap();
    let mut it = interp(&[&inner]);
    for name in ["missing.txt", "../outside.txt", "/etc/hostname", "", "."] {
        let src = format!("(io/resource {name:?})");
        assert_eq!(pr_str(&eval(&mut it, &src)), "nil", "{name}");
    }
    let mut plain = crate::test_support::with_core().unwrap();
    let none = plain
        .eval_source("t", "(clojure.java.io/resource \"x\")")
        .unwrap();
    assert_eq!(pr_str(&none), "nil");
}

#[test]
fn slurp_reads_paths_and_reports_failures() {
    let root = TempDir::new();
    let file = root.path().join("texto.txt");
    std::fs::write(&file, "olá\n").unwrap();
    let mut it = interp(&[]);
    let src = format!(
        "(slurp {:?} :encoding \"UTF-8\")",
        file.display().to_string()
    );
    assert_eq!(pr_str(&eval(&mut it, &src)), "\"olá\\n\"");
    let missing = it
        .eval_source("t", "(slurp \"/no/such/file.txt\")")
        .unwrap_err();
    assert!(missing.msg.contains("/no/such/file.txt"), "{}", missing.msg);
    assert!(it.eval_source("t", "(slurp 1)").is_err());
    assert!(it.eval_source("t", "(io/resource 1)").is_err());
}

#[test]
fn source_roots_hold_resources_after_the_resource_roots() {
    let resources = TempDir::new();
    let sources = TempDir::new();
    std::fs::write(resources.path().join("both.txt"), "recurso").unwrap();
    std::fs::write(sources.path().join("both.txt"), "fonte").unwrap();
    std::fs::write(sources.path().join("only.edn"), "[1 2]").unwrap();
    let mut it = interp(&[resources.path()]);
    it.declare_source_roots(vec![sources.path().to_path_buf()]);
    assert_eq!(
        pr_str(&eval(&mut it, "(slurp (io/resource \"both.txt\"))")),
        "\"recurso\""
    );
    let read = "((comp read-string slurp io/resource) \"only.edn\")";
    assert_eq!(pr_str(&eval(&mut it, read)), "[1 2]");
}
