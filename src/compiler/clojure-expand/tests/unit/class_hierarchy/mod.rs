//! Unit tests for class_hierarchy.rs.

use super::*;

/// The rows of `class_parents` in `runtime/105_class_hierarchy.c`; update it
/// with the table, so a row the parser misses or invents fails here.
const RUNTIME_ROWS: usize = 92;

#[test]
fn the_parser_reads_every_row_of_the_runtime_table() {
    let rows = parse(RUNTIME_SOURCE);
    assert_eq!(rows.len(), RUNTIME_ROWS);
    assert!(rows.iter().all(|(name, parents)| {
        name.contains('.') && !parents.is_empty() && parents.iter().all(|p| p.contains('.'))
    }));
}

#[test]
fn parents_joins_the_adjacent_literals_of_a_row() {
    assert_eq!(
        parents("java.lang.Long"),
        [
            "java.lang.Number",
            "java.lang.Comparable",
            "java.lang.constant.Constable",
            "java.lang.constant.ConstantDesc"
        ]
    );
    assert_eq!(parents("clojure.lang.AFn"), ["clojure.lang.IFn"]);
}

#[test]
fn a_class_outside_the_table_has_no_parents() {
    assert!(parents("java.lang.Object").is_empty());
    assert!(parents("user.Point").is_empty());
}

#[test]
fn table_isa_follows_superclasses_and_interfaces() {
    assert!(table_isa("java.lang.Long", "java.lang.Number"));
    assert!(table_isa(
        "clojure.lang.PersistentVector",
        "clojure.lang.IPersistentVector"
    ));
    assert!(table_isa(
        "clojure.lang.ExceptionInfo",
        "java.lang.Throwable"
    ));
    assert!(table_isa("java.lang.String", "java.lang.String"));
}

#[test]
fn table_isa_rejects_unrelated_classes_and_object() {
    assert!(!table_isa("java.lang.Number", "java.lang.Long"));
    assert!(!table_isa("java.lang.String", "java.lang.Number"));
    assert!(!table_isa("java.lang.Long", "java.lang.Object"));
}

#[test]
fn a_comment_between_rows_is_skipped() {
    let source = "class_parents[] = {\n    {\"a.B\",\n     \"a.C \"\n     \"a.D\"},\n    \
                  /* a note */\n    {\"a.C\", \"a.E\"},\n};";
    assert_eq!(
        parse(source),
        vec![("a.B", vec!["a.C", "a.D"]), ("a.C", vec!["a.E"])]
    );
    assert!(parse("no table here").is_empty());
}
