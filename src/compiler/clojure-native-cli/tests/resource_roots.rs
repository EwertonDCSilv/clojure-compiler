//! Declared resource roots for `clojure.java.io/resource` (#409).
//!
//! `--resource-path DIR` (repeatable) declares build-time resource roots whose
//! UTF-8 files are embedded in the executable; `io/resource` finds them by
//! relative name, the first root winning, and returns nil for an absent name, as
//! the JVM does for a resource outside the classpath. The JVM-equal absent case is
//! the conformance case `c.clojure_java_io.resource`; these tests cover the
//! native-only build contract.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A process-unique project directory, removed on drop.
struct Project(PathBuf);

impl Project {
    fn new(source: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "cljn-resources-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("main.clj"), source).unwrap();
        Self(path)
    }

    /// Writes `bytes` to `relative` below the project, creating directories.
    fn file(&self, relative: &str, bytes: &[u8]) {
        let path = self.0.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    /// Builds `main.clj` with one `--resource-path` per entry of `roots`.
    fn build(&self, roots: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_clojure-native"));
        command
            .arg("build")
            .arg(self.0.join("main.clj"))
            .arg("-o")
            .arg(self.0.join("app"));
        for root in roots {
            command.arg("--resource-path").arg(self.0.join(root));
        }
        command.output().unwrap()
    }

    fn run(&self, stress: &str) -> String {
        let output = Command::new(self.0.join("app"))
            .current_dir(&self.0)
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "stress={stress}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn build_error(project: &Project, roots: &[&str]) -> String {
    let output = project.build(roots);
    assert!(!output.status.success(), "build unexpectedly succeeded");
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn declared_roots_are_embedded_and_searched_in_order() {
    let project = Project::new(
        r#"(ns main (:require [clojure.java.io :as io] [clojure.edn :as edn]))
(println (-> "config.edn" io/resource slurp edn/read-string))
(println (slurp (io/resource "nested/inner.txt")) (slurp (io/resource "only-second.txt" nil)))
(println (io/resource "absent.txt") (io/resource "nested") (instance? java.net.URL (io/resource "config.edn")))
"#,
    );
    project.file("first/config.edn", b"{:root 1}");
    project.file("first/nested/inner.txt", "dentro ✓".as_bytes());
    project.file("second/config.edn", b"{:root 2}");
    project.file("second/only-second.txt", b"two");
    let output = project.build(&["first", "second"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    // The contents are embedded: the roots are not needed at run time.
    std::fs::remove_dir_all(project.path().join("first")).unwrap();
    std::fs::remove_dir_all(project.path().join("second")).unwrap();
    for stress in ["0", "1"] {
        assert_eq!(
            project.run(stress),
            "{:root 1}\ndentro ✓ two\nnil nil true\n"
        );
    }
}

#[test]
fn without_roots_every_resource_is_absent() {
    let project = Project::new(
        "(ns main (:require [clojure.java.io :as io]))\n\
         (println (io/resource \"config.edn\") (io/resource \"config.edn\" nil))\n",
    );
    project.file("config.edn", b"{:ignored true}");
    let output = project.build(&[]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(project.run("0"), "nil nil\n");
}

#[test]
fn invalid_roots_and_binary_resources_are_build_errors() {
    let project = Project::new("(println 1)\n");
    let stderr = build_error(&project, &["missing"]);
    assert!(
        stderr.contains("--resource-path: diretório não encontrado"),
        "{stderr}"
    );
    project.file("binary/blob.bin", &[0xff, 0xfe, 0x00]);
    let stderr = build_error(&project, &["binary"]);
    assert!(
        stderr.contains("recurso não é texto UTF-8: blob.bin"),
        "{stderr}"
    );
}
