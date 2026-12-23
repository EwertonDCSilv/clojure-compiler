//! Parameter and `let` destructuring in the bootstrap interpreter (#245).
//!
//! Build-time user macros run in this interpreter, so macros such as Pedestal's
//! `deprecated` (`[label & {:keys [in noun]}]`) and `with-split-path`
//! (`[path [path-term remaining-path] & body]`) need it. Expected values were
//! produced by Clojure/JVM 1.12.5 from the same forms.

use clojure_interp::Interp;
use clojure_value::pr_str;

fn eval(source: &str) -> String {
    let mut interpreter = Interp::with_core().expect("core");
    pr_str(&interpreter.eval_source("test.clj", source).expect(source))
}

fn eval_error(source: &str) -> String {
    let mut interpreter = Interp::with_core().expect("core");
    match interpreter.eval_source("test.clj", source) {
        Ok(value) => panic!("{source} devolveu {}", pr_str(&value)),
        Err(error) => error.msg,
    }
}

#[test]
fn vector_parameters_bind_positions_rest_and_whole_value() {
    assert_eq!(
        eval("(defn f [[a b] c] (list a b c)) (f [1 2] 3)"),
        "(1 2 3)"
    );
    assert_eq!(
        eval("((fn [[a & more :as all]] [a more all]) [1 2 3])"),
        "[1 (2 3) [1 2 3]]"
    );
    assert_eq!(eval("((fn [[a b c]] [a b c]) [1])"), "[1 nil nil]");
    assert_eq!(eval("((fn [[a]] a) nil)"), "nil");
    assert_eq!(eval("((fn [[a [b c]]] [a b c]) [1 [2 3]])"), "[1 2 3]");
    assert_eq!(eval("((fn [[a & more]] [a more]) [1])"), "[1 nil]");
}

#[test]
fn map_patterns_read_keys_strings_symbols_and_defaults() {
    assert_eq!(
        eval("(let [{:keys [x y] :or {y 5} :as m} {:x 1}] [x y m])"),
        "[1 5 {:x 1}]"
    );
    assert_eq!(
        eval("(let [{:strs [s] :syms [t]} {\"s\" 1 (quote t) 2}] [s t])"),
        "[1 2]"
    );
    assert_eq!(
        eval("(let [{a :a {b :b} :n} {:a 1 :n {:b 2}}] [a b])"),
        "[1 2]"
    );
    assert_eq!(eval("(let [{:keys [a] :or {a 9}} {:a nil}] a)"), "nil");
    assert_eq!(eval("(let [{:keys [a/b]} {:a/b 3}] b)"), "3");
    assert_eq!(eval("(let [{:keys [a]} nil] a)"), "nil");
    assert_eq!(eval("(let [[a b] [1 2] c (+ a b)] [a b c])"), "[1 2 3]");
}

#[test]
fn map_rest_parameter_binds_keyword_arguments() {
    assert_eq!(
        eval("((fn [label & {:keys [in noun]}] [label in noun]) :l :in \"x\" :noun \"y\")"),
        "[:l \"x\" \"y\"]"
    );
    assert_eq!(eval("((fn [l & {:keys [in]}] [l in]) :l)"), "[:l nil]");
    assert_eq!(eval("((fn [& {:keys [a]}] a) {:a 1})"), "1");
}

#[test]
fn recur_rebinds_a_destructured_parameter() {
    assert_eq!(
        eval("((fn [[n acc]] (if (zero? n) acc (recur [(dec n) (* acc n)]))) [5 1])"),
        "120"
    );
}

#[test]
fn malformed_patterns_and_odd_keyword_arguments_are_rejected() {
    assert!(eval_error("(let [[a :as] [1]] a)").contains("destructuring"));
    assert!(eval_error("(let [{:keys a} {}] a)").contains(":keys"));
    assert!(eval_error("((fn [1] 1) 2)").contains("destructuring"));
    // The JVM rejects odd keyword arguments too, with a seq-coercion message.
    assert!(!eval_error("((fn [& {:keys [a]}] a) :a 1 :b)").is_empty());
}
