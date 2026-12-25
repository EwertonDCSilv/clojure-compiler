//! Unit tests for expand.rs.

use super::*;

fn expanded(source: &str) -> String {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    expand_all(&forms)
        .iter()
        .map(|form| form.node.to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn expands_conditional_macros() {
    assert_eq!(
        expanded("(when ready (print 1) (print 2))"),
        "(if ready (do (print 1) (print 2)))"
    );
    assert_eq!(expanded("(when-not ready 1)"), "(if ready nil (do 1))");
    assert_eq!(
        expanded("(if-not ready 1 2)"),
        "(if (clojure.core/not ready) 1 2)"
    );
    assert_eq!(
        expanded("(if-not ready 1)"),
        "(if (clojure.core/not ready) 1 nil)"
    );
    assert_eq!(
        expanded("(cond a 1 b 2 :else 3)"),
        "(if a 1 (if b 2 (if :else 3 nil)))"
    );
}

#[test]
fn expands_doto_threading_the_object_and_returning_it() {
    let out = expanded("(doto (mk) (f 1) g)");
    assert!(
        out.starts_with("(clojure.core/let ["),
        "doto binds with let: {out}"
    );
    assert!(
        out.contains("(f __cljn_G_1 1)"),
        "threads object first: {out}"
    );
    assert!(out.contains("(g __cljn_G_1)"), "bare symbol step: {out}");
    assert!(
        out.trim_end().ends_with("__cljn_G_1)"),
        "returns the object: {out}"
    );
}

#[test]
fn expands_boolean_macros_without_double_evaluation() {
    assert_eq!(expanded("(and)"), "true");
    assert_eq!(expanded("(and x)"), "x");
    assert!(expanded("(and (f) (g))").contains("__cljn_and_1"));
    assert_eq!(expanded("(or)"), "nil");
    assert_eq!(expanded("(or x)"), "x");
    assert!(expanded("(or (f) (g))").contains("__cljn_or_1"));
}

#[test]
fn expands_both_threading_directions_and_symbol_steps() {
    assert_eq!(expanded("(-> 5 inc (- 2))"), "(- (inc 5) 2)");
    assert_eq!(
        expanded("(->> xs (map f) (reduce + 0))"),
        "(reduce + 0 (map f xs))"
    );
}

#[test]
fn preserves_quote_and_expands_inside_collections_and_metadata() {
    assert_eq!(expanded("'(when true 1)"), "(quote (when true 1))");
    assert_eq!(expanded("[(when true 1)]"), "[(if true (do 1))]");
    assert_eq!(
        expanded("#{(if-not false 1 2)}"),
        "#{(if (clojure.core/not false) 1 2)}"
    );
    assert_eq!(expanded("{:x (when true 1)}"), "{:x (if true (do 1))}");
    assert_eq!(expanded("^:m (when true 1)"), "^{:m true} (if true (do 1))");
}

#[test]
fn malformed_or_unknown_forms_remain_for_analyzer_diagnostics() {
    assert_eq!(expanded("(cond true)"), "(cond true)");
    assert_eq!(
        expanded("(unknown (when true 1))"),
        "(unknown (if true (do 1)))"
    );
}

#[test]
fn extend_protocol_expands_each_target_without_changing_method_order() {
    assert_eq!(
        expanded("(extend-protocol P nil (value [x] nil) String (value [x] (when x 1)) (label [x] x))"),
        "(extend-type nil P (value [x] nil))\n(extend-type String P (value [x] (if x (do 1))) (label [x] x))"
    );
    assert_eq!(expanded("(extend-protocol P)"), "");
    assert_eq!(expanded("(extend-protocol P nil)"), "(extend-type nil P)");
}

#[test]
fn extend_protocol_preserves_target_and_method_spans() {
    let forms = clojure_reader::read_all(7, "(extend-protocol P nil (value [x] x))").unwrap();
    let Form::List(original) = &forms[0].node else {
        panic!("expected source list");
    };
    let result = expand_all(&forms);
    let Form::List(rewritten) = &result[0].node else {
        panic!("expected expanded list");
    };
    assert_eq!(result[0].span, forms[0].span);
    assert_eq!(rewritten[1].span, original[2].span);
    assert_eq!(rewritten[2].span, original[1].span);
    assert_eq!(rewritten[3].span, original[3].span);
}

#[test]
fn extend_protocol_keeps_quoted_and_malformed_declarations_for_diagnostics() {
    for source in [
        "(quote (extend-protocol P nil (value [x] x)))",
        "(extend-protocol)",
        "(extend-protocol 1 nil (value [x] x))",
        "(extend-protocol P 1 (value [x] x))",
        "(extend-protocol P nil (value))",
        "(extend-protocol P nil ())",
        "(extend-protocol P nil (1 [x] x))",
        "(extend-protocol P nil (value x x))",
        "(extend-protocol P nil (value [x & xs] x))",
        "(extend-protocol P nil (value ([x] x) [y]))",
        "(extend-protocol P nil (value ([x & r] x)))",
        "(extend-protocol P nil (value (x)))",
        "(extend-protocol P nil (value [x] x) false)",
        "[(extend-protocol P nil (value [x] x))]",
    ] {
        assert_eq!(expanded(source), source, "source: {source}");
    }
}

#[test]
fn extend_protocol_accepts_methods_with_several_arities() {
    assert_eq!(
        expanded("(extend-protocol P nil (value ([x] x) ([x y] y)) String (other [s] s))"),
        "(extend-type nil P (value ([x] x) ([x y] y)))\n(extend-type String P (other [s] s))"
    );
}

#[test]
fn let_vector_patterns_bind_a_gensym_then_positional_nth_reads() {
    assert_eq!(
        expanded("(let [[a b] v] (+ a b))"),
        "(let* [__cljn_vec_1 v a (clojure.core/nth __cljn_vec_1 0 nil) b (clojure.core/nth __cljn_vec_1 1 nil)] (+ a b))"
    );
    assert_eq!(expanded("(let [a 1 b a] b)"), "(let [a 1 b a] b)");
}

#[test]
fn let_rest_as_and_nested_patterns_follow_source_order() {
    assert_eq!(
        expanded("(let [[h & t :as all] xs] t)"),
        "(let* [__cljn_vec_1 xs h (clojure.core/nth __cljn_vec_1 0 nil) __cljn_seq_2 (clojure.core/rest __cljn_vec_1) \
         t (if (clojure.core/empty? __cljn_seq_2) nil __cljn_seq_2) all __cljn_vec_1] t)"
    );
    assert_eq!(
        expanded("(let [[& t] xs] t)"),
        "(let* [__cljn_vec_1 xs t (if (clojure.core/empty? __cljn_vec_1) nil (clojure.core/cons (clojure.core/first __cljn_vec_1) (clojure.core/rest __cljn_vec_1)))] t)"
    );
    assert_eq!(
        expanded("(let [[a [b]] v] b)"),
        "(let* [__cljn_vec_1 v a (clojure.core/nth __cljn_vec_1 0 nil) __cljn_vec_2 (clojure.core/nth __cljn_vec_1 1 nil) \
         b (clojure.core/nth __cljn_vec_2 0 nil)] b)"
    );
}

#[test]
fn fn_and_defn_parameters_move_patterns_into_an_inner_let() {
    assert_eq!(
        expanded("(fn [[a] b] a)"),
        "(clojure.core/fn [__cljn_p_1 b] (let* [__cljn_vec_2 __cljn_p_1 a (clojure.core/nth __cljn_vec_2 0 nil)] a))"
    );
    assert_eq!(
        expanded("(defn f \"doc\" ([[a]] a) ([x & [y]] y))"),
        "(clojure.core/defn f \"doc\" ([__cljn_p_1] (let* [__cljn_vec_3 __cljn_p_1 a (clojure.core/nth __cljn_vec_3 0 nil)] a)) \
         ([x & __cljn_p_2] (let* [__cljn_vec_4 __cljn_p_2 y (clojure.core/nth __cljn_vec_4 0 nil)] y)))"
    );
    assert_eq!(expanded("(defn- g [x & xs] xs)"), "(defn- g [x & xs] xs)");
}

#[test]
fn loop_patterns_keep_recur_arity_and_outer_initialization_order() {
    assert_eq!(
        expanded("(loop [[a] v b a] (recur [b] a))"),
        "(let* [__cljn_G_1 v __cljn_vec_2 __cljn_G_1 a (clojure.core/nth __cljn_vec_2 0 nil) b a] \
         (loop* [__cljn_G_1 __cljn_G_1 b b] (let* [__cljn_vec_3 __cljn_G_1 \
         a (clojure.core/nth __cljn_vec_3 0 nil) b b] (recur [b] a))))"
    );
    assert_eq!(expanded("(loop [a 1] (recur a))"), "(loop [a 1] (recur a))");
}

#[test]
fn malformed_quoted_and_associative_patterns_are_not_rewritten() {
    for source in [
        "(let [[a &] v] a)",
        "(let [[a :as] v] a)",
        "(let [{:keys a} m] a)",
        "(let* [[a] v] a)",
        "(fn [[x 1]] x)",
        "(defn f [a :as b] a)",
        "(quote (let [[a] v] a))",
    ] {
        assert_eq!(expanded(source), source, "source: {source}");
    }
}

#[test]
fn map_patterns_expand_in_let_and_fn_parameters() {
    let coerce = |raw: &str| {
        format!(
            "(if (clojure.core/seq? {raw}) (if (clojure.core/next {raw}) (clojure.core/apply \
             clojure.core/array-map {raw}) (if (clojure.core/seq {raw}) (clojure.core/first {raw}) {{}})) {raw})"
        )
    };
    assert_eq!(
        expanded("(let [{:keys [a] :or {a 0} :as m} v] [a m])"),
        format!(
            "(let* [__cljn_seq_1 v __cljn_map_2 {} m __cljn_map_2 a (clojure.core/get __cljn_map_2 :a 0)] [a m])",
            coerce("__cljn_seq_1")
        )
    );
    assert_eq!(
        expanded("(defn f [{:keys [r]}] r)"),
        format!(
            "(clojure.core/defn f [__cljn_p_1] (let* [__cljn_seq_2 __cljn_p_1 __cljn_map_3 {} r (clojure.core/get __cljn_map_3 :r)] r))",
            coerce("__cljn_seq_2")
        )
    );
    assert_eq!(
        expanded("(fn [a & {:keys [b]}] b)")
            .matches("clojure.core/array-map")
            .count(),
        1,
        "keyword arguments after & are coerced"
    );
}

#[test]
fn dissoc_with_several_keys_nests_one_key_calls() {
    assert_eq!(
        expanded("(dissoc m :a :b :c)"),
        "(clojure.core/dissoc (clojure.core/dissoc (clojure.core/dissoc m :a) :b) :c)"
    );
    assert_eq!(expanded("(dissoc m :a)"), "(dissoc m :a)");
    assert_eq!(expanded("(dissoc m)"), "m");
}

#[test]
fn a_local_shadows_a_core_macro_but_not_its_qualified_name() {
    assert_eq!(
        expanded("(let* [when f] (when 1 2) (clojure.core/when 1 2))"),
        "(let* [when f] (when 1 2) (if 1 (do 2)))"
    );
    assert_eq!(expanded("(fn* [and] (and 1 2))"), "(fn* [and] (and 1 2))");
    assert_eq!(expanded("(when 1 2)"), "(if 1 (do 2))");
}

#[test]
fn namespace_exclusions_renames_and_definitions_shadow_core_macros_in_order() {
    assert_eq!(
        expanded(
            "(ns a (:refer-clojure :exclude [when] :rename {cond c}))\n\
             (when 1 2) (c :else 3) (cond 4 5)"
        ),
        "(ns a (:refer-clojure :exclude [when] :rename {cond c}))\n(when 1 2)\n(if :else 3 nil)\n(cond 4 5)"
    );
    assert_eq!(
        expanded("(ns b) (when 1 2) (defn when [a b] (when a b)) (when 3 4)"),
        "(ns b)\n(if 1 (do 2))\n(defn when [a b] (when a b))\n(when 3 4)"
    );
}

#[test]
fn clojure_core_definitions_and_a_later_namespace_keep_the_macros() {
    assert_eq!(
        expanded("(ns clojure.core) (defn when [] 1) (when 1 2) (ns c) (when 3 4)"),
        "(ns clojure.core)\n(defn when [] 1)\n(if 1 (do 2))\n(ns c)\n(if 3 (do 4))"
    );
}

#[test]
fn an_expression_in_operator_position_is_expanded() {
    assert_eq!(expanded("((when 1 2) 3)"), "((if 1 (do 2)) 3)");
}

#[test]
fn extend_protocol_and_defmethod_patterns_expand_into_inner_lets() {
    assert_eq!(
        expanded("(extend-protocol P String (m [s [a]] a))"),
        "(extend-type String P (m [s __cljn_p_1] (let* [__cljn_vec_2 __cljn_p_1 a (clojure.core/nth __cljn_vec_2 0 nil)] a)))"
    );
    assert_eq!(
        expanded("(defmethod m :k [[a]] a)"),
        "(clojure.core/defmethod m :k [__cljn_p_1] (let* [__cljn_vec_2 __cljn_p_1 a (clojure.core/nth __cljn_vec_2 0 nil)] a))"
    );
}

#[test]
fn extend_protocol_keys_methods_by_name_and_takes_a_computed_target() {
    assert_eq!(
        expanded("(extend-protocol P String (user/m [s] s))"),
        "(extend-type String P (m [s] s))"
    );
    assert_eq!(
        expanded("(extend-protocol P (class 1) (m [x] x))"),
        "(clojure.core/extend (class 1) P {:m (clojure.core/fn [x] x)})"
    );
}
