//! Unit tests for reified.rs.

use clojure_value::pr_str;

fn printed(src: &str) -> String {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    it.eval_source("test", src)
        .map(|value| pr_str(&value))
        .expect("deve avaliar")
}

const BOX: &str = "(defn box [items]
  (reify clojure.lang.Counted (count [_] (+ 100 (count items)))
         clojure.lang.ILookup (valAt [_ k] [:one k]) (valAt [_ k d] [:two k d])
         clojure.lang.Indexed (nth [_ i] [:nth i]) (nth [_ i d] [:nth i d])
         clojure.lang.Seqable (seq [_] (seq items))
         clojure.lang.IDeref (deref [_] :deref)
         Object (toString [_] \"box!\")))";

#[test]
fn core_natives_call_the_reified_methods() {
    let src = format!(
        "{BOX} (let [b (box [1 2])]
           [(count b) (get b :k) (get b :k 0) (nth b 1) (nth b 1 0) (seq b) @b (str \"<\" b \">\")])"
    );
    assert_eq!(
        printed(&src),
        "[102 [:one :k] [:two :k 0] [:nth 1] [:nth 1 0] (1 2) :deref \"<box!>\"]"
    );
}

#[test]
fn a_reified_ifn_is_called_with_its_invoke_or_apply_to_method() {
    let src = "[((reify clojure.lang.IFn (invoke [_ a] [:invoke a])) 1)
                ((reify clojure.lang.IFn (applyTo [_ args] [:apply args])) 1 2)]";
    assert_eq!(printed(src), "[[:invoke 1] [:apply (1 2)]]");
}

#[test]
fn hash_equality_and_instance_checks_use_the_sections() {
    let src = "(let [p (reify clojure.lang.IHashEq (hasheq [_] 33)
                         Object (equals [_ o] (= 33 (hash o))))
                     q (reify Object (hashCode [_] 7))]
                 [(hash p) (= p p) (= p q) (hash q)
                  (instance? clojure.lang.IHashEq p) (instance? clojure.lang.IHashEq q)
                  (instance? clojure.lang.IObj q) (instance? clojure.lang.Counted q)])";
    assert_eq!(printed(src), "[33 true false 7 true false true false]");
}

#[test]
fn values_that_are_not_reified_keep_the_natives() {
    assert_eq!(
        super::instance(&clojure_value::Value::Nil, "clojure.lang.Counted"),
        None
    );
    let src = "[(count {:a 1}) (get {:a 1} :a) (str {:a 1})
                (instance? clojure.lang.Counted (reify Object (toString [_] \"o\")))]";
    assert_eq!(printed(src), "[1 1 \"{:a 1}\" false]");
}
