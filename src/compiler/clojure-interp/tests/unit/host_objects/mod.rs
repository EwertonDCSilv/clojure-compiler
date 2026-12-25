//! Unit tests of the host-object primitives and of the compiled reductions,
//! transducers and eductions they carry (#1199, #885, #882, #883).

use crate::test_support::with_core;

/// The printed value of `source`, or `erro: ` and the message.
fn eval(source: &str) -> String {
    let mut interp = with_core().expect("core");
    let value = interp
        .eval_source("t.clj", source)
        .and_then(|value| interp.realize_value(&value));
    match value {
        Ok(value) => clojure_value::pr_str(&value),
        Err(error) => format!("erro: {}", error.msg),
    }
}

#[test]
fn a_host_object_keeps_its_class_and_slots() {
    assert_eq!(
        eval("(__cljn-host-object-class (__cljn-host-object 'a.B [1 2]))"),
        "a.B"
    );
    assert_eq!(
        eval("(__cljn-host-object-slot (__cljn-host-object 'a.B [1 2]) 1)"),
        "2"
    );
    assert_eq!(
        eval("(__cljn-host-object? (__cljn-host-object 'a.B []))"),
        "true"
    );
}

#[test]
fn other_values_are_not_host_objects() {
    assert_eq!(eval("(__cljn-host-object? [1])"), "false");
    assert_eq!(eval("(__cljn-host-object-class 1)"), "nil");
    assert_eq!(
        eval("(__cljn-host-object-class (lazy-seq nil))"),
        "clojure.lang.LazySeq"
    );
}

#[test]
fn a_missing_slot_is_an_error() {
    assert!(eval("(__cljn-host-object-slot (__cljn-host-object 'a.B []) 0)").starts_with("erro:"));
    assert!(eval("(__cljn-host-object 1 [])").starts_with("erro:"));
}

#[test]
fn a_persistent_vector_is_recognized() {
    assert_eq!(
        eval("[(__cljn-persistent-vector? []) (__cljn-persistent-vector? '(1))]"),
        "[true false]"
    );
}

#[test]
fn reduce_stops_at_reduced_and_deref_unwraps_it() {
    assert_eq!(
        eval("(reduce (fn [a x] (if (= x 3) (reduced a) (+ a x))) 0 (range 10))"),
        "3"
    );
    assert_eq!(eval("@(reduced 5)"), "5");
    assert_eq!(
        eval("[(reduced? (reduced 1)) (reduced? 1) (unreduced (ensure-reduced 2))]"),
        "[true false 2]"
    );
}

#[test]
fn transduce_and_into_run_the_compiled_definitions() {
    assert_eq!(eval("(transduce (map inc) + [1 2 3])"), "9");
    assert_eq!(eval("(into #{} [1 1 2])"), "#{1 2}");
    assert_eq!(eval("((completing +) 5)"), "5");
}

#[test]
fn an_eduction_reapplies_its_transducers_at_every_use() {
    let source = "(def n (atom 0)) \
                  (def e (eduction (map (fn [x] (swap! n inc) x)) (filter odd?) [1 2 3])) \
                  [(into [] e) (reduce + 0 e) (doall (seq e)) @n (sequential? e) (seq? e)]";
    assert_eq!(eval(source), "[[1 3] 4 (1 3) 9 true false]");
}

#[test]
fn an_eduction_is_not_counted_nor_reducible_without_init() {
    let counted = eval("(count (eduction (map inc) [1]))");
    assert_eq!(counted, "erro: count not supported on this type: Eduction");
    assert!(eval("(reduce + (eduction (map inc) [1]))").starts_with("erro:"));
    assert_eq!(eval("(eduction (take 2) (range))"), "(0 1)");
}

#[test]
fn sequence_applies_a_transducer_lazily_and_completes_once() {
    assert_eq!(eval("(take 3 (sequence (map inc) (range)))"), "(1 2 3)");
    assert_eq!(eval("(sequence (dedupe) [1 1 2 1])"), "(1 2 1)");
    assert_eq!(eval("(sequence (map +) [1 2 3] [10 20])"), "(11 22)");
    assert_eq!(
        eval("[(sequence nil) (sequence (filter odd?) [2])]"),
        "[() ()]"
    );
}

#[test]
fn cat_and_mapcat_transducers_stop_inside_an_inner_collection() {
    assert_eq!(
        eval("(into [] (comp cat (take 3)) [[1 2] [3 4] [5]])"),
        "[1 2 3]"
    );
    assert_eq!(eval("(into [] (mapcat (fn [x] [x x])) [1 2])"), "[1 1 2 2]");
}

#[test]
fn into_keeps_the_metadata_of_its_target() {
    assert_eq!(
        eval("(meta (into (with-meta [] {:k 1}) (map inc) [1]))"),
        "{:k 1}"
    );
    assert_eq!(eval("[(into) (into [1])]"), "[[] [1]]");
}

#[test]
fn host_objects_and_lazy_seqs_are_identical_only_to_themselves() {
    let source = "(def r (reduced 1)) (def s (lazy-seq [1])) \
                  [(identical? r (ensure-reduced r)) (identical? r (reduced 1)) \
                   (identical? s s) (identical? (lazy-seq [1]) (lazy-seq [1]))]";
    assert_eq!(eval(source), "[true false true false]");
}

#[test]
fn a_named_fn_sees_itself_and_a_defn_its_var() {
    assert_eq!(
        eval("((fn f [n] (if (pos? n) (f (dec n)) :done)) 3)"),
        ":done"
    );
    assert_eq!(eval("((fn f [f] f) 7)"), "7");
    let redefined = "(defn g [n] (if (pos? n) (g (dec n)) :g)) \
                     (def h g) (defn g [n] :new) (h 2)";
    assert_eq!(eval(redefined), ":new");
}

#[test]
fn for_is_lazy_over_an_infinite_binding() {
    assert_eq!(
        eval("(take 3 (for [x (range) :when (odd? x)] x))"),
        "(1 3 5)"
    );
    assert_eq!(
        eval("(let [a (atom 0)] (doseq [x [1 2] y [10]] (swap! a + x y)) @a)"),
        "23"
    );
}

#[test]
fn a_set_slot_is_seen_through_every_reference() {
    assert_eq!(
        eval("(let [o (__cljn-host-object 'a.B [1]) r [o]] [(__cljn-host-object-set! o 0 9) (__cljn-host-object-slot (first r) 0)])"),
        "[9 9]"
    );
    assert_eq!(
        eval("(__cljn-host-object-set! (__cljn-host-object 'a.B []) 0 1)"),
        "erro: objeto do host: índice de campo inválido"
    );
}

#[test]
fn a_persistent_queue_adds_at_the_back_and_reads_the_front() {
    let queue = "(conj clojure.lang.PersistentQueue/EMPTY 1 2 3)";
    assert_eq!(
        eval(&format!(
            "(let [q {queue}] [(peek q) (count q) (seq q) (first q) (rest q)])"
        )),
        "[1 3 (1 2 3) 1 (2 3)]"
    );
    assert_eq!(
        eval(&format!(
            "(let [q (pop {queue})] [(peek q) (count q) (vec (conj q 4))])"
        )),
        "[2 2 [2 3 4]]"
    );
}

#[test]
fn an_empty_persistent_queue_is_empty_and_pops_to_itself() {
    let empty = "clojure.lang.PersistentQueue/EMPTY";
    assert_eq!(
        eval(&format!("[(empty? {empty}) (count {empty}) (seq {empty}) (peek {empty}) (empty? (pop {empty}))]")),
        "[true 0 nil nil true]"
    );
    assert_eq!(
        eval(&format!(
            "[(empty? (conj {empty} 1)) (count (empty (conj {empty} 1)))]"
        )),
        "[false 0]"
    );
}

#[test]
fn a_native_array_is_a_sequence_of_its_items() {
    assert_eq!(
        eval("(let [a (object-array [1 2 3])] [(count a) (alength a) (seq a) (first a) (rest a) (aget a 2)])"),
        "[3 3 (1 2 3) 1 (2 3) 3]"
    );
    assert_eq!(
        eval("[(count (object-array 0)) (seq (object-array 0))]"),
        "[0 nil]"
    );
    assert_eq!(
        eval("(count (__cljn-host-object (symbol \"[Ljava.lang.Object;\") [nil]))"),
        "0"
    );
}

#[test]
fn an_exception_is_the_throwable_host_object_of_its_class() {
    assert_eq!(
        eval(
            "(let [e (ex-info \"m\" {:a 1} (Exception. \"c\"))] \
              [(__cljn-host-object-class e) (__cljn-host-object-slot e 0) \
               (ex-message (__cljn-host-object-slot e 1)) (__cljn-host-object-slot e 2)])"
        ),
        "[clojure.lang.ExceptionInfo \"m\" \"c\" {:a 1}]"
    );
    assert_eq!(eval("(__cljn-host-object-slot (Exception.) 0)"), "nil");
    assert!(eval("(__cljn-host-object-slot (Exception.) 3)").starts_with("erro:"));
}

#[test]
fn char_and_short_arrays_read_as_sequences() {
    assert_eq!(
        eval("(let [a (char-array \"ab\")] [(count a) (nth a 1) (vec a) (apply str a)])"),
        "[2 \\b [\\a \\b] \"ab\"]"
    );
    assert_eq!(
        eval("(let [s (short-array [1 70000])] (aset s 0 (short 5)) [(vec s) (alength s)])"),
        "[[5 4464] 2]"
    );
    assert_eq!(
        eval("(let [b (char-array 4)] (.getChars \"json\" 1 3 b 2) (String. b 2 2))"),
        "\"so\""
    );
    assert_eq!(
        eval("(try (aset (char-array 1) 0 65) (catch IllegalArgumentException _ :iae))"),
        ":iae"
    );
}

#[test]
fn reader_values_expose_their_fields_to_keyword_lookup() {
    use super::{host_object, reader_field};
    use clojure_syntax::Name;
    use clojure_value::Value;
    let form = Value::Vector([Value::Int(1)].into_iter().collect());
    let conditional = host_object(
        &Name::simple("clojure.lang.ReaderConditional"),
        &[form.clone(), Value::Bool(true)],
    );
    let keyword = |name: &str| Value::keyword(Name::simple(name));
    assert_eq!(
        reader_field(&conditional, &keyword("form")),
        Some(form.clone())
    );
    assert_eq!(
        reader_field(&conditional, &keyword("splicing?")),
        Some(Value::Bool(true))
    );
    assert_eq!(reader_field(&conditional, &keyword("tag")), None);
    let tagged = host_object(
        &Name::simple("clojure.lang.TaggedLiteral"),
        &[Value::symbol(Name::simple("foo")), form.clone()],
    );
    assert_eq!(reader_field(&tagged, &keyword("form")), Some(form));
    assert_eq!(reader_field(&Value::Nil, &keyword("form")), None);
}
