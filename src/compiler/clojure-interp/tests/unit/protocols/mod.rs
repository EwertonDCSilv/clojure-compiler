//! Build-time protocols: definition, extension, reify and dispatch.

use super::{expand, method_names, sections};
use clojure_value::pr_str;

fn eval(src: &str) -> Result<String, String> {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    it.eval_source("test", src)
        .map(|value| pr_str(&value))
        .map_err(|error| error.msg)
}

fn printed(src: &str) -> String {
    eval(src).expect("deve avaliar")
}

const SEPARATOR: &str = "(defprotocol Sep \"doc\" :extend-via-metadata true
                           (split [this s] \"Splits s.\") (label [this] [this x]))";

#[test]
fn extend_protocol_dispatches_on_the_receiver_type() {
    let src = format!(
        "{SEPARATOR}
         (extend-protocol Sep
           String (split [this s] [:string this s]) (label ([this] :s) ([this x] [:s x]))
           Character (split [this s] (split (str this) s))
           java.util.regex.Pattern (split [this s] :pattern)
           nil (split [_ s] :nil)
           Object (split [_ s] :object))
         [(split \"-\" \"a-b\") (split \\_ \"x\") (split #\"a\" \"\") (split nil \"\")
          (split 42 \"\") (label \"x\") (label \"x\" 1)]"
    );
    let expected =
        "[[:string \"-\" \"a-b\"] [:string \"_\" \"x\"] :pattern :nil :object :s [:s 1]]";
    assert_eq!(printed(&src), expected);
}

#[test]
fn extend_type_extend_and_reify_implement_methods() {
    let src = format!(
        "{SEPARATOR}
         (extend-type Long Sep (split [n s] (* n 2)))
         (extend clojure.lang.Keyword Sep {{:split (fn [k s] (name k))}})
         (def r (reify Object (toString [_] \"r\") Sep (split [_ s] [:reified s])))
         [(split 21 \"\") (split :kw \"\") (split r \"x\") (satisfies? Sep r)
          (satisfies? Sep 1.5) (satisfies? Sep \"s\")]"
    );
    assert_eq!(
        printed(&src),
        "[42 \"kw\" [:reified \"x\"] true false false]"
    );
}

#[test]
fn later_extensions_replace_earlier_ones_and_win_over_object() {
    let src = format!(
        "{SEPARATOR}
         (extend-protocol Sep Object (split [_ s] :object) CharSequence (split [_ s] :chars))
         (extend-protocol Sep String (split [_ s] :old))
         (extend-protocol Sep String (split [_ s] :new))
         [(split \"x\" \"\") (split [] \"\")]"
    );
    assert_eq!(printed(&src), "[:new :object]");
}

#[test]
fn a_missing_implementation_throws_the_jvm_error() {
    let src = format!(
        "{SEPARATOR}
         (try (split 1 \"\") (catch IllegalArgumentException e (ex-message e)))"
    );
    let message = printed(&src);
    assert!(
        message.contains("No implementation of method: :split of protocol: #'user/Sep found for class: java.lang.Long"),
        "{message}"
    );
}

#[test]
fn method_names_and_sections_read_the_macro_forms() {
    let forms = clojure_reader::read_all(0, "\"doc\" :opt true (a [x]) (b [x] [x y]) c").unwrap();
    assert_eq!(method_names(&forms), ["a", "b"]);
    let forms = clojure_reader::read_all(0, "T (m [x]) (n [x]) U V (o [x])").unwrap();
    let lengths: Vec<usize> = sections(&forms)
        .iter()
        .map(|(_, methods)| methods.len())
        .collect();
    assert_eq!(lengths, [2, 0, 1]);
}

#[test]
fn malformed_protocol_forms_do_not_expand() {
    let span = clojure_span::Span::point(0, 0);
    let forms = clojure_reader::read_all(0, "1 (m [x])").unwrap();
    assert!(expand("defprotocol", &forms, span, &|_| None).is_none());
    assert!(expand("defprotocol", &[], span, &|_| None).is_none());
    assert!(expand("extend-type", &[], span, &|_| None).is_none());
    assert!(expand("other", &forms, span, &|_| None).is_none());
    assert!(eval("(defprotocol)").is_err());
}

#[test]
fn a_type_computed_by_a_call_is_extended_unless_it_is_a_function_class() {
    let src = "(defprotocol K (kind [x]))
               (extend-type (class 1) K (kind [x] [:long x]))
               (extend-protocol K (class {}) (kind [m] [:map (count m)]))
               (extend (class \"s\") K {:kind (fn [s] [:str s])})
               (extend-protocol K (class inc) (kind [f] :fn))
               [(kind 5) (kind {:a 1}) (kind \"q\") (satisfies? K inc)]";
    assert_eq!(printed(src), "[[:long 5] [:map 1] [:str \"q\"] false]");
}

#[test]
fn impls_maps_each_extended_class_to_its_methods_by_keyword() {
    let src = "(defprotocol Area (area [s]) (side [s]))
               (defrecord Square [n] Area (area [_] (* n n)) (side [_] n))
               (extend-type String Area (area [s] (count s)) (side [s] 1))
               (extend nil Area {:area (constantly 0)})
               (def impls (:impls Area))
               [(contains? impls String) (contains? impls Square) (contains? impls nil)
                (sort (keys (get impls String))) ((:area (get impls String)) \"abc\")
                (area (->Square 3)) (area nil) (= Area @(:var Area))]";
    assert_eq!(printed(src), "[true false true (:area :side) 3 9 0 true]");
}

#[test]
fn a_protocol_without_extensions_has_empty_impls() {
    assert_eq!(
        printed("(defprotocol Quiet (hush [x])) (:impls Quiet)"),
        "{}"
    );
}

#[test]
fn reify_merges_the_arities_of_one_method_written_apart() {
    let src = format!(
        "{SEPARATOR}
         (def r (reify Sep (label [_] :one) (label [_ x] [:two x]) (split [_ s] s)))
         [(label r) (label r 7) (split r \"s\")]"
    );
    assert_eq!(printed(&src), "[:one [:two 7] \"s\"]");
}
