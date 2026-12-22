//! Unit tests for extend_maps.rs.

use super::*;

fn forms(source: &str) -> Vec<SForm> {
    clojure_reader::read_all(0, source).expect("reader")
}

fn expanded(source: &str) -> Option<String> {
    let all = forms(source);
    let arities = protocol_arities(&all);
    let mut counter = 0;
    let out = expand(all.last()?, &arities, &mut counter)?;
    Some(
        out.iter()
            .map(|f| f.node.to_string())
            .collect::<Vec<_>>()
            .join(" "),
    )
}

const PROTOCOLS: &str = "(defprotocol P (m [x]) (n [x] [x y])) (defprotocol Q (q [x]))";

#[test]
fn each_map_entry_becomes_a_definition_and_delegating_arities() {
    let out = expanded(&format!(
        "{PROTOCOLS} (extend String P {{:m f :n (fn [x] x)}} Q {{:q g}})"
    ))
    .expect("rewritten");
    assert_eq!(
        out,
        "(def ^:private __cljn-extend-m-0 f) (def ^:private __cljn-extend-n-1 (fn [x] x)) \
         (extend-type String P (m ([a0] (__cljn-extend-m-0 a0))) \
         (n ([a0] (__cljn-extend-n-1 a0)) ([a0 a1] (__cljn-extend-n-1 a0 a1)))) \
         (def ^:private __cljn-extend-q-2 g) (extend-type String Q (q ([a0] (__cljn-extend-q-2 a0))))"
    );
}

#[test]
fn nil_targets_and_qualified_protocols_are_rewritten() {
    let out = expanded(&format!("{PROTOCOLS} (extend nil a.b/Q {{:q g}})")).expect("rewritten");
    assert!(
        out.contains("(extend-type nil a.b/Q (q ([a0] (__cljn-extend-q-0 a0))))"),
        "{out}"
    );
}

#[test]
fn unsupported_extends_stay_unchanged() {
    assert_eq!(
        expanded("(extend String P {:m f})"),
        None,
        "unknown protocol"
    );
    for source in [
        "(extend String P m)",
        "(extend String P {:zz f})",
        "(extend String P {\"m\" f})",
        "(extend String P)",
        "(extend (class x) P {:m f})",
        "(extend-type String P (m [x] x))",
    ] {
        assert_eq!(expanded(&format!("{PROTOCOLS} {source}")), None, "{source}");
    }
}
