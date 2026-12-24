//! Unit tests for the generated-name normalizer (#1192).

use super::*;

#[test]
fn generated_names_are_numbered_by_first_appearance() {
    let jvm =
        "(let* [or__5600__auto__ a] (if or__5600__auto__ or__5600__auto__ (clojure.core/or b)))";
    let native = "(let* [or__17__auto a] (if or__17__auto or__17__auto (clojure.core/or b)))";
    assert_eq!(
        normalize_generated_names(jvm),
        normalize_generated_names(native)
    );
    assert_eq!(
        normalize_generated_names(jvm),
        "(let* [G__1 a] (if G__1 G__1 (clojure.core/or b)))"
    );
}

#[test]
fn every_gensym_shape_is_renamed() {
    assert_eq!(
        normalize_generated_names("[G__12 p__7 vec__7 x__3__auto v__1_0__auto__ G__12]"),
        "[G__1 G__2 G__3 G__4 G__5 G__1]"
    );
    assert!(!is_generated_name("v__1_0_2"));
    assert!(!is_generated_name("v__1_"));
}

#[test]
fn a_real_difference_of_shape_is_not_masked() {
    // The same generated name in two places is not two distinct names.
    let shared = normalize_generated_names("(let* [G__1 1] G__1)");
    let distinct = normalize_generated_names("(let* [G__1 1] G__2)");
    assert_ne!(shared, distinct);
    // Another form or literal stays a difference.
    assert_ne!(
        normalize_generated_names("(recur (clojure.core/inc G__1))"),
        normalize_generated_names("(recur (clojure.core/unchecked-inc G__1))")
    );
    assert_ne!(
        normalize_generated_names("(if a b)"),
        normalize_generated_names("(when a b)")
    );
}

#[test]
fn strings_keywords_and_ordinary_names_are_kept() {
    let text = "\"x__12\" :k__3 \\a my__name n__ 12__3 a__b__4";
    assert_eq!(
        normalize_generated_names(text),
        "\"x__12\" :k__3 \\a my__name n__ 12__3 G__1"
    );
    assert_eq!(
        normalize_generated_names("\"esc \\\" y__1\" z__2"),
        "\"esc \\\" y__1\" G__1"
    );
}

/// Discovers one case of `target` whose manifest ends with `extra` and whose
/// expected stdout is `expected`; the directory lives as long as the guard.
fn case_with(
    target: &str,
    extra: &str,
    expected: &str,
) -> Result<(tempfile::TempDir, crate::Case), String> {
    let suite = tempfile::TempDir::new().expect("temp");
    let directory = suite.path().join("level-b-semantics/test/normalize");
    std::fs::create_dir_all(&directory).expect("case directory");
    let manifest = format!(
        "id = \"b.test.normalize\"\nlevel = \"B\"\narea = \"semantics/test\"\n\
         status = \"active\"\nclass = \"spec\"\ntarget = \"{target}\"\n\
         oracle = \"equal\"\ntimeout_ms = 100\ngc_stress = false\n\
         reason = \"test\"\ntracking = \"test\"\n{extra}"
    );
    std::fs::write(directory.join("case.toml"), manifest).expect("manifest");
    std::fs::write(directory.join("input.clj"), "(prn 1)").expect("input");
    std::fs::write(directory.join("expected.stdout"), expected).expect("expected");
    std::fs::write(directory.join("expected.edn"), "1").expect("expected edn");
    let mut cases = crate::discover_cases(suite.path())?;
    Ok((suite, cases.remove(0)))
}

#[test]
fn the_runner_compares_stdout_up_to_generated_names_only_when_declared() {
    let expected = "(let* [G__10 1] G__10)\n";
    let actual = b"(let* [G__99 1] G__99)\n";
    let (_declared_dir, declared) =
        case_with("build-run", "normalize = [\"generated-names\"]\n", expected)
            .expect("valid case");
    let compare = |case: &crate::Case, bytes: &[u8]| {
        crate::compare_stream(
            case,
            "stdout",
            "expected.stdout",
            "expected.stdout.bin",
            bytes,
            true,
        )
    };
    assert!(compare(&declared, actual).is_ok());
    assert!(compare(&declared, b"(let* [G__99 1] G__98)\n").is_err());
    let (_plain_dir, plain) = case_with("build-run", "", expected).expect("valid case");
    assert!(compare(&plain, actual).is_err());
}

#[test]
fn normalize_is_rejected_outside_build_run_cases() {
    let error =
        case_with("reader", "normalize = [\"generated-names\"]\n", "1\n").expect_err("reader case");
    assert!(
        error.contains("normalize is valid only for build-run cases"),
        "{error}"
    );
}
