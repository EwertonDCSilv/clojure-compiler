//! Unit tests for core_tranche.rs: the compiled-core tranche (#1197).

use super::{tranche_forms, TRANCHE};
use crate::Interp;
use clojure_syntax::{Form, SForm};

/// The compiled core the CLI embeds, read as the build session reads it.
const CORE_COMPILED: &str = include_str!("../../../../clojure-native-cli/src/core_compiled.clj");

/// The forms of `source`.
fn read(source: &str) -> Vec<SForm> {
    clojure_reader::read_all(0, source).expect("reads")
}

/// The names the top-level definitions of `forms` define, in order.
fn names(forms: &[SForm]) -> Vec<String> {
    forms
        .iter()
        .filter_map(|form| match &form.node {
            Form::List(items) => match &items[1].node.strip_meta() {
                Form::Symbol(name) => Some(name.name.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

#[test]
fn roots_bring_the_helpers_the_interpreter_lacks_in_core_order() {
    let core = read(
        "(defn- helper [x] x) (defn get-in [m ks] (helper (nth ks 0)))
         (defn nth [c i] :compiled) (defn unrelated [] 1) (def ^:private table {})
         (defn select-keys [m ks] table)",
    );
    let forms = tranche_forms(&core, |name| name == "nth");
    assert_eq!(names(&forms), ["helper", "get-in", "table", "select-keys"]);
}

#[test]
fn a_root_is_loaded_even_when_the_interpreter_defines_it() {
    let core = read("(defn mapv [f c] :compiled)");
    assert_eq!(names(&tranche_forms(&core, |_| true)), ["mapv"]);
}

#[test]
fn every_root_is_defined_by_the_compiled_core() {
    let core = read(CORE_COMPILED);
    let forms = tranche_forms(&core, |_| true);
    assert_eq!(names(&forms).len(), TRANCHE.len());
}

#[test]
fn the_tranche_loads_and_its_functions_follow_the_jvm() {
    let mut interp = Interp::with_core().expect("core");
    interp
        .load_compiled_tranche(&read(CORE_COMPILED))
        .expect("tranche loads");
    let value = interp
        .eval_file(
            "t.clj",
            "[(get-in {:a {:b 1}} [:a :b]) (assoc-in {} [:a :b] 2) (update-in {:a 1} [:a] inc)
              (merge-with + {:a 1} {:a 2}) (select-keys {:a 1 :b 2} [:a]) (find {:a 1} :a)
              (frequencies [1 1 2]) (group-by odd? [1 2 3]) (zipmap [:a :b :c] [1 2]) (zipmap [:k :k] [1 2])
              (reduce-kv (fn [a k v] (+ a v)) 0 {:a 1 :b 2}) ((every-pred odd? pos?) 3)
              ((some-fn even? neg?) 3) ((fnil inc 0) nil) (max-key count \"a\" \"bb\")
              (min-key count \"a\" \"bb\") (simple-symbol? 'a) (simple-keyword? :a/b)
              (qualified-symbol? 'a/b) (qualified-keyword? :a/b) (split-with odd? [1 2 3])
              (mapv inc [1 2]) (rseq [1 2 3]) (namespace (quote x))]",
        )
        .expect("evaluates");
    assert_eq!(
        clojure_value::pr_str(&value),
        "[1 {:a {:b 2}} {:a 2} {:a 3} {:a 1} [:a 1] {1 2, 2 1} {true [1 3], false [2]} {:a 1, :b 2} {:k 2} \
         3 true false 1 \"bb\" \"a\" true false true true [(1) (2 3)] [2 3] (3 2 1) nil]"
    );
}

#[test]
fn a_tranche_function_ignores_a_later_namespace_s_definition_of_a_core_name() {
    let mut interp = Interp::with_core().expect("core");
    interp
        .load_compiled_tranche(&read(CORE_COMPILED))
        .expect("tranche loads");
    let source = "(ns b (:refer-clojure :exclude [reduce])) (defn reduce [f xs] :b) \
                  [(reduce-kv (fn [acc k v] (+ acc k v)) 0 {1 2 3 4}) (reduce + [1])]";
    let value = interp.eval_file("t.clj", source).expect("evaluates");
    assert_eq!(clojure_value::pr_str(&value), "[10 :b]");
}

#[test]
fn partition_partition_by_and_cycle_are_lazy_over_an_infinite_source() {
    let mut interp = Interp::with_core().expect("core");
    interp
        .load_compiled_tranche(&read(CORE_COMPILED))
        .expect("tranche loads");
    let source = "[(take 2 (partition 2 (range))) (take 2 (partition 2 1 (range)))
                   (take 1 (partition 2 2 [:p] (range))) (partition 2 2 [:p] [1 2 3])
                   (take 3 (partition-by #(quot % 3) (range))) (take 4 (cycle (range)))
                   (partition-by odd? [1 3 2 4 5])
                   (take 3 (tree-seq (constantly true) (fn [n] [(inc n)]) 0))]";
    let value = interp.eval_file("t.clj", source).expect("evaluates");
    let value = interp.realize_value(&value).expect("realizes");
    assert_eq!(
        clojure_value::pr_str(&value),
        "[((0 1) (2 3)) ((0 1) (1 2)) ((0 1)) ((1 2) (3 :p)) ((0 1 2) (3 4 5) (6 7 8)) (0 1 2 3) ((1 3) (2 4) (5)) (0 1 2)]"
    );
}
