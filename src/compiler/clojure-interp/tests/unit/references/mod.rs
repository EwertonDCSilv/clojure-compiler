//! Unit tests for references.rs: atoms, volatiles, delays and futures
//! (#1237).

/// The printed value of `source`, evaluated in a fresh interpreter, with
/// its output.
fn run(source: &str) -> Result<(String, String), String> {
    let mut interp = crate::test_support::with_core().expect("core");
    let value = interp.eval_file("t.clj", source).map_err(|e| e.msg)?;
    Ok((clojure_value::pr_str(&value), interp.take_output()))
}

/// The printed value of `source`.
fn printed(source: &str) -> String {
    run(source).expect("evaluates").0
}

#[test]
fn compare_and_set_compares_by_identity() {
    assert_eq!(
        printed("(def a (atom 5)) [(compare-and-set! a 5 7) (compare-and-set! a 5 9) @a (compare-and-set! (atom [1]) [1] 0)]"),
        "[true false 7 false]"
    );
}

#[test]
fn watches_see_every_change_in_order() {
    let source = "(def a (atom 0)) (def log (atom []))
                  (add-watch a :k (fn [k r o n] (swap! log conj [k (identical? r a) o n])))
                  (reset! a 1) (swap! a + 2) (swap-vals! a inc) (reset-vals! a 0)
                  (compare-and-set! a 9 9) (compare-and-set! a 0 0) (remove-watch a :k) (reset! a 5)
                  @log";
    assert_eq!(
        printed(source),
        "[[:k true 0 1] [:k true 1 3] [:k true 3 4] [:k true 4 0] [:k true 0 0]]"
    );
}

#[test]
fn a_watch_that_throws_leaves_the_new_value() {
    let source =
        "(def d (atom 0)) (add-watch d :boom (fn [_ _ _ n] (throw (ex-info \"boom\" {:n n}))))
                  [(try (reset! d 7) (catch Exception e (ex-data e))) @d]";
    assert_eq!(printed(source), "[{:n 7} 7]");
}

#[test]
fn volatiles_hold_a_value_without_watches() {
    assert_eq!(
        printed("(def v (volatile! [])) (vswap! v conj :x) [@v (vreset! v 0) @v (volatile? v) (volatile? (atom 1))]"),
        "[[:x] 0 0 true false]"
    );
    assert!(run("(add-watch (volatile! 1) :k identity)").is_err());
}

#[test]
fn a_delay_runs_once_at_the_first_deref() {
    let (value, out) = run("(def d (delay (println \"computing\") 42))
                            [(delay? d) (realized? d) @d (force d) (realized? d) (force 7)]")
    .unwrap();
    assert_eq!(value, "[true false 42 42 true 7]");
    assert_eq!(out, "computing\n");
}

#[test]
fn a_future_is_realized_in_the_calling_thread() {
    assert_eq!(
        printed("(def f (future (+ 20 22))) [@f (deref f 10 :timeout) (future? f) (future-done? f) (realized? f) (delay? f)]"),
        "[42 42 true true true false]"
    );
}

#[test]
fn memoize_calls_the_function_once_per_arguments() {
    assert_eq!(
        printed("(def calls (atom 0)) (def f (memoize (fn [x] (swap! calls inc) (* x x)))) [(f 3) (f 3) (f 4) @calls]"),
        "[9 9 16 2]"
    );
}

#[test]
fn an_atom_rejects_a_validator() {
    assert!(run("(atom 1 :validator pos?)").is_err());
}

#[test]
fn promise_delivers_once_even_when_its_value_is_nil() {
    assert_eq!(
        printed("(let [p (promise)] [(realized? p) (deref p 0 :pending)                    (identical? p (deliver p nil)) (deliver p :ignored) (realized? p) @p])"),
        "[false :pending true nil true nil]"
    );
}
