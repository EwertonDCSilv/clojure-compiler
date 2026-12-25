//! Unit tests for record.rs.

use super::*;
use crate::{pr_str, PMap};
use clojure_syntax::Name;

fn key(name: &str) -> Value {
    Value::keyword(Name::simple(name))
}

fn fields(pairs: &[(&str, i64)]) -> Value {
    let pairs = pairs
        .iter()
        .map(|(k, v)| (key(k), Value::Int(*v)))
        .collect();
    Value::Map(PMap::from_pairs(pairs))
}

fn point_type(class: &str) -> Rc<RecordType> {
    Rc::new(RecordType {
        class: class.into(),
        fields: vec![key("x"), key("y")],
    })
}

fn point(class: &str, x: i64, y: i64) -> Value {
    Value::record_with_meta(
        Some(point_type(class)),
        fields(&[("x", x), ("y", y)]),
        Value::Nil,
    )
}

#[test]
fn a_record_prints_its_class_and_equals_only_a_record_of_that_class() {
    let p = point("app.Point", 1, 2);
    assert_eq!(pr_str(&p), "#app.Point{:x 1, :y 2}");
    assert_eq!(p, point("app.Point", 1, 2));
    assert_ne!(p, point("app.Other", 1, 2));
    assert_ne!(p, fields(&[("x", 1), ("y", 2)]));
    assert_eq!(p.meta(), Value::Nil);
    assert_eq!(p.record_type().map(|r| &*r.class), Some("app.Point"));
}

#[test]
fn a_record_keeps_its_type_through_metadata_and_kept_fields() {
    let p = point("app.Point", 1, 2);
    let meta = fields(&[("line", 3)]);
    let tagged = p.with_meta(meta.clone()).unwrap();
    assert_eq!(tagged.meta(), meta);
    assert!(tagged.record_type().is_some());
    assert!(tagged
        .with_meta(Value::Nil)
        .unwrap()
        .record_type()
        .is_some());
    assert!(p.with_meta(Value::Int(1)).is_err());
    let Value::Meta(annotated) = &tagged else {
        panic!("a record is annotated");
    };
    let assoced = annotated
        .annotate(fields(&[("x", 1), ("y", 2), ("z", 3)]))
        .unwrap();
    assert_eq!(pr_str(&assoced), "#app.Point{:x 1, :y 2, :z 3}");
    assert_eq!(assoced.meta(), meta);
}

#[test]
fn removing_a_declared_field_gives_a_plain_map() {
    let p = point("app.Point", 1, 2);
    let Value::Meta(annotated) = &p else {
        panic!("a record is annotated");
    };
    let dissoced = annotated.annotate(fields(&[("x", 1)])).unwrap();
    assert!(dissoced.record_type().is_none());
    assert_eq!(pr_str(&dissoced), "{:x 1}");
    assert!(annotated
        .annotate(Value::Int(1))
        .unwrap()
        .record_type()
        .is_none());
    assert_eq!(
        Value::record_with_meta(None, Value::Int(4), Value::Nil),
        Value::Int(4)
    );
}
