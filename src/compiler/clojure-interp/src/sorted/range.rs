//! Indexed range traversal for the bootstrap's ordered map and set storage.

use super::Sorted;
use crate::{Control, EvalError, Interp, E};
use clojure_span::Span;
use clojure_value::{Items, Keyed, List, Value};

/* ABI flags shared with 50_sorted_collections.c. */
const LOW: i64 = 1;
const HIGH: i64 = 2;
const LOW_OPEN: i64 = 4;
const HIGH_OPEN: i64 = 8;
const DESCENDING: i64 = 16;
const REQUIRE_START: i64 = 32;

struct Bounds<'a> {
    low: &'a Value,
    high: &'a Value,
    flags: i64,
}

impl Interp {
    /// Returns the selected sorted range in traversal order.
    pub(super) fn sorted_range(&mut self, args: &[Value], span: Option<Span>) -> E {
        let [coll, low, high, Value::Int(flags)] = args else {
            return Err(EvalError {
                msg: "sorted-range: argumentos inválidos".into(),
                span,
            }
            .into());
        };
        let Some(sorted) = Sorted::of(coll) else {
            return Err(EvalError {
                msg: "sorted-range: coleção ordenada inválida".into(),
                span,
            }
            .into());
        };
        let bounds = Bounds {
            low,
            high,
            flags: *flags,
        };
        match sorted {
            Sorted::Map(items) => self.range_items(&items, bounds, span, |(key, value)| {
                Value::Vector(vec![key.clone(), value.clone()].into())
            }),
            Sorted::Set(items) => self.range_items(&items, bounds, span, Value::clone),
        }
    }

    /// Finds the endpoints using the collection comparator and materializes only the slice.
    fn range_items<T: Keyed>(
        &mut self,
        items: &Items<T>,
        bounds: Bounds<'_>,
        span: Option<Span>,
        convert: impl Fn(&T) -> Value,
    ) -> E {
        let len = items.as_slice().len();
        let lower = self.range_index(items, bounds.low, bounds.flags & LOW != 0, 0, span)?;
        let upper = self.range_index(items, bounds.high, bounds.flags & HIGH != 0, len, span)?;
        let descending = bounds.flags & DESCENDING != 0;
        if bounds.flags & REQUIRE_START != 0
            && ((!descending && lower.0 == len) || (descending && upper.1 == 0))
        {
            return Ok(Value::Nil);
        }
        let start = if bounds.flags & LOW_OPEN != 0 {
            lower.1
        } else {
            lower.0
        };
        let end = if bounds.flags & HIGH_OPEN != 0 {
            upper.0
        } else {
            upper.1
        };
        let slice = items.as_slice().get(start..end).unwrap_or_default();
        let values = if descending {
            slice.iter().rev().map(convert).collect()
        } else {
            slice.iter().map(convert).collect()
        };
        Ok(Value::List(List::from_vec(values)))
    }

    /// Returns the insertion positions before and after an equal key.
    fn range_index<T: Keyed>(
        &mut self,
        items: &Items<T>,
        key: &Value,
        bounded: bool,
        default: usize,
        span: Option<Span>,
    ) -> Result<(usize, usize), Control> {
        if !bounded {
            return Ok((default, default));
        }
        let found = items.search_with(key, |a, b| self.compare_in(items.order(), a, b, span))?;
        Ok(match found {
            Ok(index) => (index, index + 1),
            Err(index) => (index, index),
        })
    }
}
