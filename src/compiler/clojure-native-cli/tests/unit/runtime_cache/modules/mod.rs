//! Unit tests for runtime_cache/modules.rs: module sources and object locks.

use super::*;
use clojure_codegen::runtime_modules::link_plan;

#[test]
fn each_plan_module_gets_its_own_source_and_object() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = dir.path().join("app.cljn_runtime.c");
    let plan = link_plan(&["cljn_math".to_owned()]).unwrap();
    let mut seen = Vec::new();
    let objects = module_objects(&runtime, &plan, |source| {
        let text = std::fs::read_to_string(source).unwrap();
        assert!(text.starts_with("#define CLJN_SPLIT_RUNTIME 1\n"));
        seen.push(source.file_name().unwrap().to_string_lossy().into_owned());
        Some(source.with_extension("o"))
    })
    .unwrap();
    assert_eq!(
        seen,
        ["app.cljn_runtime.c.core.c", "app.cljn_runtime.c.math.c"]
    );
    assert_eq!(objects.len(), 2);
    assert!(
        !dir.path().join("app.cljn_runtime.c.core.c").exists(),
        "sources are removed"
    );
}

#[test]
fn one_uncached_module_makes_the_whole_plan_uncached() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = dir.path().join("app.c");
    let plan = link_plan(&["cljn_math".to_owned()]).unwrap();
    let objects = module_objects(&runtime, &plan, |source| {
        (!source.to_string_lossy().ends_with(".math.c")).then(|| source.with_extension("o"))
    });
    assert!(objects.is_none());
}

#[test]
fn a_lock_is_exclusive_until_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let object = dir.path().join("key.o");
    let lock = ObjectLock::acquire(&object).unwrap();
    assert!(!create_lock(&lock_path(&object)));
    drop(lock);
    assert!(create_lock(&lock_path(&object)));
}

#[test]
fn a_waiter_returns_when_the_object_is_published() {
    let dir = tempfile::tempdir().unwrap();
    let object = dir.path().join("key.o");
    let held = ObjectLock::acquire(&object).unwrap();
    let publisher = {
        let object = object.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            std::fs::write(&object, b"obj").unwrap();
            drop(held);
        })
    };
    assert!(ObjectLock::acquire(&object).is_none());
    publisher.join().unwrap();
}

#[test]
fn a_published_object_needs_no_lock() {
    let dir = tempfile::tempdir().unwrap();
    let object = dir.path().join("key.o");
    std::fs::write(&object, b"obj").unwrap();
    assert!(ObjectLock::acquire(&object).is_none());
    assert!(!lock_path(&object).exists());
}

#[test]
fn a_fresh_lock_is_not_stale() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("key.lock");
    assert!(create_lock(&path));
    assert!(!is_stale(&path));
}
