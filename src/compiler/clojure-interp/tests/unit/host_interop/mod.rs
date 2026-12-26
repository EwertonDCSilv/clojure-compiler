//! Unit tests for host_interop.rs: Java interop evaluated by the interpreter
//! through the compiled core (#1235).

/// The printed value of `source`, or its error message, evaluated in a fresh
/// interpreter.
fn printed(source: &str) -> Result<String, String> {
    let mut interp = crate::test_support::with_core().expect("core");
    let value = interp.eval_file("t.clj", source).map_err(|e| e.msg)?;
    Ok(clojure_value::pr_str(&value))
}

#[test]
fn statics_and_static_fields_call_the_compiled_core() {
    assert_eq!(
        printed("[(Math/abs -3) (java.lang.Math/max 2 5) (Integer/parseInt \"42\")]").unwrap(),
        "[3 5 42]"
    );
    assert_eq!(
        printed("[Long/MAX_VALUE Integer/MIN_VALUE]").unwrap(),
        "[9223372036854775807 -2147483648]"
    );
}

#[test]
fn bootstrap_constants_are_read_in_zero_argument_host_calls() {
    assert_eq!(
        printed("[(Long/MAX_VALUE) (. Integer MIN_VALUE) (Character/MAX_RADIX)]"),
        Ok("[9223372036854775807 -2147483648 36]".to_string())
    );
}

#[test]
fn instance_methods_in_every_call_shape_lower_alike() {
    let source = "[(.toLowerCase \"AB\") (. \"AB\" toLowerCase) (. \"AB\" (toLowerCase))
                   (.. \"  AB \" trim toLowerCase) (.replace \"a.b\" \".\" \"/\")]";
    assert_eq!(
        printed(source).unwrap(),
        "[\"ab\" \"ab\" \"ab\" \"ab\" \"a/b\"]"
    );
}

#[test]
fn constructors_take_the_class_or_new() {
    // Printed with the class name as text, as compiled code prints it (#1280).
    assert_eq!(
        printed("[(Object.) (new Object)]").unwrap(),
        "[#object[java.lang.Object \"java.lang.Object\"] \
         #object[java.lang.Object \"java.lang.Object\"]]"
    );
}

#[test]
fn an_import_makes_the_short_class_name_resolve() {
    let source = "(ns a (:import (java.util.concurrent.atomic AtomicLong)))
                  [(.get (AtomicLong. 5)) (.get (java.util.concurrent.atomic.AtomicLong. 6))]";
    assert_eq!(printed(source), Ok("[5 6]".to_string()));
    assert_eq!(
        printed("(AtomicLong. 5)").unwrap_err(),
        "classe do host não suportada: AtomicLong"
    );
}

#[test]
fn unregistered_classes_and_members_fail_as_in_the_analyzer() {
    assert_eq!(
        printed("(Foo. 1)").unwrap_err(),
        "classe do host não suportada: Foo"
    );
    assert_eq!(
        printed("(Math/nope 1)").unwrap_err(),
        "membro do host não suportado: Math/nope com 1 argumento(s)"
    );
    assert_eq!(
        printed("(.nope \"a\")").unwrap_err(),
        "membro do host não suportado: .nope com 0 argumento(s)"
    );
}

#[test]
fn locals_and_definitions_keep_an_interop_spelling() {
    assert_eq!(
        printed("(defn new [x] [:mine x]) (new 1)").unwrap(),
        "[:mine 1]"
    );
    assert_eq!(printed("(let [.f (fn [x] (inc x))] (.f 1))").unwrap(), "2");
}

#[test]
fn class_names_are_their_class_name_symbols() {
    assert_eq!(
        printed("[String java.util.Date clojure.lang.PersistentVector]").unwrap(),
        "[java.lang.String java.util.Date clojure.lang.PersistentVector]"
    );
    assert_eq!(
        printed("(ns a (:import (java.util UUID))) UUID").unwrap(),
        "java.util.UUID"
    );
    assert_eq!(
        printed("NoSuchClass").unwrap_err(),
        "símbolo não resolvido: NoSuchClass"
    );
}

#[test]
fn the_jvm_bridge_reports_no_java_handle() {
    assert_eq!(printed("(__cljn-jvm 5 \"x\" nil)").unwrap(), "false");
    assert_eq!(printed("(__cljn-jvm 7 nil nil)").unwrap(), "false");
    assert_eq!(
        printed("(__cljn-jvm 0 \"java.util.Random\" [])").unwrap_err(),
        "ponte JVM indisponível no interpretador de bootstrap"
    );
}

#[test]
fn double_value_of_reads_decimal_text_without_big_decimal() {
    let source = "[(Double/valueOf \" -2.25 \") (Double/valueOf 2.5) (Double/parseDouble \"1e3d\")
                   (Double/isNaN (Double/valueOf \"NaN\")) (.isInfinite ##-Inf) (.isInfinite 1.0)
                   (String/valueOf :k) (float? 1.5) (double? 1) (bytes? nil)]";
    assert_eq!(
        printed(source).unwrap(),
        "[-2.25 2.5 1000.0 true true false \":k\" true false false]"
    );
}

#[test]
fn a_protocol_interface_name_is_its_class_value() {
    // schema.core names its Schema protocol's interface (#1349).
    let source = "(ns my-lib.core) (defprotocol Schema (explain [x])) my_lib.core.Schema";
    assert_eq!(printed(source).unwrap(), "my_lib.core.Schema");
    assert!(printed("(ns my-lib.core) my_lib.core.Missing").is_err());
}

#[test]
fn namespace_members_return_names_and_text_in_macro_bodies() {
    assert_eq!(
        printed(
            "(ns sample.ns)
                 (defmacro report []
                   (list 'quote [(.name *ns*) (.getName (the-ns 'sample.ns))
                                 (.toString *ns*)]))
                 (report)"
        ),
        Ok("[sample.ns sample.ns \"sample.ns\"]".to_string())
    );
}
