//! Unit tests for catch_clauses.rs.

use super::*;
use crate::host_classes::{HostClass, JdkEmulation};

/// The registered class `name` with JDK emulation enabled, as default builds
/// resolve classes (#893).
fn find_class(name: &str) -> Option<&'static HostClass> {
    crate::host_classes::find_class(name, JdkEmulation::Enabled)
}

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
    let handler = catch_handler(&parts.catches, span, &find_class, None).expect("known classes");
    handler.map(|(param, body)| {
        let body: Vec<String> = body.iter().map(|f| f.node.to_string()).collect();
        format!("{param} => {}", body.join(" "))
    })
}

/// The diagnostic of the handler of `(try ...)` source `source`, as
/// `code message @ start..end`.
fn handler_error(source: &str) -> String {
    let parts = split(source).expect("valid try");
    let span = read(source)[0].span;
    let error = catch_handler(&parts.catches, span, &find_class, None).expect_err("unknown class");
    let at = error.span.expect("class span");
    format!(
        "{} {} @ {}..{}",
        error.code, error.message, at.start, at.end
    )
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
    assert_eq!(catch_match("Throwable", &find_class), Some(CatchMatch::All));
    assert_eq!(
        catch_match("E", &find_class),
        None,
        "unregistered names are not classes"
    );
    let Some(CatchMatch::Classes {
        classes,
        plain_values,
    }) = catch_match("Exception", &find_class)
    else {
        panic!("Exception selects classes");
    };
    assert!(plain_values);
    assert!(classes.contains(&"clojure.lang.ExceptionInfo"));
    assert!(!classes.contains(&"java.lang.Throwable"));
    assert_eq!(
        catch_match("IllegalArgumentException", &find_class),
        Some(CatchMatch::Classes {
            classes: vec![
                "java.lang.IllegalArgumentException",
                "clojure.lang.ArityException",
                "java.lang.NumberFormatException",
                "java.util.regex.PatternSyntaxException",
                "java.nio.charset.UnsupportedCharsetException"
            ],
            plain_values: false,
        })
    );
}

#[test]
fn native_io_errors_are_the_values_thrown_directly() {
    assert_eq!(
        catch_match("cljn.io/IOException", &find_class),
        Some(CatchMatch::Classes {
            classes: Vec::new(),
            plain_values: true,
        })
    );
    assert_eq!(
        handler("(try a (catch cljn.io/IOException e (:kind e)))").as_deref(),
        Some(
            "__cljn-caught => (if (clojure.core/contains? (quote #{nil}) \
             (clojure.core/__cljn-host-object-class __cljn-caught)) \
             (let* [e __cljn-caught] (:kind e)) (throw __cljn-caught))"
        )
    );
}

#[test]
fn unregistered_catch_classes_are_e0140_at_the_class() {
    assert_eq!(
        handler_error("(try a (catch E e e))"),
        "E0140 classe do host não suportada: E @ 14..15"
    );
    assert_eq!(
        handler_error("(try a (catch Throwable t 1) (catch IllegalArgumentExeption e 2))"),
        "E0140 classe do host não suportada: IllegalArgumentExeption @ 36..59"
    );
    assert_eq!(
        handler_error("(try a (catch cljn.io/Missing e e))"),
        "E0140 classe do host não suportada: cljn.io/Missing @ 14..29"
    );
}

#[test]
fn single_catch_all_keeps_its_binding_and_body() {
    assert_eq!(
        handler("(try a (catch Throwable t (f t)))").as_deref(),
        Some("t => (f t)")
    );
    assert_eq!(
        handler("(try a (catch Throwable e e))").as_deref(),
        Some("e => e")
    );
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
             java.lang.RuntimeException java.lang.InterruptedException \
             java.lang.IllegalArgumentException clojure.lang.ArityException \
             java.lang.IllegalStateException java.lang.UnsupportedOperationException \
             java.lang.ClassCastException \
             java.lang.IndexOutOfBoundsException java.lang.StringIndexOutOfBoundsException java.lang.ArrayIndexOutOfBoundsException java.lang.ArrayStoreException \
             java.lang.NegativeArraySizeException java.lang.NullPointerException java.lang.ArithmeticException \
             clojure.lang.ExceptionInfo java.lang.NumberFormatException \
             java.lang.ReflectiveOperationException java.lang.ClassNotFoundException \
             java.util.concurrent.ExecutionException \
             java.util.regex.PatternSyntaxException java.io.IOException \
             java.io.EOFException java.io.FileNotFoundException java.io.UnsupportedEncodingException \
             java.nio.charset.UnsupportedCharsetException java.util.NoSuchElementException \
             java.nio.file.FileSystemException java.nio.file.NoSuchFileException nil}) \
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
        Some(CatchMatch::Classes {
            classes: vec!["clojure.lang.ExceptionInfo"],
            plain_values: false,
        })
    );
    assert_eq!(catch_match("ExceptionInfo", &find_class), None);
}
