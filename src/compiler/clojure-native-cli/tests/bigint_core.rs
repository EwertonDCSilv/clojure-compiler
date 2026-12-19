//! Compiled `clojure.lang.BigInt` and `java.math.BigInteger` values built by
//! the internal constructor `__cljn-bigint-parse` (ADR-0027, #909): printing,
//! `+ - *` across limb boundaries and with Longs, `=`/`hash`/`compare` with
//! Longs, collection keys and `class` (#909); `quot`, `rem` and `mod` with
//! Knuth's algorithm D, "Divide by zero" and text in every radix through
//! `__cljn-integer-to-string` (#910); `bigint`, `biginteger`, the promoting
//! operators, double contagion, comparisons and predicates (#911). The
//! expected outputs were produced by
//! Clojure 1.12.5 on OpenJDK 21 with `big` defined as
//! `(bigint (java.math.BigInteger. s))` and the radix text as
//! `(.toString (biginteger n) radix)`. Every program also runs under
//! `CLJN_GC_STRESS=1`.

use std::path::Path;
use std::process::Command;

/// Builds `source` into `dir` and returns the stdout of the binary, asserting
/// that it succeeds with and without GC stress and prints the same text.
fn build_and_run_stressed(dir: &Path, source: &str) -> String {
    let input = dir.join("main.clj");
    let binary = dir.join("app");
    std::fs::write(&input, source).unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .args([
            "build",
            input.to_str().unwrap(),
            "-o",
            binary.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let outputs: Vec<String> = ["0", "1"]
        .iter()
        .map(|stress| {
            let run = Command::new(&binary)
                .env("CLJN_GC_STRESS", stress)
                .output()
                .unwrap();
            assert!(run.status.success(), "{run:?}");
            String::from_utf8(run.stdout).unwrap()
        })
        .collect();
    assert_eq!(outputs[0], outputs[1], "GC stress changed the output");
    outputs[0].clone()
}

#[test]
fn zero_predicate_preserves_numeric_representations() {
    let dir = tempfile::tempdir().unwrap();
    let out = build_and_run_stressed(
        dir.path(),
        r#"(prn (map zero? [0 1 -1 (byte 0) (byte -1) 0N 2N
                            (biginteger 0) 1/2 0.0 -0.0 ##NaN
                            0.000M 1E-1000M nil false Long/MIN_VALUE]))"#,
    );
    assert_eq!(out, "(true false false true false true false true false true true false true false false false false)\n");
}

#[test]
fn bigint_values_print_compute_and_compare_as_on_the_jvm() {
    let dir = tempfile::tempdir().unwrap();
    let out = build_and_run_stressed(dir.path(), include_str!("fixtures/bigint_core/program.clj"));
    assert_eq!(out, include_str!("fixtures/bigint_core/expected.txt"));
}

#[test]
fn bigint_parse_reads_signed_radix_text_and_rejects_malformed_text() {
    let dir = tempfile::tempdir().unwrap();
    let out = build_and_run_stressed(
        dir.path(),
        r#"(prn (__cljn-bigint-parse "ff" 16 false) (__cljn-bigint-parse "-zz" 36 true)
     (__cljn-bigint-parse "-101" 2 false) (__cljn-bigint-parse "00042" 10 false))
(prn (__cljn-bigint-parse "12x" 10 false) (__cljn-bigint-parse "" 10 false)
     (__cljn-bigint-parse "-" 10 false) (__cljn-bigint-parse "19" 8 false)
     (__cljn-bigint-parse " 1" 10 false))
"#,
    );
    assert_eq!(out, "255N -1295 -5N 42N\nnil nil nil nil nil\n");
}

#[test]
fn bigint_division_and_radix_text_match_the_jvm() {
    let dir = tempfile::tempdir().unwrap();
    let out = build_and_run_stressed(
        dir.path(),
        include_str!("fixtures/bigint_division/program.clj"),
    );
    assert_eq!(out, include_str!("fixtures/bigint_division/expected.txt"));
}

#[test]
fn bigint_coercion_promotion_and_contagion_match_the_jvm() {
    let dir = tempfile::tempdir().unwrap();
    let out = build_and_run_stressed(
        dir.path(),
        include_str!("fixtures/bigint_promotion/program.clj"),
    );
    assert_eq!(out, include_str!("fixtures/bigint_promotion/expected.txt"));
}

#[test]
fn ratio_division_contagion_and_printing_match_the_jvm() {
    let dir = tempfile::tempdir().unwrap();
    let out = build_and_run_stressed(dir.path(), include_str!("fixtures/ratio/program.clj"));
    assert_eq!(out, include_str!("fixtures/ratio/expected.txt"));
}

/// #914: `bigdec`, BigDecimal arithmetic with the JVM's scale rules, exact
/// division, contagion, ordering, printing and the parse errors match the
/// Clojure 1.12.5/JDK 21 oracle output, under GC stress.
#[test]
fn bigdec_scale_arithmetic_and_printing_match_the_jvm() {
    let dir = tempfile::tempdir().unwrap();
    let out = build_and_run_stressed(dir.path(), include_str!("fixtures/bigdec/program.clj"));
    assert_eq!(out, include_str!("fixtures/bigdec/expected.txt"));
}

/// #917: the emulated `BigInteger` constructors and members, `BigInt/fromBigInteger`,
/// `Numbers/reduceBigInt` and `(BigDecimal. s)` that tools.reader and rewrite-clj
/// use match the Clojure 1.12.5/JDK 21 oracle output, under GC stress.
#[test]
fn emulated_big_number_interop_matches_the_jvm() {
    let dir = tempfile::tempdir().unwrap();
    let out = build_and_run_stressed(
        dir.path(),
        include_str!("fixtures/bigint_interop/program.clj"),
    );
    assert_eq!(out, include_str!("fixtures/bigint_interop/expected.txt"));
}
