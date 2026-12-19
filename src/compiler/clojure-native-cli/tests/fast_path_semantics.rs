//! Semantic contracts of inline fast paths from the pre-release performance
//! audit (#651).
//!
//! Each fixture exercises the fast path and the values it must hand to the
//! complete runtime slow path. The expected output was produced by
//! Clojure/JVM 1.12.5 from the same fixture, and every program also runs under
//! `CLJN_GC_STRESS=1`.

use std::process::Command;

/// Builds `program` and asserts that it prints `expected` with and without GC
/// stress.
///
/// # Panics
///
/// Panics when the build or a run fails, or the output differs.
fn assert_matches_jvm(name: &str, program: &str, expected: &str) {
    let dir = std::env::temp_dir().join(format!("cljn-fast-path-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.clj"), program).unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(dir.join("main.clj"))
        .arg("-o")
        .arg(dir.join("app"))
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    for stress in ["0", "1"] {
        let run = Command::new(dir.join("app"))
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "stress={stress}: {}",
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(
            String::from_utf8(run.stdout).unwrap(),
            expected,
            "stress={stress}"
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn fixnum_literal_and_dynamic_equality_match_jvm() {
    // #652: `(= x <fixnum literal>)` and `zero?` decide inline; Byte, float,
    // character, nil, string and collection operands keep JVM results.
    assert_matches_jvm(
        "equality",
        include_str!("fixtures/fast_path_semantics/equality.clj"),
        include_str!("fixtures/fast_path_semantics/equality.expected.txt"),
    );
}

#[test]
fn str_reuses_strings_and_keeps_jvm_text() {
    // #653: `(str s)` returns `s`; concatenation still joins surrogate halves
    // at the seam and formats every other value as before.
    assert_matches_jvm(
        "strings",
        include_str!("fixtures/fast_path_semantics/strings.clj"),
        include_str!("fixtures/fast_path_semantics/strings.expected.txt"),
    );
}

#[test]
fn short_vector_literals_keep_order_effects_and_persistence() {
    // #654: literals of up to 32 items are built in one call; evaluation order,
    // a throwing item, aliasing and the 32/33-item tail boundary keep JVM results.
    assert_matches_jvm(
        "vectors",
        include_str!("fixtures/fast_path_semantics/vectors.clj"),
        include_str!("fixtures/fast_path_semantics/vectors.expected.txt"),
    );
}

#[test]
fn interned_keywords_and_inline_text_keep_jvm_identity() {
    // #478/#479: keywords built at run time (`keyword`, EDN, churn under GC) are
    // identical to literals and find map, set and sorted-map entries; text on
    // both sides of the inline limit keeps its length and equality.
    assert_matches_jvm(
        "keywords",
        include_str!("fixtures/fast_path_semantics/keywords.clj"),
        include_str!("fixtures/fast_path_semantics/keywords.expected.txt"),
    );
}

#[test]
fn division_by_positive_power_of_two_preserves_signed_and_boxed_results() {
    assert_matches_jvm(
        "power-two-division",
        include_str!("fixtures/fast_path_semantics/power-two-division.clj"),
        include_str!("fixtures/fast_path_semantics/power-two-division.expected.txt"),
    );
}

#[test]
fn literal_equality_in_branches_preserves_immediate_and_heap_values() {
    assert_matches_jvm(
        "literal-equality-branches",
        r#"(let [xs [0 0N (biginteger 0) (byte 0) 0.0 0M 1N nil false]]
              (prn (map (fn [x] (if (= x 0) :equal :different)) xs))
              (prn (map (fn [x] (if (= 0 x) :equal :different)) xs)))"#,
        "(:equal :equal :equal :equal :different :different :different :different :different)\n(:equal :equal :equal :equal :different :different :different :different :different)\n",
    );
}
