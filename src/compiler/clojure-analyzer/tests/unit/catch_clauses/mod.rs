//! Unit tests for catch_clauses.rs.

use super::*;
use crate::host_classes::find_class;

fn read(source: &str) -> Vec<SForm> {
    clojure_reader::read_all(0, source).expect("reader")
}

/// The parts of `(try ...)` source `source`, or the diagnostic text.
fn split(source: &str) -> Result<TryParts, String> {
    let forms = read(source);
    let Form::List(items) = forms[0].node.strip_meta() else {
        panic!("not a list");
    };
    split_try(&items[1..], forms[0].span).map_err(|d| format!("{} {}", d.code, d.message))
}

/// The handler of `(try ...)` source `source` as `parameter => body`.
fn handler(source: &str) -> Option<String> {
    let parts = split(source).expect("valid try");
    let span = read(source)[0].span;
    catch_handler(&parts.catches, span, &find_class).map(|(param, body)| {
        let body: Vec<String> = body.iter().map(|f| f.node.to_string()).collect();
        format!("{param} => {}", body.join(" "))
    })
}

#[test]
fn try_splits_body_catches_and_finally_in_order() {
    let parts =
        split("(try a b (catch Exception e c) (catch Throwable t d) (finally f))").expect("valid");
    assert_eq!(parts.body.len(), 2);
    let classes: Vec<&str> = parts.catches.iter().map(|c| c.class.as_str()).collect();
    assert_eq!(classes, ["Exception", "Throwable"]);
    assert_eq!(parts.catches[1].binding, "t");
    assert_eq!(parts.finally.map(|f| f.len()), Some(1));
    let qualified = split("(try a (catch cljn.io/IOException e c))").expect("valid");
    assert_eq!(qualified.catches[0].class, "cljn.io/IOException");
}

#[test]
fn malformed_try_forms_are_rejected() {
    assert_eq!(
        split("(try a (catch Exception e) b)").err().as_deref(),
        Some("E0100 try: expressão de corpo após catch/finally")
    );
    assert_eq!(
        split("(try a (finally b) (finally c))").err().as_deref(),
        Some("E0100 try: múltiplos finally")
    );
    assert_eq!(
        split("(try a (catch Exception))").err().as_deref(),
        Some("E0100 catch requer classe, binding e corpo")
    );
    assert_eq!(
        split("(try a (catch Exception [e] b))").err().as_deref(),
        Some("E0100 catch: binding deve ser um símbolo")
    );
    assert_eq!(
        split("(try a (finally b) (catch Exception e c))")
            .err()
            .as_deref(),
        Some("E0100 try: expressão de corpo após catch/finally")
    );
}

#[test]
fn catch_classes_select_by_registered_hierarchy() {
    assert_eq!(catch_match("Throwable", &find_class), CatchMatch::All);
    assert_eq!(
        catch_match("E", &find_class),
        CatchMatch::All,
        "unregistered names stay catch-all"
    );
    assert_eq!(
        catch_match("cljn.io/IOException", &find_class),
        CatchMatch::All
    );
    let CatchMatch::Classes {
        classes,
        plain_values,
    } = catch_match("Exception", &find_class)
    else {
        panic!("Exception selects classes");
    };
    assert!(plain_values);
    assert!(classes.contains(&"clojure.lang.ExceptionInfo"));
    assert!(!classes.contains(&"java.lang.Throwable"));
    assert_eq!(
        catch_match("IllegalArgumentException", &find_class),
        CatchMatch::Classes {
            classes: vec![
                "java.lang.IllegalArgumentException",
                "java.lang.NumberFormatException",
                "java.util.regex.PatternSyntaxException"
            ],
            plain_values: false,
        }
    );
}

#[test]
fn single_catch_all_keeps_its_binding_and_body() {
    assert_eq!(
        handler("(try a (catch Throwable t (f t)))").as_deref(),
        Some("t => (f t)")
    );
    assert_eq!(handler("(try a (catch E e e))").as_deref(), Some("e => e"));
    assert_eq!(handler("(try a (finally b))"), None);
}

#[test]
fn typed_catches_test_the_host_class_and_rethrow_otherwise() {
    assert_eq!(
        handler("(try a (catch IllegalStateException e 1) (catch Throwable t 2))").as_deref(),
        Some(
            "__cljn-caught => (if (clojure.core/contains? (quote #{java.lang.IllegalStateException}) \
             (clojure.core/__cljn-host-object-class __cljn-caught)) \
             (let* [e __cljn-caught] 1) (let* [t __cljn-caught] 2))"
        )
    );
    assert_eq!(
        handler("(try a (catch Exception e 1))").as_deref(),
        Some(
            "__cljn-caught => (if (clojure.core/contains? (quote #{java.lang.Exception \
             java.lang.RuntimeException java.lang.IllegalArgumentException \
             java.lang.IllegalStateException java.lang.ArithmeticException \
             clojure.lang.ExceptionInfo java.lang.NumberFormatException \
             java.lang.ReflectiveOperationException java.lang.ClassNotFoundException \
             java.util.regex.PatternSyntaxException nil}) \
             (clojure.core/__cljn-host-object-class __cljn-caught)) \
             (let* [e __cljn-caught] 1) (throw __cljn-caught))"
        )
    );
}

#[test]
fn imported_class_names_resolve_through_the_resolver() {
    let imported = |name: &str| match name {
        "ExceptionInfo" => find_class("clojure.lang.ExceptionInfo"),
        other => find_class(other),
    };
    assert_eq!(
        catch_match("ExceptionInfo", &imported),
        CatchMatch::Classes {
            classes: vec!["clojure.lang.ExceptionInfo"],
            plain_values: false,
        }
    );
    assert_eq!(catch_match("ExceptionInfo", &find_class), CatchMatch::All);
}
