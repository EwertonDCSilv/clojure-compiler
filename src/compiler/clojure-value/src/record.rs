//! Records of the build-time interpreter (#1267).
//!
//! A `defrecord` instance is a [`Value::Meta`] wrapper whose
//! [`Annotated::record`] names its [`RecordType`] and whose value is the
//! map of its fields, the declared ones first. The map's primitives
//! therefore work on a record unchanged; equality, printing and the class
//! tests read the record type. A record keeps its type through `assoc`,
//! `conj` and `with-meta`, and turns into a plain map when a declared
//! field is removed, as on the JVM.

use crate::{Annotated, Value};
use std::rc::Rc;

/// The class of a record and the keys of its declared fields.
#[derive(Debug, PartialEq)]
pub struct RecordType {
    /// The fully qualified class name, such as `app.Point`.
    pub class: Rc<str>,
    /// The declared fields as keywords, in declaration order.
    pub fields: Vec<Value>,
}

impl Value {
    /// The record of type `record` with fields map `fields` and metadata
    /// `meta`, nil or a map; the plain `fields` when `record` is `None`.
    pub fn record_with_meta(record: Option<Rc<RecordType>>, fields: Value, meta: Value) -> Value {
        if record.is_none() && matches!(meta, Value::Nil) {
            return fields;
        }
        Value::Meta(Rc::new(Annotated {
            value: fields,
            meta,
            record,
        }))
    }

    /// The record type of a record, or `None` for any other value.
    pub fn record_type(&self) -> Option<&Rc<RecordType>> {
        match self {
            Value::Meta(annotated) => annotated.record.as_ref(),
            _ => None,
        }
    }
}

impl Annotated {
    /// `result`, the plain result of a native that keeps the metadata of
    /// this value, with this value's metadata and, when `result` is a map
    /// that still holds every declared field, its record type.
    pub fn annotate(&self, result: Value) -> Result<Value, String> {
        let record = self
            .record
            .as_ref()
            .filter(|record| holds_fields(&result, record));
        match record {
            Some(record) => Ok(Value::record_with_meta(
                Some(record.clone()),
                result,
                self.meta.clone(),
            )),
            None => result.with_meta(self.meta.clone()),
        }
    }
}

/// Whether `value` is a map that holds every declared field of `record`.
fn holds_fields(value: &Value, record: &RecordType) -> bool {
    match value {
        Value::Map(map) => record.fields.iter().all(|key| map.get(key).is_some()),
        _ => false,
    }
}

#[cfg(test)]
#[path = "../tests/unit/record/mod.rs"]
mod tests;
