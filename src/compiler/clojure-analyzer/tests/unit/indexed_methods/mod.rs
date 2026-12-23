//! Unit tests for indexed_methods.rs.

use super::rename_indexed_nth;

/// The printed forms of `source` after the rename.
fn renamed(source: &str) -> String {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    let lines: Vec<String> = rename_indexed_nth(forms)
        .iter()
        .map(|form| form.node.to_string())
        .collect();
    lines.join("\n")
}

#[test]
fn indexed_nth_methods_become_the_core_capabilities_by_arity() {
    assert_eq!(
        renamed("(extend-type T clojure.lang.Indexed (nth [t i] i) (nth [t i nf] nf))"),
        "(extend-type T clojure.lang.Indexed (-nth [t i] i) (-nth-not-found [t i nf] nf))"
    );
    assert_eq!(
        renamed("(extend-type T Indexed (nth ([t i] i) ([t i nf] nf)))"),
        "(extend-type T Indexed (-nth [t i] i) (-nth-not-found [t i nf] nf))"
    );
}

#[test]
fn other_sections_methods_and_forms_are_unchanged() {
    for source in [
        "(extend-type T P (nth [t i] i))",
        "(extend-type T clojure.lang.Indexed (count [t] 2) P (nth [t i] i))",
        "(extend-type T clojure.lang.Indexed (nth [t] 0))",
        "(defn nth [t i] i)",
        "(extend-type T)",
    ] {
        assert_eq!(renamed(source), source, "{source}");
    }
}
