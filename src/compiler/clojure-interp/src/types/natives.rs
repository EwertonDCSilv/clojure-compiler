//! The natives of the type forms of the build-time interpreter (#1267):
//! the constructors `__new-type`, `__new-record` and `__map->record` that
//! `->T`, `map->T` and `(T. args)` call, the field read `__type-field`, the
//! mutable field write `__type-field-set!` (#1306), and
//! `record?`. A type instance is a [`HostObject`] whose slots are its
//! fields; a record is a map annotated with its [`RecordType`].

use crate::Interp;
use clojure_syntax::Name;
use clojure_value::{HostObject, NativeFn, PMap, RecordType, Value};
use std::rc::Rc;

/// Installs the natives the type forms expand to, and `record?`. They see
/// the metadata of their arguments, so a record stored in a field stays one.
pub(crate) fn install(it: &mut Interp) {
    let record_p = |args: &[Value]| match args {
        [value] => Ok(Value::Bool(value.record_type().is_some())),
        _ => Err("record? requer 1 argumento".to_string()),
    };
    let natives: [(&'static str, Native); 6] = [
        ("__new-type", new_type),
        ("__new-record", new_record),
        ("__map->record", map_to_record),
        ("__type-field", type_field),
        ("__type-field-set!", set_type_field),
        ("record?", record_p),
    ];
    for (name, native) in natives {
        it.define(name, Value::Native(NativeFn::keeping_meta(name, native)));
    }
}

/// A native of this module.
type Native = fn(&[Value]) -> Result<Value, String>;

/// `(__new-type 'class [values])`: the type instance with those fields.
fn new_type(args: &[Value]) -> Result<Value, String> {
    let [Value::Symbol(class), Value::Vector(values)] = args else {
        return Err("__new-type requer a classe e o vetor de campos".to_string());
    };
    let object = HostObject::new(class.to_string(), values.to_vec());
    Ok(Value::Host(Rc::new(object)))
}

/// `(__new-record 'class [keys] [values])`: the record with those fields.
fn new_record(args: &[Value]) -> Result<Value, String> {
    let [Value::Symbol(class), Value::Vector(keys), Value::Vector(values)] = args else {
        return Err("__new-record requer a classe, as chaves e os valores".to_string());
    };
    let entries = keys.to_vec().into_iter().zip(values.to_vec()).collect();
    Ok(record(class, keys.to_vec(), entries))
}

/// `(__map->record 'class [keys] m)`: the record whose declared fields are
/// the values of `m`, nil when absent, followed by the other entries of `m`.
fn map_to_record(args: &[Value]) -> Result<Value, String> {
    let [Value::Symbol(class), Value::Vector(keys), map] = args else {
        return Err("map->record requer um mapa".to_string());
    };
    let Value::Map(map) = map.unmeta() else {
        return Err("map->record requer um mapa".to_string());
    };
    let keys = keys.to_vec();
    let mut entries: Vec<(Value, Value)> = keys
        .iter()
        .map(|key| (key.clone(), map.get(key).cloned().unwrap_or(Value::Nil)))
        .collect();
    entries.extend(
        map.to_vec()
            .into_iter()
            .filter(|(key, _)| !keys.contains(key)),
    );
    Ok(record(class, keys, entries))
}

/// The record of class `class`, declared field keys `keys`, with `entries`.
fn record(class: &Name, keys: Vec<Value>, entries: Vec<(Value, Value)>) -> Value {
    let record = RecordType {
        class: class.to_string().into(),
        fields: keys,
    };
    let fields = Value::Map(PMap::from_pairs(entries));
    Value::record_with_meta(Some(Rc::new(record)), fields, Value::Nil)
}

/// `(__type-field target {"class" index} :field)`: the field of a record by
/// key, or of a type instance by the index its class has.
fn type_field(args: &[Value]) -> Result<Value, String> {
    let [target, Value::Map(indices), key] = args else {
        return Err("__type-field requer o alvo, os índices e o campo".to_string());
    };
    let found = match target.unmeta() {
        Value::Map(fields) if target.record_type().is_some() => fields.get(key).cloned(),
        Value::Host(object) => indices
            .get(&Value::str(object.class.as_str()))
            .and_then(|index| match index {
                Value::Int(index) => usize::try_from(*index).ok(),
                _ => None,
            })
            .and_then(|index| object.slot(index)),
        _ => None,
    };
    found.ok_or_else(|| {
        let key = clojure_value::pr_str(key);
        format!("campo não encontrado: {key} em {}", target.type_name())
    })
}

/// `(__type-field-set! target {"class" index} :field value)`: replaces the
/// mutable field of a type instance with `value`, which it returns (#1306).
fn set_type_field(args: &[Value]) -> Result<Value, String> {
    let [Value::Host(object), Value::Map(indices), _, value] = args else {
        return Err("set! de campo requer uma instância de deftype".to_string());
    };
    let index = match indices.get(&Value::str(object.class.as_str())) {
        Some(Value::Int(index)) => usize::try_from(*index).ok(),
        _ => None,
    };
    match index {
        Some(index) if object.set_slot(index, value.clone()) => Ok(value.clone()),
        _ => Err(format!("campo não encontrado em {}", object.class)),
    }
}
