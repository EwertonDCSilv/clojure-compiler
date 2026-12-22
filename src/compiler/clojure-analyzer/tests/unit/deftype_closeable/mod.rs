//! Closeable recognition and validation for the internal protocol lowering.

use super::*;

#[test]
fn imported_closeable_renames_only_its_method() {
    let namespace =
        clojure_reader::read_all(0, "(ns sample (:import [java.io Closeable]))").unwrap();
    assert!(imported(&namespace[0]));
    let specs =
        clojure_reader::read_all(0, "P (close [x] :protocol) Closeable (close [x] nil)").unwrap();
    assert_eq!(normalize(&specs, false).unwrap().as_ref(), &specs);
    let normalized = normalize(&specs, true).unwrap();
    assert_eq!(normalized[1], specs[1]);
    let Form::List(items) = &normalized[3].node else {
        panic!("expected inline method");
    };
    assert!(matches!(&items[0].node, Form::Symbol(name) if name.name == CLOSE_METHOD));
}

#[test]
fn rejects_other_methods_and_remains_sensitive_to_arity() {
    for source in [
        "java.io.Closeable",
        "java.io.Closeable (close [x y] nil)",
        "java.io.Closeable (close [x] nil) (other [x] nil)",
        "java.io.Closeable (other [x] nil)",
    ] {
        let specs = clojure_reader::read_all(0, source).unwrap();
        assert!(normalize(&specs, false).is_none(), "{source}");
    }
}
