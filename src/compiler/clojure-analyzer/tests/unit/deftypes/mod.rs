//! Unit tests for deftypes.rs.

use super::*;

/// The lowered forms of `source`, printed, and the type table.
fn lowered(source: &str) -> (Vec<String>, HashMap<String, String>) {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    let (out, types) = lower(&forms);
    (out.iter().map(|f| f.node.to_string()).collect(), types)
}

#[test]
fn a_deftype_becomes_a_constructor_a_factory_and_an_extend_type() {
    let (forms, types) =
        lowered("(ns my-app.store) (deftype Box [v] P (get-v [this] v) (add [_ n] (+ v n)))");
    assert_eq!(
        forms[1..],
        [
            "(defn __cljn-new-Box [v] \
             (clojure.core/__cljn-host-object (quote my_app.store.Box) [v]))",
            "(defn ->Box [v] (__cljn-new-Box v))",
            "(extend-type my_app.store.Box P \
             (get-v [__cljn_rec_p0] (clojure.core/let \
             [v (clojure.core/__cljn-host-object-slot __cljn_rec_p0 0) \
             this __cljn_rec_p0] v)) \
             (add [__cljn_rec_p0 __cljn_rec_p1] (clojure.core/let \
             [v (clojure.core/__cljn-host-object-slot __cljn_rec_p0 0) \
             _ __cljn_rec_p0 n __cljn_rec_p1] (+ v n))))",
        ]
    );
    assert_eq!(
        types.get("Box").map(String::as_str),
        Some("my_app.store.Box")
    );
}

#[test]
fn dot_constructors_call_the_internal_constructor() {
    let (forms, _) =
        lowered("(ns a) (deftype T [x y]) (defn mk [] [(T. 1 2) (a.T. 3 4) '(T. 5 6) (U. 7)])");
    assert_eq!(
        forms.last().unwrap(),
        "(defn mk [] [(a/__cljn-new-T 1 2) (a/__cljn-new-T 3 4) (quote (T. 5 6)) (U. 7)])"
    );
}

#[test]
fn new_of_a_deftype_calls_the_internal_constructor() {
    let (forms, _) = lowered(
        "(ns a) (deftype T [x]) (defn mk [new] [(new T 1) (new a.T 2) (new U 3) '(new T 4)]) \
         (defn mk2 [] (new T 5))",
    );
    assert_eq!(
        forms[forms.len() - 2],
        "(defn mk [new] [(new T 1) (new a.T 2) (new U 3) (quote (new T 4))])"
    );
    assert_eq!(forms[forms.len() - 1], "(defn mk2 [] (a/__cljn-new-T 5))");
}

#[test]
fn ns_unmap_of_the_factory_drops_the_factory() {
    let (forms, _) = lowered("(ns s) (deftype M [m]) (ns-unmap *ns* '->M) (defn f [] (M. 1))");
    assert_eq!(
        forms[1..],
        [
            "(defn __cljn-new-M [m] (clojure.core/__cljn-host-object (quote s.M) [m]))",
            "(defn f [] (s/__cljn-new-M 1))",
        ]
    );
}

#[test]
fn unsupported_deftypes_and_other_unmaps_are_left_alone() {
    for source in [
        "(deftype T)",
        "(deftype a/T [x])",
        "(deftype T [x] :load-ns true)",
        "(deftype T [^:volatile-mutable x])",
        "(deftype T [x] P (m))",
        "(ns-unmap *ns* 'other)",
    ] {
        let (forms, types) = lowered(source);
        let unchanged: Vec<String> = clojure_reader::read_all(0, source)
            .expect("reader")
            .iter()
            .map(|f| f.node.to_string())
            .collect();
        assert_eq!(forms, unchanged, "{source}");
        assert!(types.is_empty(), "{source}");
    }
}

#[test]
fn each_field_is_a_slot_and_a_mutable_field_binds_the_instance() {
    let (forms, _) = lowered(
        "(ns a) (deftype C [s ^long n ^:unsynchronized-mutable ^long pos] \
         P (step [_] (set! pos (inc pos))))",
    );
    assert_eq!(
        forms[1],
        "(defn __cljn-new-C [s n pos] (clojure.core/__cljn-host-object (quote a.C) \
         [s (clojure.core/__cljn-deftype-long n) (clojure.core/__cljn-deftype-long pos)]))"
    );
    assert_eq!(
        forms[3],
        "(extend-type a.C P (step [__cljn_rec_p0] (clojure.core/let \
         [s (clojure.core/__cljn-host-object-slot __cljn_rec_p0 0) \
         n (clojure.core/__cljn-host-object-slot __cljn_rec_p0 1) \
         ^{:cljn.internal/mutable-long-field 2} pos __cljn_rec_p0 \
         _ __cljn_rec_p0] (set! pos (inc pos)))))"
    );
}

#[test]
fn a_method_can_construct_its_own_type() {
    let (forms, _) = lowered("(ns a) (deftype T [x] P (grow [_] (T. (inc x))))");
    assert!(
        forms[3].contains("(a/__cljn-new-T (inc x))"),
        "{}",
        forms[3]
    );
}

#[test]
fn deftype_star_shares_the_lowering_without_a_factory() {
    let (forms, types) = lowered(
        "(ns a.b) (deftype* a.b/Sq a.b.Sq [n] :implements [a.b.P clojure.lang.IType] \
         (area [_] (* n n))) (defn f [] (a.b.Sq. 2))",
    );
    assert_eq!(
        forms[1..],
        [
            "(defn __cljn-new-Sq [n] (clojure.core/__cljn-host-object (quote a.b.Sq) [n]))",
            "(extend-type a.b.Sq (area [__cljn_rec_p0] (clojure.core/let \
             [n (clojure.core/__cljn-host-object-slot __cljn_rec_p0 0) \
             _ __cljn_rec_p0] (* n n))))",
            "(defn f [] (a.b/__cljn-new-Sq 2))",
        ]
    );
    assert_eq!(types.get("Sq").map(String::as_str), Some("a.b.Sq"));
}

#[test]
fn deftype_star_keeps_the_class_it_names() {
    let (forms, types) = lowered("(deftype* my-ns/T my_ns.T [] :implements [clojure.lang.IType])");
    assert_eq!(
        forms,
        ["(defn __cljn-new-T [] (clojure.core/__cljn-host-object (quote my_ns.T) []))"]
    );
    assert_eq!(types.get("T").map(String::as_str), Some("my_ns.T"));
}

#[test]
fn unsupported_deftype_stars_are_left_alone() {
    for source in [
        "(deftype* T a.T [x] :implements [clojure.lang.IType])",
        "(deftype* a/T a.T [x])",
        "(deftype* a/T a.T [x] :implements [clojure.lang.IType] :load-ns true)",
        "(deftype* a/T a.T [^:volatile-mutable x] :implements [])",
        "(deftype* a/T a.T [x] :implements [1])",
    ] {
        let (forms, types) = lowered(source);
        let unchanged: Vec<String> = clojure_reader::read_all(0, source)
            .expect("reader")
            .iter()
            .map(|f| f.node.to_string())
            .collect();
        assert_eq!(forms, unchanged, "{source}");
        assert!(types.is_empty(), "{source}");
    }
}

#[test]
fn dot_constructor_lookup_prefers_local_types_and_respects_imports() {
    let (forms, _) = lowered(
        "(ns a) (deftype File [x]) (File. 1)
         (ns b) (deftype File [x]) (File. 2)
         (ns java-user (:import java.io.File)) (File. 3)
         (ns c (:import a.File)) (File. 4) (b.File. 5)
         (ns d) (File. 6)",
    );
    for expected in [
        "(a/__cljn-new-File 1)",
        "(b/__cljn-new-File 2)",
        "(File. 3)",
        "(a/__cljn-new-File 4)",
        "(b/__cljn-new-File 5)",
        "(File. 6)",
    ] {
        assert!(forms.iter().any(|form| form == expected), "{expected}");
    }
}

#[test]
fn field_shorthand_requires_a_deftype_hint_and_a_public_field() {
    let (forms, _) = lowered(
        "(ns a) (deftype Frame [x ^:unsynchronized-mutable y])
         (.-x ^Frame receiver) (.y ^Frame receiver)
         (.unknown ^Frame receiver) (.x receiver)",
    );
    assert!(forms
        .iter()
        .any(|form| form.starts_with("(clojure.core/__cljn-deftype-field ")));
    for untouched in [".y", ".unknown", ".x"] {
        assert!(forms
            .iter()
            .any(|form| form.starts_with(&format!("({untouched} "))));
    }
}
