//! Unit tests for reify_protocols.rs.

use super::*;

/// The forms `lower` gives for `source`, printed and joined by newlines.
fn lowered(source: &str) -> String {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    lower(&forms)
        .iter()
        .map(|f| f.node.to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

const PROTOCOLS: &str = "(defprotocol P (m [x]) (n [x y] [x y z])) (defprotocol Q (q [x]))";

#[test]
fn a_reify_of_program_protocols_becomes_its_own_type_before_its_form() {
    let out = lowered(&format!(
        "{PROTOCOLS} (ns my-app.core) (defn f [k] (reify P (m [_] k) (n [_ a] a) (n [_ a b] b) Q (q [this] this)))"
    ));
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 5, "{out}");
    assert_eq!(
        lines[3],
        "(deftype* my-app.core/reify__0 my_app.core$reify__0 \
         [__cljn-reify-methods __cljn-reify-meta] :implements [P Q] \
         (m [p0] ((clojure.core/nth __cljn-reify-methods 0) p0)) \
         (n [p0 p1] ((clojure.core/nth __cljn-reify-methods 1) p0 p1)) \
         (n [p0 p1 p2] ((clojure.core/nth __cljn-reify-methods 1) p0 p1 p2)) \
         (q [p0] ((clojure.core/nth __cljn-reify-methods 2) p0)) \
         (-meta [p0] __cljn-reify-meta) \
         (-with-meta [p0 p1] (clojure.core/__cljn-host-object (quote my_app.core$reify__0) \
         [[__cljn-reify-methods p1]])))"
    );
    assert_eq!(
        lines[4],
        "(defn f [k] (reify__0. [(fn* ([_] k)) (fn* ([_ a] a) ([_ a b] b)) (fn* ([this] this))] nil))"
    );
}

#[test]
fn core_interface_methods_take_the_names_of_their_capabilities() {
    let out = lowered(&format!(
        "{PROTOCOLS} (def r (reify clojure.lang.Counted (count [_] 1) \
           clojure.lang.IFn (invoke [_] 0) (invoke [_ a] a) Object (toString [_] \"r\") (equals [_ o] false)))"
    ));
    for stub in [
        "(-count [p0] ((clojure.core/nth __cljn-reify-methods 0) p0))",
        "(-invoke [p0] ((clojure.core/nth __cljn-reify-methods 1) p0))",
        "(-invoke [p0 p1] ((clojure.core/nth __cljn-reify-methods 1) p0 p1))",
        "(__cljn-record-to-string [p0] ((clojure.core/nth __cljn-reify-methods 2) p0))",
        "(-equals [p0 p1] ((clojure.core/nth __cljn-reify-methods 3) p0 p1))",
    ] {
        assert!(out.contains(stub), "{stub} in {out}");
    }
    assert!(
        out.contains(":implements [clojure.lang.Counted clojure.lang.IFn Object]"),
        "{out}"
    );
}

#[test]
fn nested_and_successive_reify_sites_get_distinct_classes() {
    let out = lowered(&format!(
        "{PROTOCOLS} (def a (reify Q (q [_] (reify Q (q [_] 1))))) (def b (clojure.core/reify Q (q [_] 2)))"
    ));
    assert!(out.contains("user/reify__0 user$reify__0"), "{out}");
    assert!(out.contains("user/reify__1 user$reify__1"), "{out}");
    assert!(out.contains("user/reify__2 user$reify__2"), "{out}");
    assert!(
        out.contains("(def a (reify__1. [(fn* ([_] (reify__0. [(fn* ([_] 1))] nil)))] nil))"),
        "{out}"
    );
}

#[test]
fn unsupported_sections_methods_and_parameters_stay_unchanged() {
    for reify in [
        "(reify java.lang.Runnable (run [_] 1))",
        "(reify P (m [_] 1) clojure.lang.IPersistentCollection (cons [_ x] x))",
        "(reify clojure.lang.Counted (size [_] 1))",
        "(reify Object (toString [_ extra] \"x\"))",
        "(reify P (missing [_] 1))",
        "(reify P (m [_ extra] 1))",
        "(reify P (m [[a b]] a))",
        "(reify P (m [_ & more] more))",
        "(reify)",
    ] {
        let source = format!("{PROTOCOLS} (def r {reify})");
        let out = lowered(&source);
        assert!(!out.contains("deftype*"), "{reify} -> {out}");
        assert!(
            out.ends_with(&format!("(def r {reify})")),
            "{reify} -> {out}"
        );
    }
}

#[test]
fn quoted_data_and_macro_bodies_are_not_rewritten() {
    let out = lowered(&format!(
        "{PROTOCOLS} (def d (quote (reify Q (q [_] 1)))) (defmacro mk [] (reify Q (q [_] 2)))"
    ));
    assert!(!out.contains("deftype*"), "{out}");
}

#[test]
fn a_protocol_named_by_its_qualified_class_is_found_by_its_short_name() {
    let out = lowered(&format!("{PROTOCOLS} (def r (reify user.Q (q [_] 1)))"));
    assert!(out.contains(":implements [user.Q]"), "{out}");
}
