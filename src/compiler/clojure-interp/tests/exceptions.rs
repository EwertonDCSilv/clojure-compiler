//! `throw`, `try`/`catch`/`finally` and exception values in the build-time
//! interpreter (#921).

use clojure_interp::Interp;
use clojure_value::pr_str;

fn eval(source: &str) -> Result<String, String> {
    let mut interpreter = Interp::with_core().expect("core");
    interpreter
        .eval_source("test.clj", source)
        .map(|value| pr_str(&value))
        .map_err(|error| error.msg)
}

fn ok(source: &str) -> String {
    eval(source).expect(source)
}

#[test]
fn a_thrown_exception_is_caught_by_its_class_or_a_superclass() {
    assert_eq!(
        ok("(try (throw (IllegalArgumentException. \"bad\")) (catch IllegalArgumentException e (ex-message e)))"),
        "\"bad\""
    );
    assert_eq!(
        ok("(try (throw (IllegalStateException. \"s\")) (catch RuntimeException e :runtime))"),
        ":runtime"
    );
    assert_eq!(
        ok("(try (throw (java.lang.Exception. \"x\")) (catch Throwable e :any))"),
        ":any"
    );
}

#[test]
fn the_first_matching_catch_clause_wins_and_others_rethrow() {
    let source = "(try (throw (ex-info \"m\" {:k 1}))
                    (catch IllegalArgumentException e :iae)
                    (catch clojure.lang.ExceptionInfo e [(ex-message e) (ex-data e)])
                    (catch Exception e :exception))";
    assert_eq!(ok(source), "[\"m\" {:k 1}]");
    let unmatched =
        "(try (throw (IllegalStateException. \"s\")) (catch IllegalArgumentException e :no))";
    assert_eq!(eval(unmatched), Err("s".to_string()));
}

#[test]
fn finally_runs_on_success_and_on_failure_without_changing_the_result() {
    let source = "(do (def log (atom []))
                      [(try :ok (finally (swap! log conj :a)))
                       (try (throw (Exception. \"x\")) (catch Exception e :caught) (finally (swap! log conj :b)))
                       @log])";
    assert_eq!(ok(source), "[:ok :caught [:a :b]]");
    let escaping =
        "(do (def log (atom 0)) (try (throw (Exception. \"out\")) (finally (reset! log 1))))";
    assert_eq!(eval(escaping), Err("out".to_string()));
}

#[test]
fn an_interpreter_error_is_caught_as_a_runtime_exception() {
    assert_eq!(
        ok("(try (undefined-fn 1) (catch Exception e :caught))"),
        ":caught"
    );
    assert_eq!(
        ok("(try (undefined-fn 1) (catch RuntimeException e (string? (ex-message e))))"),
        "true"
    );
}

#[test]
fn ex_info_carries_data_and_cause() {
    let source = "(let [cause (Exception. \"root\")
                        e (ex-info \"top\" {:a 1} cause)]
                    [(ex-message e) (ex-data e) (ex-message (ex-cause e)) (ex-data cause)])";
    assert_eq!(ok(source), "[\"top\" {:a 1} \"root\" nil]");
    assert_eq!(ok("(ex-message (Exception.))"), "nil");
}

#[test]
fn throw_rejects_a_value_that_is_not_an_exception() {
    let error = eval("(throw :oops)").unwrap_err();
    assert!(error.contains("throw"), "{error}");
}

#[test]
fn a_catch_naming_an_unknown_class_is_an_error() {
    let error = eval("(try 1 (catch NoSuchThing e 2))").unwrap_err();
    assert!(error.contains("NoSuchThing"), "{error}");
}

#[test]
fn recur_crosses_a_try_inside_a_loop_body() {
    assert_eq!(
        ok("(loop [n 3 acc 0] (if (zero? n) acc (recur (dec n) (try (+ acc n) (catch Exception e 0)))))"),
        "6"
    );
}
