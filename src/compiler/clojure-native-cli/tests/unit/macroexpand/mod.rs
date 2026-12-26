//! Unit tests for macroexpand.rs.

use super::*;
use crate::session::BuildSession;

fn read(source: &str) -> Vec<SForm> {
    let resolver = clojure_reader::Resolver::new("user").with_clojure_core();
    clojure_reader::read_source(0, source, &resolver).expect("reader")
}

/// A source map holding `texts` under source IDs 0, 1, ...
fn sources(texts: &[&str]) -> SourceMap {
    let mut map = SourceMap::new();
    for (index, text) in texts.iter().enumerate() {
        map.add(format!("src{index}.clj"), *text);
    }
    map
}

fn expanded(source: &str) -> String {
    expand_user_macros(read(source), &BuildSession::default(), &sources(&[source]))
        .expect("expansion")
        .iter()
        .map(|form| form.node.to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn namespaces_without_macros_pass_through_unchanged() {
    let source = "(ns a) (defn f [x] (when x 1)) (f 2)";
    assert_eq!(expanded(source), "(ns a)\n(defn f [x] (when x 1))\n(f 2)");
}

#[test]
fn defmacro_is_removed_and_calls_expand_with_the_call_span() {
    let source = "(defmacro twice [x] `(+ ~x ~x)) (println (twice 2))";
    let forms =
        expand_user_macros(read(source), &BuildSession::default(), &sources(&[source])).unwrap();
    assert_eq!(forms.len(), 1);
    assert_eq!(forms[0].node.to_string(), "(println (clojure.core/+ 2 2))");
    let Form::List(items) = &forms[0].node else {
        panic!("list")
    };
    let call = &source[source.find("(twice 2)").unwrap()..][..9];
    let span = items[1].span;
    assert_eq!(&source[span.start as usize..span.end as usize], call);
}

#[test]
fn quoted_forms_and_other_namespaces_are_not_expanded() {
    let source = "(ns m) (defmacro one [] 1) [(quote (one)) (one) (other/one) (m/one)]";
    assert_eq!(expanded(source), "(ns m)\n[(quote (one)) 1 (other/one) 1]");
}

#[test]
fn ns_clauses_are_data_even_when_they_name_a_later_macro() {
    let source =
        "(ns m (:refer-clojure :exclude (update))) (defmacro update [x] `(inc ~x)) (update 41)";
    assert_eq!(
        expanded(source),
        "(ns m (:refer-clojure :exclude (update)))\n(clojure.core/inc 41)"
    );
}

#[test]
fn macros_are_local_to_the_namespace_that_defines_them() {
    let source = "(ns a) (defmacro one [] 1) (one) (ns b) (one)";
    assert_eq!(expanded(source), "(ns a)\n1\n(ns b)\n(one)");
}

#[test]
fn form_env_helpers_and_nested_expansion_are_available() {
    let source = "(defn- tag [n] (* n 2)) (defmacro size [& _] (count &form)) \
                  (defmacro env [] (nil? &env)) (defmacro doubled [n] (tag n)) \
                  (defmacro wrap [x] `(size ~x ~x)) [(size a b) (env) (doubled 4) (wrap 1)]";
    assert_eq!(expanded(source), "(defn- tag [n] (* n 2))\n[3 true 8 3]");
}

#[test]
fn failures_name_skipped_helpers() {
    let source = "(defn broken [] (no-such-fn)) (def bad (no-such-fn)) (defmacro m [] (bad)) (m)";
    let error = expand_user_macros(read(source), &BuildSession::default(), &sources(&[source]))
        .unwrap_err();
    assert_eq!(error.code, "E0130");
    assert!(
        error.notes.iter().any(|note| note.contains("bad")),
        "{:?}",
        error.notes
    );
}

#[test]
fn defmacro_parsing_accepts_docstrings_attribute_maps_and_arities() {
    for source in [
        "(defmacro m \"doc\" {:added 1} [x] x)",
        "(defmacro m \"doc\" ([] 0) ([x] x))",
        "(clojure.core/defmacro m [x] x)",
    ] {
        let forms = read(source);
        let definition = parse_defmacro(&forms[0]).expect(source);
        assert_eq!(definition.name, "m");
        assert!(!definition.methods.is_empty(), "{source}");
        assert!(!definition.private, "{source}");
    }
    for source in [
        "(defmacro)",
        "(defmacro m)",
        "(defmacro m \"doc\")",
        "(defmacro a/b [] 1)",
        "(defmacro m ([x] x) 1)",
    ] {
        let forms = read(source);
        let code = parse_defmacro(&forms[0]).err().map(|error| error.code);
        assert_eq!(code, Some("E0133"), "{source}");
    }
}

#[test]
fn each_source_file_starts_in_user_even_after_another_namespace() {
    let resolver = clojure_reader::Resolver::new("user").with_clojure_core();
    let texts = [
        "(ns lib) (defn concat [a b] a)",
        "(defmacro forever [] `(forever)) (defmacro one [] `(+ 1)) (one)",
    ];
    let mut forms = clojure_reader::read_source(0, texts[0], &resolver).unwrap();
    forms.extend(clojure_reader::read_source(1, texts[1], &resolver).unwrap());
    let output: Vec<String> = expand_user_macros(forms, &BuildSession::default(), &sources(&texts))
        .unwrap()
        .iter()
        .map(|f| f.node.to_string())
        .collect();
    assert_eq!(
        output,
        ["(ns lib)", "(defn concat [a b] a)", "(clojure.core/+ 1)"]
    );
}

#[test]
fn threading_forms_thread_before_their_user_macro_steps_expand() {
    let source = "(defmacro twice [x] `(* 2 ~x)) (println (-> 3 (twice) inc) (->> 4 (twice)))";
    assert_eq!(
        expanded(source),
        "(println (inc (clojure.core/* 2 3)) (clojure.core/* 2 4))"
    );
    let quoted = "(defmacro twice [x] `(* 2 ~x)) (println '(-> 3 (twice)))";
    assert_eq!(expanded(quoted), "(println (quote (-> 3 (twice))))");
    let shadowed = "(defmacro -> [x & _] x) (println (-> 3 (twice)))";
    assert_eq!(
        expanded(shadowed),
        "(println 3)",
        "a user macro named -> wins over the core threading"
    );
}

#[test]
fn top_level_do_forms_are_spliced_and_handled_in_order() {
    let source = "(defmacro two [n] `(do (def ~n 2) (do ~n))) (do (two b) (do)) b";
    assert_eq!(expanded(source), "(def b 2)\nb\nb");
}

#[test]
fn a_definition_returned_in_a_do_serves_the_next_macro_of_that_do() {
    let source = "(defmacro uses [] (list 'quote (helper))) \
                  (defmacro defines [] `(do (defn ~'helper [] 7) (uses))) (defines)";
    assert_eq!(
        expanded(source),
        "(clojure.core/defn helper [] 7)\n(quote 7)"
    );
}

#[test]
fn defined_var_reports_simple_names_and_privacy() {
    let forms = read(
        "(defn f [] 1) (defn- g [] 2) (def ^:private h 3) (def ^{:private true} i 4) \
         (def j 5) (def x/k 6) (defmacro m [] 7) (defonce ^:private o (atom 8))",
    );
    let vars: Vec<_> = forms.iter().map(definition::defined_var).collect();
    assert_eq!(vars[0], Some(("f".into(), false)));
    assert_eq!(vars[1], Some(("g".into(), true)));
    assert_eq!(vars[2], Some(("h".into(), true)));
    assert_eq!(vars[3], Some(("i".into(), true)));
    assert_eq!(vars[4], Some(("j".into(), false)));
    assert_eq!(vars[5], None);
    assert_eq!(vars[6], None);
    assert_eq!(vars[7], Some(("o".into(), true)));
}

#[test]
fn refs_report_names_referred_from_each_target() {
    let refs = Refs::from_forms(&read(
        "(ns m (:require [a :refer [f]] [b :refer :all]) (:use c))",
    ));
    assert!(refs.refers("a", "f"));
    assert!(!refs.refers("a", "g"));
    assert!(refs.refers("b", "anything") && refs.refers("c", "anything"));
    assert!(!refs.refers("d", "f"));
}

#[test]
fn macros_call_public_functions_of_required_namespaces() {
    let source = "(ns lib.s) (defn parse [xs] (vec (reverse xs))) (defn- hidden [] 1) \
                  (ns lib.m (:require [lib.s :as s :refer [parse]])) \
                  (defmacro by-alias [& xs] (s/parse xs)) (defmacro by-refer [& xs] (parse xs)) \
                  (defmacro hidden [] (s/hidden)) \
                  (ns app (:require [lib.m :as m])) [(m/by-alias 1 2) (m/by-refer 3 4)]";
    let output = expanded(source);
    assert!(output.ends_with("[[2 1] [4 3]]"), "{output}");
}

#[test]
fn a_private_function_of_another_namespace_is_not_public() {
    let source = "(ns lib.s) (defn- hidden [] 1) \
                  (ns lib.m (:require [lib.s :as s])) (defmacro peek [] (s/hidden)) (peek)";
    let error = expand_user_macros(read(source), &BuildSession::default(), &sources(&[source]))
        .unwrap_err();
    assert_eq!(error.code, "E0130");
    assert!(
        error.message.contains("var: #'lib.s/hidden is not public"),
        "{}",
        error.message
    );
}

#[test]
fn clojure_namespaces_keep_the_interpreter_functions() {
    let source = "(ns clojure.java.io) (defn resource [n] (__cljn-resource n)) \
                  (ns lib.m (:require [clojure.java.io :as io])) \
                  (defmacro found? [] (some? (io/resource \"x\"))) (found?)";
    assert_eq!(expanded(source).lines().last(), Some("false"));
}

#[test]
fn macros_see_the_line_column_and_file_of_their_call() {
    let source = "(defmacro where [] [(meta &form) *file*])\n\n  [(where)]";
    assert_eq!(expanded(source), "[[{:line 3, :column 4} \"src0.clj\"]]");
}

#[test]
fn a_call_passed_through_a_macro_keeps_its_own_line() {
    let source = "(defmacro where [] (:line (meta &form)))\n\
                  (defmacro wrap [& body] `[~@body])\n\
                  (wrap\n  (where)\n  [(where)])";
    assert_eq!(expanded(source), "[4 [5]]");
}

#[test]
fn a_macro_definition_with_test_metadata_registers_its_test() {
    let out = expanded(
        "(ns demo) (defmacro defcheck [name expr] \
         `(defn ~(vary-meta name assoc :test `(fn [] ~expr)) [] :checked)) \
         (defcheck mc (= 1 1))",
    );
    assert!(out.contains("(clojure.core/defn mc [] :checked)"), "{out}");
    assert!(
        out.contains("(clojure.core/__cljn-register-var-test! {:ns (quote demo), :name (quote mc), :var (var mc), :test (clojure.core/fn [] (= 1 1))})"),
        "{out}"
    );
}

#[test]
fn a_defmacro_returned_by_another_macro_defines_a_macro_here() {
    let source = "(ns p) (defmacro deftime [& body] `(do ~@body)) \
                  (ns app (:require [p :as p])) (defn k [] 3) \
                  (p/deftime (defmacro scaled [x] `(* ~(k) ~x))) (scaled 2)";
    assert_eq!(
        expanded(source),
        "(ns p)\n(ns app (:require [p :as p]))\n(defn k [] 3)\n(clojure.core/* 3 2)"
    );
}

#[test]
fn a_namespace_whose_expansions_define_no_macro_keeps_no_macro_table() {
    let source = "(ns p) (defmacro id [x] x) (ns app (:require [p :as p])) (p/id (defn f [] 1))";
    assert_eq!(
        expanded(source),
        "(ns p)\n(ns app (:require [p :as p]))\n(defn f [] 1)"
    );
}

#[test]
fn locals_and_parameters_shadow_user_macros_in_operator_position() {
    let source = "(defmacro twice [x] `(do ~x ~x)) \
                  [(let [twice inc] (twice 1)) ((fn [twice] (twice 2)) inc) \
                  (letfn [(twice [x] x)] (twice 3)) (twice 4)]";
    assert_eq!(
        expanded(source),
        "[(let [twice inc] (twice 1)) ((fn [twice] (twice 2)) inc) \
         (letfn [(twice [x] x)] (twice 3)) (do 4 4)]"
    );
    let binding = "(defmacro twice [x] `(do ~x ~x)) (let [a (twice 1) twice inc] [a (twice 2)])";
    assert_eq!(
        expanded(binding),
        "(let [a (do 1 1) twice inc] [a (twice 2)])",
        "a binding's own init still sees the macro"
    );
}

#[test]
fn macro_parameters_and_locals_shadow_threading_and_user_macros() {
    let source = "(defmacro twice [x] `(do ~x ~x)) \
                  (defmacro apply-twice [twice] (list twice 1)) (apply-twice inc) \
                  (let [-> list] (-> 1 2))";
    assert_eq!(expanded(source), "(inc 1)\n(let [-> list] (-> 1 2))");
}

#[test]
fn env_maps_the_visible_locals_and_is_nil_at_the_top_level() {
    let source = "(defmacro env [] (if &env [(count &env) (contains? &env 'a)] :none)) \
                  [(env) (let [a 1 {:keys [b]} {} a 2] (env)) ((fn f [x] (env)) 1)]";
    assert_eq!(
        expanded(source),
        "[:none (let [a 1 {:keys [b]} {} a 2] [2 true]) ((fn f [x] [2 false]) 1)]"
    );
}

#[test]
fn macros_can_call_helpers_defined_in_top_level_lexical_forms() {
    let source = "(let [captured 1] (when true (defn helper [x] (+ captured x))))
                  (defmacro result [] (helper 41))
                  (println (result))";
    assert!(expanded(source).ends_with("(println 42)"));
}
