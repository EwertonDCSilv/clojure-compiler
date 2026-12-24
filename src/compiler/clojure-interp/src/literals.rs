//! Evaluation of the map and set literals of the bootstrap interpreter
//! (#1201): their items evaluate left to right, and two keys or items that
//! are `=` at run time throw `java.lang.IllegalArgumentException`
//! `Duplicate key: k`, as `PersistentArrayMap.createWithCheck` and
//! `PersistentHashSet.createWithCheck` do, rather than silently collapsing.
//! A set holds its items in the JVM hash order.

use crate::exceptions::exception;
use crate::primitives::in_hash_order;
use crate::{Control, Interp, E};
use clojure_span::Span;
use clojure_syntax::SForm;
use clojure_value::{print_str, Scope, Value};
use std::rc::Rc;

/// The class a duplicate literal key throws.
const ILLEGAL_ARGUMENT: &str = "java.lang.IllegalArgumentException";

impl Interp {
    /// Evaluates the set literal `items` in `env`.
    ///
    /// # Errors
    ///
    /// Returns an item's failure, or throws `Duplicate key` at `span` for two
    /// `=` items.
    pub(crate) fn eval_set_literal(
        &mut self,
        items: &[SForm],
        env: &Option<Rc<Scope>>,
        span: Span,
    ) -> E {
        let mut set = Vec::with_capacity(items.len());
        for item in items {
            let value = self.eval(item, env)?;
            if set.contains(&value) {
                return Err(duplicate_key(&value, span));
            }
            set.push(value);
        }
        Ok(Value::Set(clojure_value::PSet::from(in_hash_order(set))))
    }

    /// Evaluates the map literal `pairs` in `env`, each key before its value.
    ///
    /// # Errors
    ///
    /// Returns a key's or value's failure, or throws `Duplicate key` at
    /// `span` for two `=` keys.
    pub(crate) fn eval_map_literal(
        &mut self,
        pairs: &[(SForm, SForm)],
        env: &Option<Rc<Scope>>,
        span: Span,
    ) -> E {
        let mut map: Vec<(Value, Value)> = Vec::with_capacity(pairs.len());
        for (key, value) in pairs {
            let key = self.eval(key, env)?;
            let value = self.eval(value, env)?;
            if map.iter().any(|(seen, _)| *seen == key) {
                return Err(duplicate_key(&key, span));
            }
            map.push((key, value));
        }
        Ok(Value::Map(clojure_value::PMap::from_pairs(map)))
    }
}

/// The `IllegalArgumentException` for duplicate `key`, which the JVM names
/// with `String.valueOf`: `nil` is `null`, strings print bare.
fn duplicate_key(key: &Value, span: Span) -> Control {
    let text = match key {
        Value::Nil => "null".to_string(),
        other => print_str(other),
    };
    let message = format!("Duplicate key: {text}");
    let error = exception(ILLEGAL_ARGUMENT, Some(&message), Value::Nil, Value::Nil);
    Control::Thrown(error, Some(span))
}

#[cfg(test)]
#[path = "../tests/unit/literals/mod.rs"]
mod tests;
