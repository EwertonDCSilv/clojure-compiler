//! Unit tests for extend_type.rs.

use crate::ast::Ast;

/// The dispatch keys the `RegisterMethod` forms of `source` register, in order.
fn keys(source: &str) -> Vec<String> {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    let program = crate::analyze(&forms).expect("analyzes");
    program
        .main_body
        .iter()
        .filter_map(|ast| match ast {
            Ast::RegisterMethod { key, .. } => Some(match key.as_ref() {
                Ast::Int(code) => code.to_string(),
                Ast::Symbol(class) => class.clone(),
                other => format!("{other:?}"),
            }),
            _ => None,
        })
        .collect()
}

const PROTOCOL: &str = "(defprotocol P (p [x]))";

#[test]
fn native_numbers_have_their_own_keys() {
    let source = format!(
        "{PROTOCOL} (extend-protocol P Double (p [x] 1) clojure.lang.Ratio (p [x] 2)
                       clojure.lang.BigInt (p [x] 3) java.math.BigInteger (p [x] 4)
                       java.math.BigDecimal (p [x] 5) java.util.UUID (p [x] 6))"
    );
    assert_eq!(
        keys(&source),
        ["1028", "1023", "1021", "1022", "1024", "java.util.UUID"]
    );
}

#[test]
fn an_interface_registers_every_native_type_that_implements_it() {
    let source = format!(
        "{PROTOCOL} (extend-protocol P clojure.lang.Named (p [x] 1)
                       java.lang.CharSequence (p [x] 2) java.util.Collection (p [x] 3))"
    );
    assert_eq!(
        keys(&source),
        ["1004", "1012", "1001", "1013", "1002", "1005", "1007"]
    );
}

#[test]
fn a_class_without_native_values_registers_nothing_and_skips_its_body() {
    // The bodies call members the registry lacks; they are never analyzed.
    let source = format!(
        "{PROTOCOL} (extend-protocol P java.lang.Short (p [x] (.shortValue x))
                       java.util.concurrent.atomic.AtomicInteger (p [x] (.intValue x))
                       Long (p [x] 9))"
    );
    assert_eq!(keys(&source), ["1000"]);
}

#[test]
fn an_emulated_instant_dispatches_by_its_class_name() {
    let source = format!("{PROTOCOL} (extend-protocol P java.time.Instant (p [x] 1))");
    assert_eq!(keys(&source), ["java.time.Instant"]);
}

#[test]
fn an_emulated_sql_date_dispatches_apart_from_util_date() {
    let source =
        format!("{PROTOCOL} (extend-protocol P java.sql.Date (p [x] 1) java.util.Date (p [x] 2))");
    assert_eq!(keys(&source), ["java.sql.Date", "java.util.Date"]);
}

#[test]
fn an_unknown_class_or_method_is_still_a_diagnostic() {
    let forms =
        clojure_reader::read_all(0, &format!("{PROTOCOL} (extend-type Missing P (q [x] x))"))
            .expect("reader");
    let diagnostics = crate::analyze(&forms).unwrap_err();
    let messages: Vec<_> = diagnostics
        .items
        .iter()
        .map(|d| d.message.as_str())
        .collect();
    assert_eq!(messages, ["método de protocolo desconhecido: q"]);
}

#[test]
fn a_marker_protocol_registers_true_for_each_extended_class() {
    let source = "(defprotocol M \"A marker.\") (defrecord R [])
                  (extend-type R M) (extend-protocol M Long String)";
    let forms = clojure_reader::read_all(0, source).expect("reader");
    let program = crate::analyze(&forms).expect("analyzes");
    let marks: Vec<_> = program
        .main_body
        .iter()
        .filter_map(|ast| match ast {
            Ast::RegisterMethod { impl_fn, key, .. } => Some((impl_fn.as_ref(), key.as_ref())),
            _ => None,
        })
        .collect();
    assert_eq!(marks.len(), 3);
    assert!(marks
        .iter()
        .all(|(value, _)| matches!(value, Ast::Bool(true))));
    assert!(matches!(marks[1].1, Ast::Int(1000)));
}

#[test]
fn a_protocol_with_methods_is_not_a_marker() {
    // Naming `P` registers only its method; satisfying `P` takes an implementation.
    assert_eq!(
        keys(&format!("{PROTOCOL} (extend-type Long P (p [x] 1))")),
        ["1000"]
    );
    let forms =
        clojure_reader::read_all(0, &format!("{PROTOCOL} (satisfies? P 1)")).expect("reader");
    assert!(crate::analyze(&forms).is_ok());
}

#[test]
fn character_extensions_register_the_native_character_key() {
    let source = format!(
        "{PROTOCOL} (extend-type Character P (p [x] 1))
                    (extend-type java.lang.Character P (p [x] 2))"
    );
    assert_eq!(keys(&source), ["1026", "1026"]);
}
