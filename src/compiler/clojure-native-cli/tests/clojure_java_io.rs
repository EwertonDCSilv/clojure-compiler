//! Native clojure.java.io loading, writer ownership and explicit compatibility limits.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Project(PathBuf);

impl Project {
    /// Creates a process-unique source root, isolated from other parallel cases.
    fn new(source: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "cljn-java-io-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("main.clj"), source).unwrap();
        Self(path)
    }

    /// Builds through the public CLI so bundled namespace loading is exercised.
    fn build(&self) {
        let result = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
            .arg("build")
            .arg(self.0.join("main.clj"))
            .arg("-o")
            .arg(self.0.join("app"))
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }

    /// Executes with isolated filesystem state and the requested GC-stress mode.
    fn run(&self, stress: &str) -> String {
        let result = Command::new(self.0.join("app"))
            .current_dir(&self.0)
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "stress={stress}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        String::from_utf8(result.stdout).unwrap()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Checks portable output, filesystem effects and close on normal/unwind paths.
#[test]
fn path_writer_and_unwind_contract_matches_jvm_with_and_without_gc_stress() {
    let project = Project::new(include_str!("fixtures/clojure_java_io/program.clj"));
    project.build();
    for stress in ["0", "1"] {
        assert_eq!(
            project.run(stress),
            include_str!("fixtures/clojure_java_io/program.expected.txt")
        );
        assert_eq!(
            std::fs::read_to_string(project.0.join("writer.txt")).unwrap(),
            "ação λ"
        );
        assert_eq!(
            std::fs::read_to_string(project.0.join("borrowed.txt")).unwrap(),
            "borrowed"
        );
        assert_eq!(
            std::fs::read_to_string(project.0.join("unwind.txt")).unwrap(),
            "before-throw"
        );
        assert_eq!(
            std::fs::read_to_string(project.0.join("truncate.txt")).unwrap(),
            "new"
        );
        assert!(!project.0.join("nul").exists());
    }
}

/// Qualified calls must discover the embedded namespace without an explicit require.
#[test]
fn qualified_references_autoload_without_require() {
    let project = Project::new("(println (str (clojure.java.io/as-file \"implicit.txt\")))");
    project.build();
    assert_eq!(project.run("0"), "implicit.txt\n");
}

/// Invalid inputs and unsupported options must fail before filesystem effects;
/// an absent resource is nil, so `kind-of` sees it accepted (#409).
#[test]
fn native_paths_options_and_resource_names_are_explicit() {
    let project = Project::new(
        r#"
(ns native-io (:require [clojure.java.io :as io] [cljn.io :as native]))
(defn- kind-of [f] (try (f) :accepted (catch Exception e (:kind (ex-data e)))))
(println (str (io/as-file (native/path "native.txt"))))
(println (kind-of (fn [] (io/as-file [:cljn-path 42]))))
(println (kind-of (fn [] (io/as-file [:wrong "path"]))))
(println (kind-of (fn [] (io/resource "missing-resource.txt"))))
(println (kind-of (fn [] (io/resource "missing-resource.txt" nil))))
(println (kind-of (fn [] (io/resource 42))))
(println (kind-of (fn [] (io/writer "options.txt" :append true))))
(println (native/exists? "options.txt"))
(spit "preserved.txt" "sentinel")
(println (kind-of (fn [] (io/writer "preserved.txt" :encoding "UTF-8"))))
(println (slurp "preserved.txt"))
"#,
    );
    project.build();
    for stress in ["0", "1"] {
        assert_eq!(project.run(stress), "native.txt\n:invalid-input\n:invalid-input\n:accepted\n:accepted\n:invalid-input\n:unsupported\nfalse\n:unsupported\nsentinel\n");
    }
}
