//! Bootstrap support required to evaluate syntax-quote output in user macros.

mod support;

use clojure_interp::{value_to_form, value_to_form_from, GensymCounter, Interp, Origins};
use clojure_span::Span;
use clojure_syntax::{Form, SForm};
use clojure_value::pr_str;
use clojure_value::{List, Value};

/// The printed value of `source`, with its lazy seqs realized.
fn eval(source: &str) -> String {
    let mut interpreter = support::with_core().expect("core");
    let value = interpreter.eval_source("test.clj", source).expect(source);
    pr_str(&interpreter.realize_value(&value).expect(source))
}

#[test]
fn seq_and_variadic_concat_follow_clojure_order_and_nil_rules() {
    assert_eq!(eval("(concat [1 2] [3 4])"), "(1 2 3 4)");
    assert_eq!(eval("(concat (list 1) nil [2] (list 3))"), "(1 2 3)");
    assert_eq!(eval("(concat)"), "()");
    assert_eq!(eval("(seq [1 2])"), "(1 2)");
    assert_eq!(eval("(seq [])"), "nil");
    assert_eq!(eval("(seq nil)"), "nil");
    assert_eq!(eval("(seq \"ab\")"), "(\\a \\b)");
}

#[test]
fn clojure_core_qualified_special_forms_and_macros_evaluate() {
    assert_eq!(
        eval("(clojure.core/apply clojure.core/hash-map [:a 1])"),
        "{:a 1}"
    );
    assert_eq!(
        eval("(clojure.core/let [a 1] (clojure.core/when a (clojure.core/+ a 1)))"),
        "2"
    );
    let expanded = "(clojure.core/seq (clojure.core/concat (clojure.core/list (quote clojure.core/+)) (clojure.core/list 1) (clojure.core/list 2)))";
    assert_eq!(eval(expanded), "(clojure.core/+ 1 2)");
}

#[test]
fn value_to_form_reifies_data_with_the_given_span() {
    let span = Span::new(3, 10, 20);
    let mut interpreter = support::with_core().expect("core");
    let value = interpreter
        .eval_source(
            "t.clj",
            "(list (quote if) true [1 \"s\" \\c 2.5] {:k nil} #{(quote x/y)})",
        )
        .unwrap();
    let form = value_to_form(&value, span).unwrap();
    assert_eq!(
        form.node.to_string(),
        "(if true [1 \"s\" \\c 2.5] {:k nil} #{x/y})"
    );
    assert_eq!(form.span, span);
    let Form::List(items) = &form.node else {
        panic!("list")
    };
    assert!(items.iter().all(|item| item.span == span));
}

#[test]
fn value_to_form_rejects_functions() {
    let mut interpreter = support::with_core().expect("core");
    let function = interpreter.eval_source("t.clj", "(fn [] 1)").unwrap();
    let error = value_to_form(&function, Span::new(0, 0, 0)).unwrap_err();
    assert!(error.contains("função"), "{error}");
    let nested = interpreter.eval_source("t.clj", "[1 (fn [] 1)]").unwrap();
    assert!(value_to_form(&nested, Span::new(0, 0, 0)).is_err());
}

#[test]
fn type_hints_in_syntax_quote_evaluate_through_with_meta() {
    // `^String p#` inside syntax-quote reads as a `clojure.core/with-meta` call (#246).
    assert_eq!(
        eval("(let [f (fn [] `(let [^String p# \"a\"] p#))] (count (f)))"),
        "3"
    );
    assert_eq!(eval("(with-meta [1 2] {:tag (quote String)})"), "[1 2]");
    // Interpreter values carry metadata, as on the JVM (#994).
    assert_eq!(eval("(meta (with-meta [1] {:a 1}))"), "{:a 1}");
}

#[test]
fn array_map_builds_maps_from_alternating_keys_and_values() {
    assert_eq!(eval("(array-map :a 1 :b 2)"), "{:a 1, :b 2}");
    assert_eq!(eval("(array-map)"), "{}");
    assert_eq!(eval("(get (array-map :a 1 :a 2) :a)"), "2");
    let mut interpreter = support::with_core().expect("core");
    let error = interpreter
        .eval_source("t.clj", "(array-map :a)")
        .unwrap_err();
    assert!(error.msg.contains("array-map"), "{}", error.msg);
}

#[test]
fn gensym_returns_fresh_symbols_with_the_jvm_name_shapes() {
    assert_eq!(eval("(symbol? (gensym))"), "true");
    assert_eq!(eval("(= (gensym \"v\") (gensym \"v\"))"), "false");
    let plain = eval("(str (gensym))");
    assert!(plain.starts_with("\"G__"), "{plain}");
    let prefixed = eval("(str (gensym \"logger-\"))");
    assert!(prefixed.starts_with("\"logger-"), "{prefixed}");
    let mut interpreter = support::with_core().expect("core");
    let error = interpreter
        .eval_source("t.clj", "(gensym \"a\" \"b\")")
        .unwrap_err();
    assert!(error.msg.contains("gensym"), "{}", error.msg);
}

#[test]
fn interpreters_sharing_a_gensym_counter_never_repeat_a_name() {
    let counter = GensymCounter::default();
    let mut first = Interp::with_core_and_gensym(counter.clone()).expect("core");
    let mut second = Interp::with_core_and_gensym(counter).expect("core");
    let a = pr_str(&first.eval_source("t.clj", "(gensym \"v\")").unwrap());
    let b = pr_str(&second.eval_source("t.clj", "(gensym \"v\")").unwrap());
    assert_ne!(a, b);
    // Separate counters restart, which is why a build shares one.
    let mut third = support::with_core().expect("core");
    let mut fourth = support::with_core().expect("core");
    let c = pr_str(&third.eval_source("t.clj", "(gensym \"v\")").unwrap());
    let d = pr_str(&fourth.eval_source("t.clj", "(gensym \"v\")").unwrap());
    assert_eq!(c, d);
}

#[test]
fn dissoc_removes_keys_from_maps_and_keeps_nil() {
    assert_eq!(eval("(dissoc {:a 1 :b 2} :a)"), "{:b 2}");
    assert_eq!(eval("(dissoc {:a 1 :b 2 :c 3} :a :c)"), "{:b 2}");
    assert_eq!(eval("(dissoc nil :a)"), "nil");
    assert_eq!(eval("(dissoc {:a 1})"), "{:a 1}");
}

#[test]
fn star_ns_names_the_current_or_assigned_namespace() {
    assert_eq!(eval("(name (ns-name *ns*))"), "\"user\"");
    assert_eq!(eval("(ns my.app) (str *ns*)"), "\"my.app\"");
    let mut interpreter = support::with_core().expect("core");
    interpreter.set_namespace("caller.ns");
    let value = interpreter
        .eval_source("t.clj", "(name (ns-name *ns*))")
        .unwrap();
    assert_eq!(pr_str(&value), "\"caller.ns\"");
}

#[test]
fn build_time_host_configuration_reads_the_environment_only() {
    // Issue #268: macros read configuration while the build runs.
    assert_eq!(eval("(System/getProperty \"any.property\")"), "nil");
    assert_eq!(eval("(clojure.java.io/resource \"missing.edn\")"), "nil");
    assert_eq!(
        eval("(System/getenv \"CLJN_UNSET_VARIABLE_FOR_268\")"),
        "nil"
    );
    assert_eq!(eval("(string? (System/getenv \"PATH\"))"), "true");
    assert_eq!(
        eval("[(Boolean/valueOf \"TRUE\") (Boolean/valueOf \"no\")]"),
        "[true false]"
    );
    assert_eq!(eval("[(boolean? false) (boolean? nil)]"), "[true false]");
    assert_eq!(eval("(when-let [x (get {:a 1} :a)] (inc x))"), "2");
    assert_eq!(eval("(when-let [x nil] :never)"), "nil");
}

#[test]
fn a_def_initialized_from_build_configuration_evaluates() {
    // The shape of io.pedestal.internal/*suppress?* (#268).
    let source = "(defn read-flag [p e] (or (System/getProperty p) (System/getenv e)))
                  (def ^:dynamic *quiet?* (let [v (read-flag \"x.y\" \"CLJN_UNSET_VARIABLE_FOR_268\")]
                                            (if v (Boolean/valueOf v) false)))
                  *quiet?*";
    assert_eq!(eval(source), "false");
}

fn eval_error(source: &str) -> String {
    let mut interpreter = support::with_core().expect("core");
    match interpreter.eval_source("test.clj", source) {
        Ok(value) => panic!("{source} evaluated to {}", pr_str(&value)),
        Err(error) => error.msg,
    }
}

#[test]
fn a_class_member_never_resolves_to_a_namesake_function() {
    // Issue #870: no.en.core defines (defn pow [n x] (Math/pow n x)). The
    // member is the compiled core's `Math/pow` (#1235), never the namesake.
    assert_eq!(eval("(defn pow [n x] (Math/pow n x)) (pow 2 3)"), "8.0");
    assert_eq!(eval("(defn abs [x] (java.lang.Math/abs x)) (abs -5)"), "5");
    let unknown = eval_error("(defn hypot [x] (Math/hypot x 1)) (hypot 1)");
    assert!(
        unknown.contains("membro do host não suportado: Math/hypot"),
        "{unknown}"
    );
    assert_eq!(
        eval("[(java.lang.Boolean/valueOf \"true\") (java.lang.Integer/parseInt \"12\")]"),
        "[true 12]"
    );
    assert_eq!(eval("(Integer/parseInt \"ff\" 16)"), "255");
    let simple = eval_error("(getProperty \"os.name\")");
    assert!(
        simple.contains("símbolo não resolvido: getProperty"),
        "{simple}"
    );
    assert_eq!(eval("(defn twice [x] (* 2 x)) (user/twice 2)"), "4");
}

fn spanned(node: Form, start: u32) -> SForm {
    clojure_span::Spanned::new(node, Span::new(0, start, start + 1))
}

#[test]
fn received_collections_keep_their_spans_through_a_macro_result() {
    let inner = spanned(Form::Vector(vec![spanned(Form::Int(1), 5)]), 4);
    let argument = spanned(Form::List(vec![inner]), 2);
    let mut origins = Origins::default();
    let received = origins.value_of(&argument);
    let call = Span::new(0, 0, 30);
    let result = Value::List(List::from_vec(vec![Value::Int(0), received.clone()]));
    let form = value_to_form_from(&result, call, &origins).unwrap();
    let Form::List(items) = &form.node else {
        panic!("list")
    };
    assert_eq!(form.span, call, "a new collection takes the call span");
    assert_eq!(items[0].span, call);
    assert_eq!(items[1].span, argument.span);
    let Form::List(nested) = &items[1].node else {
        panic!("received list")
    };
    assert_eq!(nested[0].span, Span::new(0, 4, 5));
    assert_eq!(origins.span_of(&Value::Int(1)), None);
    assert_eq!(value_to_form(&received, call).unwrap().span, call);
}

#[test]
fn a_rebuilt_collection_is_not_mistaken_for_a_received_one() {
    let argument = spanned(Form::List(vec![spanned(Form::Int(1), 3)]), 2);
    let mut origins = Origins::default();
    let received = origins.value_of(&argument);
    let Value::List(list) = &received else {
        panic!("list")
    };
    let rebuilt = Value::List(List::from_vec(list.iter().cloned().collect()));
    assert_eq!(origins.span_of(&received), Some(argument.span));
    assert_eq!(origins.span_of(&rebuilt), None);
}

#[test]
fn def_with_a_docstring_binds_the_value_not_the_docstring() {
    assert_eq!(eval("(do (def x \"doc\" #{:a}) x)"), "#{:a}");
    assert_eq!(eval("(do (def ^:private y \"doc\" 2) y)"), "2");
    assert_eq!(eval("(do (def z \"only a value\") z)"), "\"only a value\"");
}

#[test]
fn a_lone_surrogate_half_becomes_its_output_text_in_a_form() {
    let span = Span::new(0, 0, 0);
    let halves = clojure_value::utf16::from_units(&[97, 0xD83D]);
    let joined: String = clojure_value::utf16::unit_chars("😀").into_iter().collect();
    let form = |value: Value| value_to_form(&value, span).unwrap().node;
    assert_eq!(form(Value::str(halves.as_str())), Form::Str("a?".into()));
    assert_eq!(form(Value::str(joined.as_str())), Form::Str("😀".into()));
    let half = clojure_value::utf16::unit_char(0xDE00);
    assert_eq!(form(Value::Char(half)), Form::Char('?'));
    assert_eq!(form(Value::Char('λ')), Form::Char('λ'));
}
