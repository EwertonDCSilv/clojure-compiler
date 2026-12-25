//! Build-time transients, `subvec`, `pop` and `clojure.string/capitalize`,
//! which camel-snake-kebab's macro helpers use (#1224). Expected values
//! follow Clojure/JVM 1.12.5.

mod support;

use clojure_value::pr_str;

fn eval(source: &str) -> Result<String, String> {
    let mut interpreter = support::with_core().expect("core");
    interpreter
        .eval_source("test.clj", source)
        .map(|value| pr_str(&value))
        .map_err(|error| error.msg)
}

fn printed(source: &str) -> String {
    eval(source).expect(source)
}

#[test]
fn transients_build_the_persistent_value() {
    let loop_src = "(loop [r (transient []) i 0]
                      (if (< i 3) (recur (conj! r i) (inc i)) (persistent! r)))";
    assert_eq!(printed(loop_src), "[0 1 2]");
    assert_eq!(
        printed("(persistent! (assoc! (transient {}) :a 1 :b 2))"),
        "{:a 1, :b 2}"
    );
    assert_eq!(
        printed("(persistent! (dissoc! (transient {:a 1 :b 2}) :a))"),
        "{:b 2}"
    );
    assert_eq!(
        printed("(persistent! (disj! (transient #{1 2}) 1))"),
        "#{2}"
    );
    assert_eq!(printed("(persistent! (pop! (transient [1 2])))"), "[1]");
    assert_eq!(printed("[(persistent! (conj!)) (conj! [1])]"), "[[] [1]]");
}

#[test]
fn subvec_and_pop_follow_the_jvm() {
    assert_eq!(
        printed("[(subvec [1 2 3] 1) (subvec [1 2 3] 1 2) (subvec [1] 1)]"),
        "[[2 3] [2] []]"
    );
    assert_eq!(
        printed("(let [[a b c] (subvec [:x :y] 0)] [a b c])"),
        "[:x :y nil]"
    );
    for bad in ["(subvec [1] 2)", "(subvec [1 2] 2 1)", "(subvec [1] -1)"] {
        let caught = format!("(try {bad} (catch IndexOutOfBoundsException e :oob))");
        assert_eq!(printed(&caught), ":oob", "{bad}");
    }
    assert_eq!(printed("[(pop [1 2 3]) (pop '(1 2 3))]"), "[[1 2] (2 3)]");
    let metadata =
        "(let [v (with-meta [1 2] {:k 1})] [(meta (pop v)) (meta (persistent! (transient v)))])";
    assert_eq!(printed(metadata), "[{:k 1} nil]");
    let empty = "(try (pop []) (catch IllegalStateException e (ex-message e)))";
    assert_eq!(printed(empty), "\"Can't pop empty vector\"");
}

#[test]
fn capitalize_splits_at_the_first_utf16_unit() {
    let cases = [
        ("\"hELLO\"", "\"Hello\""),
        ("\"a\"", "\"A\""),
        ("\"\"", "\"\""),
        ("\"çÃO\"", "\"Ção\""),
        (":kw", "\":kw\""),
    ];
    for (arg, expected) in cases {
        assert_eq!(
            printed(&format!("(clojure.string/capitalize {arg})")),
            expected,
            "{arg}"
        );
    }
}

#[test]
fn transients_are_distinct_from_their_persistent_collections() {
    assert_eq!(
        printed("(let [t (transient [1])] (conj! t 2) [(count t) (get t 1) (nth t 0) (t 1)])"),
        "[2 2 1 2]"
    );
    assert_eq!(
        printed("(mapv class [(transient []) (transient {}) (transient #{})])"),
        "[clojure.lang.PersistentVector$TransientVector \
          clojure.lang.PersistentArrayMap$TransientArrayMap \
          clojure.lang.PersistentHashSet$TransientHashSet]"
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    );
    let reused = "(let [t (transient [])] (persistent! t) \
                  (try (conj! t 1) (catch IllegalAccessError e (ex-message e))))";
    assert_eq!(printed(reused), "\"Transient used after persistent! call\"");
}

#[test]
fn a_wrong_transient_receiver_throws_the_jvm_exception() {
    let cast = "(try (conj! [] 1) (catch ClassCastException e :cce))";
    assert_eq!(printed(cast), ":cce");
    let npe = "(try (persistent! nil) (catch NullPointerException e (ex-message e)))";
    assert_eq!(
        printed(npe),
        "\"Cannot invoke \\\"clojure.lang.ITransientCollection.persistent()\\\" because \\\"coll\\\" is null\""
    );
}
