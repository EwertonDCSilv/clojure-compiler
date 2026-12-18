//! Rejects duplicate map keys and set elements while literals are read.
//!
//! Clojure 1.12.5 builds map and set literals with `createWithCheck`, so a
//! duplicate fails at read time. Equality here is Clojure value equality on
//! reader forms, decided through [`value_key`]: metadata is ignored, lists and
//! vectors with equal elements are equal, sets and maps ignore order, `0.0`
//! equals `-0.0`, every `##NaN` is the same value (the JVM reader shares one
//! boxed NaN), and regex literals never equal anything. Forms that could only
//! coincide at run time, such as `x` and `y`, are distinct.

use crate::Reader;
use clojure_diagnostics::Diagnostic;
use clojure_syntax::{Form, SForm};
use std::collections::HashMap;

/// Literal whose entries must be pairwise distinct.
#[derive(Clone, Copy)]
pub(crate) enum DistinctEntries {
    /// Keys of a `{...}` map literal.
    MapKeys,
    /// Elements of a `#{...}` set literal.
    SetElements,
}

impl Reader<'_> {
    /// Reports E0031 on the first entry equal to an earlier one.
    ///
    /// The span marks the repeated entry; a note gives the line and column of
    /// the first occurrence.
    ///
    /// # Errors
    ///
    /// Returns E0031 when two entries have equal read values.
    pub(super) fn reject_duplicates<'f>(
        &self,
        kind: DistinctEntries,
        entries: impl IntoIterator<Item = &'f SForm>,
    ) -> Result<(), Diagnostic> {
        let Some((first, repeated)) = first_duplicate(entries) else {
            return Ok(());
        };
        let what = match kind {
            DistinctEntries::MapKeys => "chave duplicada no mapa",
            DistinctEntries::SetElements => "elemento duplicado no set",
        };
        let (line, column) = line_column(self.text, first.span.start);
        Err(self
            .err(
                "E0031",
                format!("{what}: `{}`", repeated.node.strip_meta()),
                repeated.span,
            )
            .with_note(format!(
                "primeira ocorrência na linha {line}, coluna {column}"
            )))
    }
}

/// Returns the earliest pair `(first, repeated)` of entries with equal values.
///
/// Runs in time linear in the total size of the entries, plus sorting inside
/// nested sets and maps.
fn first_duplicate<'f>(
    entries: impl IntoIterator<Item = &'f SForm>,
) -> Option<(&'f SForm, &'f SForm)> {
    let mut seen = HashMap::new();
    for entry in entries {
        let Some(key) = value_key(&entry.node) else {
            continue;
        };
        if let Some(first) = seen.get(&key) {
            return Some((*first, entry));
        }
        seen.insert(key, entry);
    }
    None
}

/// Builds a key that two forms share exactly when their read values are equal.
///
/// Returns `None` for a form that equals no other literal: a regex, or a
/// collection that contains one.
fn value_key(form: &Form) -> Option<String> {
    let key = match form {
        Form::Meta { form, .. } => return value_key(&form.node),
        Form::Regex(_) => return None,
        Form::Nil => "nil".to_string(),
        Form::Bool(value) => format!("b:{value}"),
        Form::Int(value) => format!("i:{value}"),
        Form::Float(value) => float_key(*value),
        Form::Char(value) => format!("c:{value:?}"),
        Form::Str(value) => format!("s:{value:?}"),
        Form::Symbol(name) => format!("y:{:?}", name.to_string()),
        Form::Keyword(name) => format!("k:{:?}", name.to_string()),
        Form::List(items) | Form::Vector(items) => format!("q[{}]", item_keys(items)?.join(",")),
        Form::Set(items) => format!("t[{}]", sorted(item_keys(items)?).join(",")),
        Form::Map(pairs) => format!("m[{}]", sorted(pair_keys(pairs)?).join(",")),
    };
    Some(key)
}

/// Keys a float so that `0.0` matches `-0.0` and every NaN matches NaN.
fn float_key(value: f64) -> String {
    if value.is_nan() {
        "f:NaN".to_string()
    } else if value == 0.0 {
        "f:0".to_string()
    } else {
        format!("f:{value:?}")
    }
}

/// Keys of every item, or None when one has no comparable key.
fn item_keys(items: &[SForm]) -> Option<Vec<String>> {
    items.iter().map(|item| value_key(&item.node)).collect()
}

/// Keys of map entries as `key=value`, or None.
fn pair_keys(pairs: &[(SForm, SForm)]) -> Option<Vec<String>> {
    pairs
        .iter()
        .map(|(key, value)| {
            Some(format!(
                "{}={}",
                value_key(&key.node)?,
                value_key(&value.node)?
            ))
        })
        .collect()
}

/// `keys` in order, so set and map keys ignore element order.
fn sorted(mut keys: Vec<String>) -> Vec<String> {
    keys.sort_unstable();
    keys
}

/// Converts a byte offset into a one-based line and character column, with
/// the same LF, CR, and CRLF line rule as the diagnostics [`clojure_span::SourceMap`].
fn line_column(text: &str, offset: u32) -> (usize, usize) {
    let position = clojure_span::line_col_of(text, offset);
    (position.line as usize, position.col as usize)
}

#[cfg(test)]
#[path = "../tests/unit/duplicates/mod.rs"]
mod tests;
