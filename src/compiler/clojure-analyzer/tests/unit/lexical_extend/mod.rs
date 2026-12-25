//! Unit tests for lexical_extend.rs.

/// The `code message` lines of analyzing program `source`, empty when it
/// analyzes. The compiled core is not loaded, so `source` avoids core calls.
fn diagnostics(source: &str) -> Vec<String> {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    match crate::analyze(&forms) {
        Ok(_) => Vec::new(),
        Err(diagnostics) => diagnostics
            .items
            .iter()
            .map(|d| format!("{} {}", d.code, d.message))
            .collect(),
    }
}

/// A program whose namespace `lib.g` declares the protocol `Graph`, after a
/// stand-in for the compiled core's `__cljn-extend-fn`.
const LIBRARY: &str = "(ns clojure.core) (defn __cljn-extend-fn [i k p x] (get i k)) \
                       (ns lib.g) (defprotocol Graph (nodes [g]) (edge [g a b])) \
                       (ns user (:require [lib.g :as g])) (def impl {}) ";

#[test]
fn extend_with_a_computed_map_registers_at_run_time() {
    for extend in [
        "(extend String g/Graph impl)",
        "(extend nil lib.g/Graph impl g/Graph impl)",
        "(defn install! [m] (extend Long g/Graph m))",
    ] {
        let source = format!("{LIBRARY}{extend}");
        assert_eq!(diagnostics(&source), Vec::<String>::new(), "{extend}");
    }
}

#[test]
fn extend_rejects_unknown_protocols_and_malformed_pairs() {
    for (extend, message) in [
        (
            "(extend String Missing impl)",
            "E0100 protocolo desconhecido em extend: Missing",
        ),
        (
            "(extend String g/Graph)",
            "E0100 extend requer pares de protocolo e mapa",
        ),
        ("(extend)", "E0100 extend requer um tipo"),
        (
            "(extend no.such.Class g/Graph impl)",
            "E0100 tipo desconhecido em extend: no.such.Class",
        ),
        (
            "(__cljn-extend! String)",
            "E0100 registro de extend malformado",
        ),
        (
            "(__cljn-extend! String absent (fn [x] x))",
            "E0100 método de protocolo desconhecido: absent",
        ),
    ] {
        let source = format!("{LIBRARY}{extend}");
        assert_eq!(diagnostics(&source), vec![message.to_string()], "{extend}");
    }
}

#[test]
fn only_the_four_registration_heads_are_registrations() {
    for head in [
        "defmethod",
        "extend",
        "__cljn-extend!",
        "__cljn-extend-key!",
    ] {
        assert!(super::is_registration(head), "{head}");
    }
    for head in [
        "extend-type",
        "extend-protocol",
        "__cljn-extend",
        "defmulti",
    ] {
        assert!(!super::is_registration(head), "{head}");
    }
}
