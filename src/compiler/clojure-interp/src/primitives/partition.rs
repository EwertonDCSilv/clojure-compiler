//! `partition` of the bootstrap `clojure.core` (#968).
//!
//! Macros such as `clojure.template/do-template`, the shape behind
//! `clojure.test/are`, group their arguments with `partition`. This native
//! builds every chunk eagerly, and a nonpositive size or step, which would
//! make the JVM's lazy sequence infinite, is an error instead. A build
//! session replaces it with the compiled core's lazy `partition`, which also
//! takes an infinite source (#1285); a session without the compiled core
//! keeps this one.

use super::{install_fn, seq_or_err};
use crate::Interp;
use clojure_value::{List, Value};

/// Installs `partition` with its 2-, 3- and 4-argument arities into `it`.
pub(super) fn install(it: &mut Interp) {
    install_fn(it, "partition", |a| {
        let spec = Spec::of(a)?;
        Ok(chunks_value(partition(&spec)))
    });
}

/// The decoded arguments of one `partition` call.
#[derive(Debug)]
struct Spec {
    /// Items per chunk.
    size: usize,
    /// Items between the starts of consecutive chunks.
    step: usize,
    /// Items that complete the last chunk, when the 4-argument arity gives them.
    pad: Option<Vec<Value>>,
    /// The items being partitioned.
    items: Vec<Value>,
}

impl Spec {
    /// Decodes `(n coll)`, `(n step coll)` or `(n step pad coll)`.
    fn of(a: &[Value]) -> Result<Spec, String> {
        let (size, step, pad, coll) = match a {
            [n, coll] => (n, n, None, coll),
            [n, step, coll] => (n, step, None, coll),
            [n, step, pad, coll] => (n, step, Some(seq_or_err(pad)?), coll),
            _ => {
                return Err(format!(
                    "partition requer 2 a 4 argumentos, recebeu {}",
                    a.len()
                ))
            }
        };
        Ok(Spec {
            size: positive(size)?,
            step: positive(step)?,
            pad,
            items: seq_or_err(coll)?,
        })
    }
}

/// `v` as a chunk size or step, which must be a positive long.
fn positive(v: &Value) -> Result<usize, String> {
    match v {
        Value::Int(n) if *n > 0 => usize::try_from(*n).map_err(|_| too_large(*n)),
        Value::Int(n) => Err(format!(
            "partition: tamanho e passo precisam ser positivos, recebeu {n}"
        )),
        other => Err(format!(
            "partition: esperava inteiro, recebeu {}",
            other.type_name()
        )),
    }
}

/// The error for a size beyond the host's address range.
fn too_large(n: i64) -> String {
    format!("partition: tamanho {n} grande demais")
}

/// The chunks of `spec.items`: full chunks every `step` items, then, with a
/// pad, one last chunk completed from the pad up to `size` items.
fn partition(spec: &Spec) -> Vec<Vec<Value>> {
    let mut chunks = Vec::new();
    let mut start = 0;
    while start < spec.items.len() {
        let end = start.saturating_add(spec.size);
        if end <= spec.items.len() {
            chunks.push(spec.items[start..end].to_vec());
        } else {
            if let Some(pad) = &spec.pad {
                chunks.push(padded(&spec.items[start..], pad, spec.size));
            }
            break;
        }
        start = start.saturating_add(spec.step);
    }
    chunks
}

/// The last chunk: `tail` followed by `pad` items, at most `size` in all.
fn padded(tail: &[Value], pad: &[Value], size: usize) -> Vec<Value> {
    tail.iter().chain(pad).take(size).cloned().collect()
}

/// The list of chunk lists that `partition` returns.
fn chunks_value(chunks: Vec<Vec<Value>>) -> Value {
    Value::List(List::from_vec(
        chunks
            .into_iter()
            .map(|chunk| Value::List(List::from_vec(chunk)))
            .collect(),
    ))
}

#[cfg(test)]
#[path = "../../tests/unit/partition/mod.rs"]
mod tests;
