//! Unit tests for conditional.rs.

use super::*;

fn expanded(source: &str) -> Option<String> {
    let form = clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0);
    let Form::List(items) = &form.node else {
        panic!("call")
    };
    let Form::Symbol(name) = &items[0].node else {
        panic!("head")
    };
    let mut counter = 0;
    let mut gensym = |prefix: &str| {
        counter += 1;
        format!("{prefix}{counter}")
    };
    expand(&name.name, &items[1..], form.span, &mut gensym).map(|form| form.node.to_string())
}

#[test]
fn binding_conditionals_bind_the_test_once_then_destructure() {
    assert_eq!(
        expanded("(when-let [[a] v] a b)").unwrap(),
        "(clojure.core/let [temp1 v] (clojure.core/when temp1 (clojure.core/let [[a] temp1] a b)))"
    );
    assert_eq!(
        expanded("(if-let [x v] t e)").unwrap(),
        "(clojure.core/let [temp1 v] (if temp1 (clojure.core/let [x temp1] t) e))"
    );
    assert_eq!(
        expanded("(if-some [x v] t)").unwrap(),
        "(clojure.core/let [temp1 v] (if (clojure.core/nil? temp1) nil (clojure.core/let [x temp1] t)))"
    );
    assert_eq!(
        expanded("(when-some [x v] t)").unwrap(),
        "(clojure.core/let [temp1 v] (if (clojure.core/nil? temp1) nil (clojure.core/let [x temp1] t)))"
    );
}

#[test]
fn threading_conditionals_rebind_one_local_per_step() {
    assert_eq!(
        expanded("(cond-> x a f b (g 1))").unwrap(),
        "(clojure.core/let [cond1 x cond1 (if a (clojure.core/-> cond1 f) cond1)] \
         (if b (clojure.core/-> cond1 (g 1)) cond1))"
    );
    assert_eq!(
        expanded("(some->> x f)").unwrap(),
        "(clojure.core/let [some1 x] (if (clojure.core/nil? some1) nil (clojure.core/->> some1 f)))"
    );
    assert_eq!(
        expanded("(cond-> x)").unwrap(),
        "(clojure.core/let [cond1 x] cond1)"
    );
}

#[test]
fn condp_tests_each_clause_and_throws_without_a_default() {
    assert_eq!(
        expanded("(condp = v 1 :a :d)").unwrap(),
        "(clojure.core/let [pred1 = expr2 v] (if (pred1 1 expr2) :a :d))"
    );
    assert_eq!(
        expanded("(condp get k m :>> f)").unwrap(),
        "(clojure.core/let [pred1 get expr2 k] (clojure.core/let [result3 (pred1 m expr2)] (if result3 (f result3) (throw (clojure.core/ex-info (clojure.core/str \"No matching clause: \" expr2) {})))))"
    );
}

#[test]
fn declare_is_nil_and_malformed_calls_stay_unexpanded() {
    assert_eq!(expanded("(declare a b)").unwrap(), "nil");
    for source in [
        "(when-let [a] a)",
        "(when-let a a)",
        "(if-let [a b] 1 2 3)",
        "(cond-> x a)",
        "(condp =)",
        "(some->)",
        "(other x)",
    ] {
        assert_eq!(expanded(source), None, "{source}");
    }
}

#[test]
fn assert_returns_nil_or_throws_the_jvm_message() {
    assert_eq!(
        expanded("(assert (= a 1))").unwrap(),
        "(if (= a 1) nil (throw (clojure.core/ex-info (clojure.core/str \"Assert failed: \" \"(= a 1)\") {:kind :assertion-error})))"
    );
    assert_eq!(
        expanded("(assert ok \"msg\")").unwrap(),
        "(if ok nil (throw (clojure.core/ex-info (clojure.core/str \"Assert failed: \" \"msg\" \"\\n\" \"ok\") {:kind :assertion-error})))"
    );
    assert_eq!(expanded("(assert)"), None);
    assert_eq!(expanded("(assert a b c)"), None);
}

#[test]
fn comment_discards_its_body() {
    assert_eq!(
        expanded("(comment (undefined 1) (def x 2))").unwrap(),
        "nil"
    );
    assert_eq!(expanded("(comment)").unwrap(), "nil");
}

#[test]
fn case_binds_once_and_compares_quoted_constants() {
    assert_eq!(
        expanded("(case e 1 :a (x y) :b :d)").unwrap(),
        "(clojure.core/let [case1 e] (if (clojure.core/= case1 (quote 1)) :a (if (clojure.core/or (clojure.core/= case1 (quote x)) (clojure.core/= case1 (quote y))) :b :d)))"
    );
    assert_eq!(
        expanded("(case e :k 1)").unwrap(),
        "(clojure.core/let [case1 e] (if (clojure.core/= case1 (quote :k)) 1 (throw (clojure.core/ex-info (clojure.core/str \"No matching clause: \" case1) {}))))"
    );
    assert_eq!(expanded("(case)"), None);
}

#[test]
fn delay_and_future_wrap_their_body_in_a_thunk() {
    assert_eq!(
        expanded("(delay (f) 1)").unwrap(),
        "(clojure.core/__cljn-delay (clojure.core/fn [] (f) 1))"
    );
    assert_eq!(
        expanded("(future (f) 2)").unwrap(),
        "(clojure.core/future-call (clojure.core/fn [] (f) 2))"
    );
    assert_eq!(
        expanded("(future)").unwrap(),
        "(clojure.core/future-call (clojure.core/fn []))"
    );
}

#[test]
fn when_first_binds_the_first_item_of_a_non_empty_seq() {
    assert_eq!(
        expanded("(when-first [[k v] m] k v)").unwrap(),
        "(clojure.core/when-let [xs1 (clojure.core/seq m)] \
         (clojure.core/let [[k v] (clojure.core/first xs1)] k v))"
    );
    assert_eq!(expanded("(when-first [x] x)"), None);
    assert_eq!(expanded("(when-first x x)"), None);
    assert_eq!(expanded("(when-first)"), None);
}

#[test]
fn as_thread_rebinds_the_name_to_each_step() {
    assert_eq!(
        expanded("(as-> 1 x (inc x) (* x 2))").unwrap(),
        "(clojure.core/let [x 1 x (inc x)] (* x 2))"
    );
    assert_eq!(
        expanded("(as-> 1 x)").unwrap(),
        "(clojure.core/let [x 1] x)"
    );
    assert_eq!(expanded("(as-> 1)"), None);
}

#[test]
fn lazy_cat_defers_each_collection_with_lazy_seq() {
    assert_eq!(
        expanded("(lazy-cat a (b))").unwrap(),
        "(clojure.core/concat (clojure.core/lazy-seq a) (clojure.core/lazy-seq (b)))"
    );
    assert_eq!(expanded("(lazy-cat)").unwrap(), "(clojure.core/concat)");
}
