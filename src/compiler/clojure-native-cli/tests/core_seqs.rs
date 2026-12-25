//! Compiled-core sequence functions and the `seq?` primitive (#225).
//!
//! The expected output was produced by Clojure/JVM 1.12.5 from the same fixture.

use std::process::Command;

const PROGRAM: &str = include_str!("fixtures/core_seqs/program.clj");
const EXPECTED: &str = include_str!("fixtures/core_seqs/program.expected.txt");

#[test]
fn sequence_functions_match_jvm_output_with_and_without_gc_stress() {
    assert_sequence_output(PROGRAM, EXPECTED);
}

/// A step below 1 repeats the first item and a fractional one counts as the
/// next integer, as `drop` does on the JVM (#1060); a step that is not a
/// number throws when the seq is realized.
#[test]
fn take_nth_steps_follow_the_jvm_drop_loop() {
    assert_sequence_output(
        r#"(doseq [step [0 -1 1.5]]
             (prn (take 3 (take-nth step [1 2 3]))))
           (prn (try (doall (take-nth nil [1 2])) :no-error
                     (catch Exception _ :throws)))"#,
        "(1 1 1)\n(1 1 1)\n(1 3)\n:throws\n",
    );
}

#[test]
fn seq_preserves_deferred_realization_and_cached_results() {
    assert_sequence_output(
        r#"(let [calls (atom 0)
                 xs (filter (fn [x] (swap! calls inc) (even? x)) '(1 2 3 4))]
             (prn @calls)
             (prn (first (seq xs)) @calls)
             (prn (first (seq xs)) @calls)
             (prn (seq (rest xs)) @calls)
             (prn (seq (lazy-seq nil)) (seq (concat nil '(7)))))"#,
        "0\n2 2\n2 2\n(4) 4\nnil (7)\n",
    );
}

#[test]
fn lazy_filter_preserves_callable_predicates_and_empty_inputs() {
    assert_sequence_output(
        r#"(prn (filter #{2 4} [1 2 3 4]))
            (prn (map :x (filter :enabled [{:x 1 :enabled true}
                                          {:x 2 :enabled false}
                                          {:x 3}])))
            (prn (seq (filter nil [])))
            (try (seq (filter nil [1]))
                 (catch Exception e (prn :caught)))"#,
        "(2 4)\n(1)\nnil\n:caught\n",
    );
}

#[test]
fn vector_fast_paths_cover_transient_trie_tail_and_other_collections() {
    assert_sequence_output(
        r#"(let [v (vec (range 100))
                 t (assoc! (transient v) 1 :changed)]
             (prn (nth t 1) (nth t 40) (nth t 99) (count t) (nth v 1))
             (try (nth t 100) (catch IndexOutOfBoundsException e (prn :bounds))))
            (prn (count nil) (count '(1 2)) (count {:a 1}) (count "abc"))"#,
        ":changed 40 99 100 1\n:bounds\n0 2 1 3\n",
    );
}

/// Builds a sequence fixture and checks its output under both GC modes.
fn assert_sequence_output(program: &str, expected: &str) {
    let project = tempfile::tempdir().unwrap();
    let dir = project.path();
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
}
