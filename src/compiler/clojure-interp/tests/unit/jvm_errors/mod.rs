//! Unit tests for jvm_errors.rs: interpreter errors that a `catch` sees as
//! the JVM's exceptions (#1282). Expected texts are the pinned JVM's.

fn eval(src: &str) -> Result<String, String> {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    it.eval_source("test", src)
        .map(|value| clojure_value::pr_str(&value))
        .map_err(|error| error.msg)
}

const CAUGHT: &str = "(defn t [f & args]
                        (try (apply f args)
                             (catch Throwable e [(.getName (class e)) (.getMessage e)])))";

fn caught(call: &str) -> String {
    eval(&format!("(ns demo.app) {CAUGHT} {call}")).expect("deve avaliar")
}

#[test]
fn a_function_called_with_a_wrong_arity_throws_an_arity_exception() {
    assert_eq!(
        caught("(defn two [a b] a) (t two 1)"),
        "[\"clojure.lang.ArityException\" \"Wrong number of args (1) passed to: demo.app/two\"]"
    );
    assert_eq!(
        caught("(defn more [a & r] a) (t more)"),
        "[\"clojure.lang.ArityException\" \"Wrong number of args (0) passed to: demo.app/more\"]"
    );
    assert_eq!(
        eval("(try ((fn [x] x)) (catch IllegalArgumentException _ :iae))").unwrap(),
        ":iae"
    );
}

#[test]
fn data_called_with_a_wrong_arity_names_itself_or_its_class() {
    assert_eq!(
        caught("[(t :k {} 2 3) (t {:a 1} :b 9 8) (t #{1}) (t [1] 0 1) (t 'a)]"),
        "[[\"clojure.lang.ArityException\" \"Wrong number of args (3) passed to: :k\"] \
         [\"clojure.lang.ArityException\" \"Wrong number of args (3) passed to: clojure.lang.PersistentArrayMap\"] \
         [\"clojure.lang.ArityException\" \"Wrong number of args (0) passed to: clojure.lang.PersistentHashSet\"] \
         [\"clojure.lang.ArityException\" \"Wrong number of args (2) passed to: clojure.lang.PersistentVector\"] \
         [\"clojure.lang.ArityException\" \"Wrong number of args (0) passed to: clojure.lang.Symbol\"]]"
    );
}

#[test]
fn an_uncaught_arity_error_keeps_the_interpreter_diagnostic() {
    let error = eval("(defn one [a] a) (one)").unwrap_err();
    assert_eq!(error, "aridade errada: one recebeu 0 args");
}

#[test]
fn keywords_and_symbols_look_up_with_a_default() {
    assert_eq!(
        eval("[(:k {} 2) (:k {:k 1} 2) ('a {'a 1}) ('a {} 3)]").unwrap(),
        "[2 1 1 3]"
    );
}

#[test]
fn natives_given_a_wrong_receiver_throw_the_jvm_type_error() {
    let outcome = "(defn outcome [f]
                     (try (f)
                          (catch ClassCastException e [:cce (.getMessage e)])
                          (catch NullPointerException e [:npe (.getMessage e)])
                          (catch IllegalArgumentException e [:iae (.getMessage e)])
                          (catch UnsupportedOperationException e [:uoe (.getMessage e)])))";
    let run = |call: &str| eval(&format!("{outcome} (outcome #({call}))")).expect("deve avaliar");
    assert_eq!(
        run("name nil"),
        "[:npe \"Cannot invoke \\\"clojure.lang.Named.getName()\\\" because \\\"x\\\" is null\"]"
    );
    assert_eq!(
        run("count 1"),
        "[:uoe \"count not supported on this type: Long\"]"
    );
    assert_eq!(
        run("keys 1"),
        "[:iae \"Don't know how to create ISeq from: java.lang.Long\"]"
    );
    assert!(run("conj :k 1").starts_with(
        "[:cce \"class clojure.lang.Keyword cannot be cast to class clojure.lang.IPersistentCollection"
    ));
}

#[test]
fn an_uncaught_type_error_keeps_the_interpreter_diagnostic() {
    assert_eq!(
        eval("(name nil)").unwrap_err(),
        "name requer keyword, símbolo ou string"
    );
}

#[test]
fn arithmetic_bit_and_pattern_failures_throw_the_jvm_exception() {
    let message = |call: &str| caught(&format!("(t (fn [] {call}))"));
    assert!(message("(/ 2 \\a)").starts_with(
        "[\"java.lang.ClassCastException\" \"class java.lang.Character cannot be cast to class java.lang.Number"
    ));
    assert_eq!(
        message("(bit-and 3 \"x\")"),
        "[\"java.lang.IllegalArgumentException\" \"bit operation not supported for: class java.lang.String\"]"
    );
    assert_eq!(
        message("(int 2147483648)"),
        "[\"java.lang.ArithmeticException\" \"integer overflow\"]"
    );
    assert!(
        message("(re-pattern \"(a\")").starts_with("[\"java.util.regex.PatternSyntaxException\"")
    );
    assert!(message("(re-pattern \"a{2,1}\")")
        .starts_with("[\"java.util.regex.PatternSyntaxException\""));
}
