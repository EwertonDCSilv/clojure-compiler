//! CLI contracts for static-source auto-keywords and per-file namespace isolation.

use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Project(PathBuf);

impl Project {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "cljn-auto-keywords-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn write(&self, file: &str, source: &str) {
        std::fs::write(self.0.join(file), source).unwrap();
    }

    fn command(&self, mode: &str) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_clojure-native"));
        command.arg(mode).arg(self.0.join("main.clj"));
        if mode == "build" {
            command
                .arg("--source-path")
                .arg(&self.0)
                .arg("-o")
                .arg(self.0.join("app"));
        }
        command.output().unwrap()
    }

    fn run(&self) -> String {
        let built = self.command("build");
        assert!(
            built.status.success(),
            "{}",
            String::from_utf8_lossy(&built.stderr)
        );
        let output = Command::new(self.0.join("app")).output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn read_resolves_namespace_and_both_alias_kinds_without_loading_libraries() {
    let project = Project::new();
    project.write("main.clj", "(ns demo (:require [clojure.string :as s] [absent.lib :as-alias x]))\n[::local ::s/value ::x/name :literal/value]");
    let result = project.command("read");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8(result.stdout)
        .unwrap()
        .ends_with("[:demo/local :clojure.string/value :absent.lib/name :literal/value]\n"));
}

#[test]
fn build_alias_only_declaration_needs_no_dependency_file() {
    let project = Project::new();
    project.write(
        "main.clj",
        "(ns demo (:require [absent.lib :as-alias x]))\n(println [::local ::x/value])",
    );
    assert_eq!(project.run(), "[:demo/local :absent.lib/value]\n");
}

#[test]
fn build_dependency_and_entry_resolve_their_own_namespaces() {
    let project = Project::new();
    project.write("module.clj", "(ns module)\n(def value ::local)");
    project.write(
        "main.clj",
        "(ns app (:require [module :as m]))\n(println [::local m/value])",
    );
    assert_eq!(project.run(), "[:app/local :module/local]\n");
}

#[test]
fn unknown_alias_reports_the_keyword_source_location() {
    let project = Project::new();
    project.write("main.clj", "(ns demo)\n::missing/value");
    let output = project.command("build");
    assert!(!output.status.success());
    let diagnostic = String::from_utf8(output.stderr).unwrap();
    assert!(diagnostic.contains("E0024"), "{diagnostic}");
    assert!(diagnostic.contains("main.clj:2:1"), "{diagnostic}");
    assert!(diagnostic.contains("::missing/value"), "{diagnostic}");
}

#[test]
fn read_without_namespace_uses_explicit_user_default() {
    let project = Project::new();
    project.write("main.clj", "::local");
    let output = project.command("read");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8(output.stdout).unwrap(), ":user/local\n");
}
