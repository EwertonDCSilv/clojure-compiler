//! Unit tests for case_table.rs against the tables of the JVM `case` macro.

use super::*;

fn clauses(source: &str) -> Vec<Clause> {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    forms
        .chunks_exact(2)
        .map(|pair| (pair[0].clone(), pair[1].clone()))
        .collect()
}

fn table(source: &str) -> Option<Table> {
    let mut collision = |bucket: &[Clause]| {
        let tests: Vec<String> = bucket.iter().map(|(t, _)| t.node.to_string()).collect();
        let text = format!("merged:{}", tests.join(","));
        clojure_span::Spanned::new(Form::sym(&text), bucket[0].0.span)
    };
    build(clauses(source), &mut collision)
}

fn keys(table: &Table) -> Vec<(i64, String, String)> {
    table
        .entries
        .iter()
        .map(|e| (e.key, e.test.node.to_string(), e.then.node.to_string()))
        .collect()
}

fn layout(shift: i64, mask: i64) -> Layout {
    Layout {
        shift,
        mask,
        compact: true,
    }
}

#[test]
fn dense_ints_dispatch_on_their_value() {
    let t = table("2 c 1 b").unwrap();
    assert_eq!(t.layout, layout(0, 0));
    assert_eq!(t.test_type, TestType::Int);
    assert_eq!(
        keys(&t),
        vec![(1, "1".into(), "b".into()), (2, "2".into(), "c".into())]
    );
}

#[test]
fn spread_ints_take_the_first_distinct_shift_and_mask() {
    assert_eq!(table("1 x 100000 y").unwrap().layout, layout(0, 1));
    assert_eq!(table("1 x -7 y 1000000 z").unwrap().layout, layout(5, 3));
    assert_eq!(table("0 z 10000 t").unwrap().layout, layout(4, 1));
}

#[test]
fn keywords_dispatch_on_their_hash() {
    let t = table(":k 1 :j 2").unwrap();
    assert_eq!(t.test_type, TestType::HashIdentity);
    assert_eq!(t.layout, layout(0, 0));
    assert_eq!(keys(&t)[0].0, 1_013_911_026);
    assert!(t.skip_check.is_empty());
}

#[test]
fn mixed_constants_dispatch_on_their_equiv_hash() {
    let t = table("\"s\" 1 :k 2 3 3").unwrap();
    assert_eq!(t.test_type, TestType::HashEquiv);
    assert_eq!(t.layout, layout(5, 3));
    let found: Vec<i64> = t.entries.iter().map(|e| e.key).collect();
    assert_eq!(found, vec![0, 1, 3]);
    let big = table("-5 :n 2147483648 :big").unwrap();
    assert_eq!(
        (big.test_type, big.layout),
        (TestType::HashEquiv, layout(2, 1))
    );
}

#[test]
fn colliding_hashes_merge_into_one_checked_entry() {
    let t = table("\"Aa\" 1 \"BB\" 2").unwrap();
    assert_eq!(
        keys(&t),
        vec![(2112, "2112".into(), "merged:\"Aa\",\"BB\"".into())]
    );
    assert_eq!(t.skip_check, vec![2112]);
}

#[test]
fn more_keys_than_the_widest_mask_make_a_sparse_table() {
    let dense: Vec<i64> = (0..8192).collect();
    assert_eq!(super::layout(&dense), layout(0, 0));
    let spread: Vec<i64> = (0..8193).map(|k| k * 3).collect();
    let chosen = super::layout(&spread);
    assert_eq!(
        chosen,
        Layout {
            shift: 0,
            mask: 0,
            compact: false
        }
    );
}

#[test]
fn repeated_or_unhashed_constants_have_no_table() {
    assert!(table("1 x 1 y").is_none());
    assert!(table("1701411834604692317316873037158841057270N x").is_none());
    assert!(table("").is_none());
}
