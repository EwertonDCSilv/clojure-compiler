//! Unit tests for data_readers/registry.rs.

use super::*;
use clojure_syntax::Name;

/// The E0136 message of adding `text` to an empty registry.
fn rejected(text: &str) -> String {
    let error = Registry::default().add_file(0, text).unwrap_err();
    assert_eq!(error.code, "E0136", "{text}");
    error.message
}

#[test]
fn maps_tags_to_qualified_vars() {
    let mut registry = Registry::default();
    assert!(registry.is_empty());
    registry
        .add_file(0, "{app/id app.readers/read-id plain app.readers/plain}")
        .unwrap();
    registry
        .add_file(1, "{app/id app.readers/read-id}")
        .unwrap();
    let var = registry.var_of(&Name::qualified("app", "id")).unwrap();
    assert_eq!(var.to_string(), "app.readers/read-id");
    assert!(registry.var_of(&Name::simple("plain")).is_some());
    assert!(registry.var_of(&Name::qualified("app", "other")).is_none());
}

#[test]
fn rejects_malformed_files_and_conflicts() {
    assert!(rejected("[app/id app.readers/read-id]").contains("mapa"));
    assert!(rejected("{} {}").contains("único mapa"));
    assert!(rejected("").contains("único mapa"));
    assert!(rejected("{:app/id app.readers/read-id}").contains("símbolo"));
    assert!(rejected("{app/id read-id}").contains("qualificado"));
    assert!(rejected("{app/id \"app.readers/read-id\"}").contains("qualificado"));
    let mut registry = Registry::default();
    registry.add_file(0, "{app/id a/f}").unwrap();
    let conflict = registry.add_file(1, "{app/id b/f}").unwrap_err();
    assert!(
        conflict.message.contains("conflitante"),
        "{}",
        conflict.message
    );
}

#[test]
fn loads_both_file_names_of_every_root_in_order() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    std::fs::write(first.path().join("data_readers.clj"), "{a/x n/x}").unwrap();
    std::fs::write(first.path().join("data_readers.cljc"), "{a/y n/y}").unwrap();
    std::fs::write(second.path().join("data_readers.cljc"), "{a/z n/z}").unwrap();
    let mut sm = SourceMap::new();
    let registry = Registry::load(&[first.path(), second.path()], &mut sm).unwrap();
    for tag in ["x", "y", "z"] {
        assert!(
            registry.var_of(&Name::qualified("a", tag)).is_some(),
            "{tag}"
        );
    }
    std::fs::write(second.path().join("data_readers.clj"), "{a/x other/x}").unwrap();
    let error = Registry::load(&[first.path(), second.path()], &mut SourceMap::new()).unwrap_err();
    assert_eq!(error.code, "E0136");
}
