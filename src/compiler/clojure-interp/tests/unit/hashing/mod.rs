//! Unit tests for primitives/hashing.rs: every expected value is the
//! pinned JVM Clojure's `(hash x)`.

use clojure_value::{hasheq, Value};

fn printed(src: &str) -> String {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    clojure_value::pr_str(&it.eval_source("test", src).expect("deve avaliar"))
}

fn hashed(src: &str) -> String {
    printed(&format!("(hash {src})"))
}

fn assert_hashes(cases: &[(&str, i32)]) {
    for (src, expected) in cases {
        assert_eq!(hashed(src), expected.to_string(), "(hash {src})");
    }
}

#[test]
fn scalars_hash_like_the_jvm() {
    assert_hashes(&[
        ("nil", 0),
        ("true", 1231),
        ("false", 1237),
        ("\\a", 97),
        ("1.5", 1073217536),
        ("-0.0", 0),
        ("0.0", 0),
    ]);
    assert_eq!(hasheq(&Value::Float(f64::NAN)), 2146959360);
    assert_eq!(hasheq(&Value::Float(f64::INFINITY)), 2146435072);
}

#[test]
fn integers_hash_with_murmur3_hash_long() {
    assert_hashes(&[
        ("0", 0),
        ("1", 1392991556),
        ("-1", 1651860712),
        ("Long/MAX_VALUE", -2106506049),
        ("Long/MIN_VALUE", 1366273829),
        ("5N", 1740791543),
        ("1267650600228229401496703205376N", 476656),
        ("-1267650600228229401496703205376N", -476656),
    ]);
    assert_eq!(hasheq(&Value::Int(0)), 0);
}

#[test]
fn strings_symbols_and_keywords_hash_like_the_jvm() {
    assert_hashes(&[
        ("\"\"", 0),
        ("\"abc\"", 74834163),
        ("\"abcd\"", 946207298),
        ("\"é日本\"", -781683988),
        ("'x", -555367584),
        ("'abc", 408495850),
        ("'a/b", -1172211204),
        (":k", -2146297393),
        (":a/b", 1482224565),
    ]);
}

#[test]
fn collections_hash_ordered_or_unordered() {
    assert_hashes(&[
        ("[]", -2017569654),
        ("()", -2017569654),
        ("[1 2]", 156247261),
        ("'(1 2)", 156247261),
        ("{}", -15128758),
        ("{:a 1}", 1772842048),
        ("{:a 1 :b 2}", 161871944),
        ("{:b 2 :a 1}", 161871944),
        ("#{}", -15128758),
        ("#{1 2 3}", 439094965),
        ("(range 3)", -1475093015),
        ("(lazy-seq (cons 0 (lazy-seq (list 1 2))))", -1475093015),
        ("[[1] #{:x}]", 381693397),
        ("(with-meta [1 2] {:m true})", 156247261),
    ]);
}

#[test]
fn identity_values_hash_alike_only_with_themselves() {
    assert_eq!(printed("(let [a (atom 1)] (= (hash a) (hash a)))"), "true");
    assert_eq!(printed("(let [f (fn [] 1)] (= (hash f) (hash f)))"), "true");
}

#[test]
fn sets_hold_their_items_in_the_jvm_hash_order() {
    assert_eq!(printed("#{1 2 3}"), "#{1 3 2}");
    assert_eq!(printed("(hash-set 3 2 1)"), "#{1 3 2}");
    assert_eq!(printed("(conj #{1 2} 3)"), "#{1 3 2}");
    assert_eq!(printed("(set [:c :b :a 1 nil])"), "#{nil 1 :c :b :a}");
    assert_eq!(printed("'#{1 2 3}"), "#{1 3 2}");
    assert_eq!(printed("(seq (disj #{1 2 3 4} 4))"), "(1 3 2)");
}

#[test]
fn runtime_hasheq_operations_rebuild_the_collection_hashes() {
    let source = "(let [ordered (__cljn-hasheq 1 (__cljn-hasheq 1 1 (hash 1)) (hash 2))
                        unordered (__cljn-hasheq 2 (__cljn-hasheq 2 0 (hash 1)) (hash 2))
                        a (atom 1)]
                    [(= (hash [1 2]) (__cljn-hasheq 3 ordered 2))
                     (= (hash #{1 2}) (__cljn-hasheq 3 unordered 2))
                     (= (hash \"a\") (__cljn-hasheq 0 \"a\" nil))
                     (= (__cljn-hasheq 4 a nil) (__cljn-hasheq 4 a nil))
                     (__cljn-hasheq 1 -1 0) (__cljn-hasheq 2 2147483647 1)])";
    assert_eq!(printed(source), "[true true true true -31 -2147483648]");
}
