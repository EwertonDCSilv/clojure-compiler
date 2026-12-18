//! Unit tests for case_star.rs.

use super::*;

/// The operands of the `case*` call in `source`, with the call's span.
fn call(source: &str) -> (Vec<SForm>, Span) {
    let form = clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0);
    let Form::List(items) = &form.node else {
        panic!("call")
    };
    (items[1..].to_vec(), form.span)
}

fn expanded(source: &str) -> Option<String> {
    let (args, span) = call(source);
    expand("case*", &args, span).map(|f| f.node.to_string())
}

/// Code, message and source text of the E0116 span for `source`.
fn diagnostic(source: &str) -> (String, String, String) {
    let (args, span) = call(source);
    let d = error(&args, span);
    let at = d.span.expect("span");
    let text = source[at.start as usize..at.end as usize].to_string();
    (d.code.to_string(), d.message, text)
}

#[test]
fn entries_become_an_equality_chain_ending_in_the_default() {
    assert_eq!(
        expanded("(case* g 0 0 :d {1 [1 :a], 2 [x :b]} :compact :int)").unwrap(),
        "(if (clojure.core/= g (quote 1)) :a \
         (if (clojure.core/= g (quote x)) :b :d))"
    );
    assert_eq!(
        expanded("(case* g 0 0 (f g) {} :sparse :hash-identity nil)").unwrap(),
        "(f g)"
    );
}

#[test]
fn a_skip_check_bucket_tests_each_constant_of_its_condp() {
    assert_eq!(
        expanded(
            "(case* g 0 1 4 {0 [2112 (clojure.core/condp clojure.core/= g \
             (quote \"Aa\") 1 (quote \"BB\") 2 4)], 1 [:c 3]} :compact :hash-equiv #{0})"
        )
        .unwrap(),
        "(if (clojure.core/= g (quote \"Aa\")) 1 \
         (if (clojure.core/= g (quote \"BB\")) 2 \
         (if (clojure.core/= g (quote :c)) 3 4)))"
    );
}

#[test]
fn other_heads_and_malformed_calls_are_left_alone() {
    let (args, span) = call("(case* g 0 0 :d {} :compact :int)");
    assert!(expand("case", &args, span).is_none());
    assert!(expanded("(case* (f) 0 0 :d {} :compact :int)").is_none());
}

#[test]
fn malformed_case_star_is_e0116_at_the_offending_operand() {
    for (source, message, text) in [
        (
            "(case* g 0 0 :d)",
            "case* requer 7 ou 8 operandos",
            "(case* g 0 0 :d)",
        ),
        (
            "(case* (inc 1) 0 0 :d {} :compact :int)",
            "case*: o primeiro operando deve ser um local",
            "(inc 1)",
        ),
        (
            "(case* g :s 0 :d {} :compact :int)",
            "case*: shift e mask devem ser inteiros",
            ":s",
        ),
        (
            "(case* g 0 0 :d [1 [1 :a]] :compact :int)",
            "case*: imap deve mapear inteiros para [teste resultado]",
            "[1 [1 :a]]",
        ),
        (
            "(case* g 0 0 :d {1 1} :compact :int)",
            "case*: imap deve mapear inteiros para [teste resultado]",
            "1",
        ),
        (
            "(case* g 0 0 :d {} :weird :int)",
            "case*: switch-type deve ser :compact ou :sparse",
            ":weird",
        ),
        (
            "(case* g 0 0 :d {} :compact :weird)",
            "case*: test-type deve ser :int, :hash-equiv ou :hash-identity",
            ":weird",
        ),
        (
            "(case* g 0 0 :d {} :compact :int [0])",
            "case*: skip-check deve ser nil ou um conjunto de chaves",
            "[0]",
        ),
        (
            "(case* g 0 0 :d {0 [7 :x]} :compact :hash-equiv #{0})",
            "case*: entrada em skip-check deve ser (condp = local teste resultado ... default)",
            ":x",
        ),
    ] {
        assert_eq!(
            diagnostic(source),
            ("E0116".to_string(), message.to_string(), text.to_string()),
            "{source}"
        );
    }
}
