//! Unit tests for types.rs: deftype and defrecord (#1267).

/// The printed value of `source`, evaluated in a fresh interpreter.
fn printed(source: &str) -> Result<String, String> {
    let mut interp = crate::test_support::with_core().expect("core");
    let value = interp
        .eval_file("t.clj", source)
        .map_err(|error| error.msg)?;
    let value = interp.realize_value(&value).map_err(|error| error.msg)?;
    Ok(clojure_value::pr_str(&value))
}

#[test]
fn a_type_constructs_reads_its_fields_and_runs_its_methods() {
    let source = "(ns demo) (defprotocol Area (area [s]) (scaled [s k]))
                  (deftype Rect [w h] Area (area [_] (* w h)) (scaled [_ w] (* w h)))
                  (def r (Rect. 2 3))
                  [(.-w r) (.h (->Rect 4 5)) (area r) (scaled r 10) (instance? Rect r)
                   (= Rect (type r)) (class r) (record? r) (satisfies? Area r)]";
    assert_eq!(
        printed(source).unwrap(),
        "[2 5 6 30 true true demo.Rect false true]"
    );
}

#[test]
fn a_record_is_a_map_of_its_class() {
    let source = "(ns my-app) (defrecord P [x y])
                  (def p (->P 1 2))
                  [p (:x p) (.-y p) (assoc p :z 3) (dissoc p :x) (map->P {:y 5 :w 6})
                   (record? p) (map? p) (instance? P p) (instance? P {:x 1 :y 2})
                   (= p (P. 1 2)) (= p {:x 1 :y 2}) (type (with-meta p {:k 1}))]";
    assert_eq!(
        printed(source).unwrap(),
        "[#my_app.P{:x 1, :y 2} 1 2 #my_app.P{:x 1, :y 2, :z 3} {:y 2} \
         #my_app.P{:x nil, :y 5, :w 6} true true true false true false my_app.P]"
    );
}

#[test]
fn record_methods_see_fields_and_dispatch_by_record_class() {
    let source = "(ns demo) (defprotocol Show (show [v] [v prefix]))
                  (defrecord Named [label] Object (toString [_] label)
                    Show (show [_] label) (show [_ prefix] (str prefix label)))
                  (extend-protocol Show clojure.lang.IPersistentMap (show [_] :map))
                  [(show (->Named \"a\")) (show (->Named \"a\") \"> \") (show {:k 1})]";
    assert_eq!(printed(source).unwrap(), "[\"a\" \"> a\" :map]");
}

#[test]
fn malformed_definitions_and_absent_fields_fail() {
    assert!(printed("(deftype T)")
        .unwrap_err()
        .contains("vetor de campos"));
    assert!(printed("(defrecord P [x]) (.-y (->Q 1))").is_err());
    let missing = printed("(deftype A [x]) (deftype B [y]) (.-x (B. 1))").unwrap_err();
    assert!(missing.contains("campo não encontrado: :x"), "{missing}");
    assert!(printed("(defrecord P [x]) (map->P 1)")
        .unwrap_err()
        .contains("mapa"));
}

#[test]
fn a_record_stays_one_inside_collections_and_walks() {
    let source = "(ns demo (:require [clojure.walk :as walk])) (defrecord P [r])
                  (def m {:a (->P 1)})
                  [(type (:a (assoc {} :a (->P 2)))) (type (second (first m)))
                   (type (first (hash-set (->P 3)))) (type (:k (hash-map :k (->P 4))))
                   (reduce (fn [_ [_ v]] (type v)) nil m)
                   (walk/postwalk (fn [x] (if (= P (type x)) :p x)) [m])]";
    assert_eq!(
        printed(source).unwrap(),
        "[demo.P demo.P demo.P demo.P demo.P [{:a :p}]]"
    );
}

#[test]
fn extensions_name_types_by_short_and_native_names() {
    let source = "(ns demo) (defprotocol D (label [x]))
                  (defrecord Nil [n])
                  (extend-protocol D
                    nil (label [_] :nil) Vector (label [_] :vec) Map (label [_] :map)
                    Nil (label [_] :record))
                  (extend-type Nil D (label [x] [:record (:n x)]))
                  [(label nil) (label [1]) (label {}) (label (->Nil 9))]";
    assert_eq!(printed(source).unwrap(), "[:nil :vec :map [:record 9]]");
}

#[test]
fn protocol_interfaces_and_method_calls_follow_inline_implementations() {
    let source = "(ns my-app) (defprotocol Enter (enter [x ctx])) (defprotocol Other (other [x]))
                  (defrecord Stage [n] Enter (enter [_ ctx] (conj ctx n)))
                  (defrecord Plain [n])
                  (extend-type Plain Enter (enter [_ ctx] ctx))
                  (def s (->Stage :a))
                  [(.enter s []) (instance? my_app.Enter s) (instance? my_app.Enter (->Plain 1))
                   (instance? my_app.Other s) (let [C Stage] (instance? C s))
                   (instance? (type s) s)]";
    assert_eq!(
        printed(source).unwrap(),
        "[[:a] true false false true true]"
    );
}

#[test]
fn a_protocol_extended_to_a_protocol_interface_applies_to_its_implementations() {
    let source = "(ns my-app) (defprotocol Frag (routes [f])) (defprotocol Expand (expand [x]))
                  (defrecord Impl [rs] Frag (routes [_] rs))
                  (defrecord Own [rs] Frag (routes [_] rs))
                  (extend-protocol Expand
                    my_app.Frag (expand [f] [:frag (routes f)])
                    clojure.lang.APersistentMap (expand [m] [:map (count m)])
                    clojure.lang.APersistentVector (expand [v] [:vec (count v)]))
                  (extend-type Own Expand (expand [_] :own))
                  [(expand (->Impl [1])) (expand (->Own [2])) (expand {:a 1}) (expand [1 2])
                   (satisfies? Expand (->Impl [])) (satisfies? Expand #{})
                   (instance? clojure.lang.APersistentMap (->Impl []))
                   (__implements? \"my_app.Frag\" (->Impl [])) (__implements? \"my_app.Frag\" {})]";
    assert_eq!(
        printed(source).unwrap(),
        "[[:frag [1]] :own [:map 1] [:vec 2] true false false true false]"
    );
}

#[test]
fn implements_rejects_a_non_string_interface_and_a_wrong_arity() {
    let wrong_type = printed("(__implements? 'my_app.Frag {})").unwrap_err();
    assert!(
        wrong_type.contains("requer o nome da interface"),
        "{wrong_type}"
    );
    let arity = printed("(__implements? \"my_app.Frag\")").unwrap_err();
    assert!(arity.contains("requer a interface e um valor"), "{arity}");
}

#[test]
fn an_interface_is_implemented_inline_and_called_through_its_methods() {
    let source = "(ns demo) (definterface IStore (update [k f]) (size []) (toString []))
                  (definterface Other (size []))
                  (deftype S [m] Other (size [_] -1) IStore
                    (update [_ k f] (S. (clojure.core/update m k f)))
                    (size [_] (count m))
                    (toString [_] \"S\"))
                  (def r (reify IStore (size [_] 7)))
                  (defn grow [^IStore s] (.update s :a (fnil inc 0)))
                  [(.size ^IStore (grow (S. {}))) (.size ^Other (S. {:a 1 :b 2})) (.size ^IStore r)
                   (.toString ^IStore (S. {})) (update {:a 1} :a inc)
                   (instance? demo.IStore (S. {})) (resolve 'size)]";
    assert_eq!(printed(source).unwrap(), "[1 -1 7 \"S\" {:a 2} true nil]");
}

#[test]
fn a_malformed_interface_fails() {
    let error = printed("(definterface I (m))").unwrap_err();
    assert!(error.contains("definterface requer"), "{error}");
}

#[test]
fn mutable_fields_are_read_and_set_in_place() {
    let source = "(ns demo) (defprotocol Counter (bump [c]) (peek-at [c pos]))
                  (deftype C [^:unsynchronized-mutable n ^:volatile-mutable log step]
                    Counter
                    (bump [this]
                      (set! n (+ n step))
                      (set! log (conj log n))
                      (let [n :local] [n (quote n) this]))
                    (peek-at [_ pos] [n pos (fn [log] log) log]))
                  (def c (C. 0 [] 2))
                  [(first (bump c)) (second (bump c)) (first (peek-at c 9))
                   (second (peek-at c 9)) ((nth (peek-at c 1) 2) :arg) (nth (peek-at c 1) 3)]";
    assert_eq!(printed(source).unwrap(), "[:local n 4 9 :arg [2 4]]");
}

#[test]
fn a_type_instance_is_an_itype_and_a_record_is_not() {
    let source = "(ns demo) (deftype T [x]) (defrecord R [x])
                  [(instance? clojure.lang.IType (T. 1)) (instance? clojure.lang.IType (->R 1))
                   (instance? clojure.lang.IType 1) (instance? clojure.lang.IType nil)]";
    assert_eq!(printed(source).unwrap(), "[true false false false]");
}

#[test]
fn declared_marker_interface_is_a_nominal_class() {
    let source = "(ns marker) (definterface Marker)
                  (deftype T [] Marker) (defrecord R [] Marker)
                  [(instance? Marker (T.)) (instance? Marker (->R))
                   (instance? Marker (reify Marker)) (instance? Marker 1)]";
    assert_eq!(printed(source).unwrap(), "[true true true false]");
}

#[test]
fn deftype_object_methods_read_fields_and_override_direct_core_calls() {
    let source = r#"
      (deftype Point [x]
        java.lang.Object
        (toString [_] (str "Point " x))
        (equals [_ other] (and (instance? Point other) (= x (.-x other))))
        (hashCode [_] x))
      (let [first-point (Point. 7)
            same-point (Point. 7)
            other-point (Point. 8)]
        [(str "value: " first-point) (= first-point same-point)
         (= first-point other-point) (= first-point :other) (hash first-point)])
    "#;
    assert_eq!(
        printed(source).unwrap(),
        r#"["value: Point 7" true false false 7]"#
    );
}
