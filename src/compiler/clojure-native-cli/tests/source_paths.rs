//! CLI contracts for offline namespace resolution across source roots.

use std::fs;
use std::process::Command;

#[test]
fn build_resolves_portable_sources_within_ordered_roots() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path();
    fs::create_dir(root.join("first")).unwrap();
    fs::create_dir(root.join("second")).unwrap();
    fs::write(
        root.join("main.clj"),
        "(ns app (:require [portable-lib :as p])) (println p/result)",
    )
    .unwrap();
    fs::write(
        root.join("first/portable_lib.cljc"),
        "(ns portable-lib (:require [leaf :as l]))
         (def result #?(:cljs :wrong-platform :clj l/value))",
    )
    .unwrap();
    fs::write(
        root.join("first/leaf.clj"),
        "(ns leaf (:require [deep :as d])) (def value d/value)",
    )
    .unwrap();
    fs::write(root.join("first/deep.cljc"), "(ns deep) (def value :clj)").unwrap();
    fs::write(root.join("first/leaf.cljc"), "(ns leaf) (def value :cljc)").unwrap();
    fs::write(
        root.join("second/portable_lib.clj"),
        "(ns portable-lib) (def result :wrong-root)",
    )
    .unwrap();

    let app = root.join("app");
    let built = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(root.join("main.clj"))
        .arg("--source-path")
        .arg(root.join("first"))
        .arg("--source-path")
        .arg(root.join("second"))
        .arg("-o")
        .arg(&app)
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let output = Command::new(app).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(output.stdout, b":clj\n");
}
