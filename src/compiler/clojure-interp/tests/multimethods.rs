//! `defmulti` and `defmethod` in the build-time interpreter (#1090).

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

const SHAPES: &str = "(defmulti area \"doc\" {:m 1} :kind)
                      (defmethod area :square [m] (* (:side m) (:side m)))
                      (defmethod area [:pair 1] [m] :pair)
                      (defmethod area :default [m] [:unknown (:kind m)]) ";

#[test]
fn a_multimethod_dispatches_by_equality_and_falls_back_to_default() {
    assert_eq!(
        ok(&format!("{SHAPES}(area {{:kind :square :side 3}})")),
        "9"
    );
    assert_eq!(ok(&format!("{SHAPES}(area {{:kind [:pair 1]}})")), ":pair");
    assert_eq!(
        ok(&format!("{SHAPES}(area {{:kind :circle}})")),
        "[:unknown :circle]"
    );
}

#[test]
fn a_custom_default_and_several_arguments_dispatch() {
    let source = "(defmulti pick (fn [a b] [a b]) :default :none)
                  (defmethod pick [1 2] [a b] (+ a b))
                  (defmethod pick :none [a b] :fallback)
                  [(pick 1 2) (pick 2 1)]";
    assert_eq!(ok(source), "[3 :fallback]");
}

#[test]
fn a_missing_method_throws_the_jvm_illegal_argument_exception() {
    let source = "(defmulti kind identity) (defmethod kind :a [_] 1)
                  (try (kind :b) (catch IllegalArgumentException e (ex-message e)))";
    assert_eq!(
        ok(source),
        "\"No method in multimethod 'kind' for dispatch value: :b\""
    );
    let uncaught = eval("(defmulti kind identity) (kind :b)").unwrap_err();
    assert_eq!(
        uncaught,
        "No method in multimethod 'kind' for dispatch value: :b"
    );
}

#[test]
fn methods_get_method_and_remove_method_read_and_change_the_table() {
    let source = format!(
        "{SHAPES}[(count (methods area)) ((get-method area :circle) {{:kind :circle}})
                  (do (remove-method area :default) (get-method area :circle))
                  (count (methods area))]"
    );
    assert_eq!(ok(&source), "[3 [:unknown :circle] nil 2]");
}

#[test]
fn a_method_may_have_several_arities() {
    let source = "(defmulti greet (fn [& xs] (count xs)))
                  (defmethod greet 1 ([a] [:one a]) ([a b] :never))
                  (greet :x)";
    assert_eq!(ok(source), "[:one :x]");
}
