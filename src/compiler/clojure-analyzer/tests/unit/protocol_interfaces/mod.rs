//! Unit tests for protocol_interfaces.rs.

use super::*;

fn expand_source(source: &str) -> Vec<String> {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    expand_interface_targets(&forms)
        .iter()
        .map(|f| f.node.to_string())
        .collect()
}

#[test]
fn an_interface_target_becomes_one_extension_per_inline_implementor() {
    assert_eq!(
        expand_source(
            "(defprotocol F (r [f])) (defrecord A [x] F (r [_] x)) (defrecord B [] F (r [_] 0)) \
             (extend-type types.F E (e [f] (r f)))"
        )[3..],
        [
            "(extend-type A E (e [f] (r f)))",
            "(extend-type B E (e [f] (r f)))"
        ]
    );
}

#[test]
fn a_direct_implementation_keeps_precedence_per_protocol() {
    assert_eq!(
        expand_source(
            "(defprotocol F) (defrecord A [] F) (extend-type A E (e [a] 1)) \
             (extend-type F E (e [f] 2) G (g [f] 3))"
        )[3..],
        ["(extend-type A G (g [f] 3))"]
    );
}

#[test]
fn records_builtins_and_unimplemented_interfaces_are_handled() {
    assert_eq!(
        expand_source(
            "(defprotocol F) (defrecord R []) (extend-type R E (e [r] 1)) \
             (extend-type String E (e [s] 2)) (extend-type F E (e [f] 3))"
        ),
        [
            "(defprotocol F)",
            "(defrecord R [])",
            "(extend-type R E (e [r] 1))",
            "(extend-type String E (e [s] 2))"
        ]
    );
}

#[test]
fn a_record_implementing_only_through_extend_type_is_not_reached() {
    assert_eq!(
        expand_source(
            "(defprotocol F) (defrecord R []) (extend-type R F) (extend-type F E (e [f] 1))"
        )[3..],
        Vec::<String>::new()
    );
}
