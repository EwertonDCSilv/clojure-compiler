//! The JVM class hierarchy of native values, shared by both engines (#1305).
//!
//! `type` and `class` name native values by the JVM class of the matching
//! Clojure value, and `isa?`, multimethod dispatch and protocol extension
//! compare those class names as the JVM compares classes. The native runtime
//! owns the parent table of those classes: the `class_parents` array of
//! `clojure-codegen/runtime/105_class_hierarchy.c`, generated from Clojure
//! 1.12.5 on JDK 21. This module reads the same array from that source text,
//! so the bootstrap interpreter walks the runtime's table instead of a copy.
//!
//! ABI: the parser accepts exactly the array's shape, rows of
//! `{"class", "parent parent ..."}` where the parents may be split into
//! adjacent string literals, between `class_parents[] = {` and `};`. A unit
//! test pins the row count, so a change of shape fails at test time.

use std::collections::HashMap;
use std::sync::OnceLock;

/// The runtime fragment that defines the parent table.
const RUNTIME_SOURCE: &str = include_str!("../../clojure-codegen/runtime/105_class_hierarchy.c");

/// The line that opens the table in [`RUNTIME_SOURCE`].
const TABLE_START: &str = "class_parents[] = {";

/// The superclass and the directly implemented interfaces of class `name`, by
/// fully qualified name, or an empty slice for a class the table omits (a
/// parentless class, `java.lang.Object`, or a class outside it).
pub fn parents(name: &str) -> &'static [&'static str] {
    table().get(name).map_or(&[], Vec::as_slice)
}

/// Whether class `child` is `ancestor` or descends from it through the parent
/// table, as `cljn_class_isa` decides it, without its rule that every name
/// descends from `java.lang.Object`. Terminates because the JVM hierarchy is
/// acyclic; O(table size) at worst.
pub fn table_isa(child: &str, ancestor: &str) -> bool {
    child == ancestor
        || parents(child)
            .iter()
            .any(|parent| table_isa(parent, ancestor))
}

/// The parent table, parsed from [`RUNTIME_SOURCE`] on first use.
///
/// INVARIANT: the cache is written once and only read afterwards.
fn table() -> &'static HashMap<&'static str, Vec<&'static str>> {
    static TABLE: OnceLock<HashMap<&'static str, Vec<&'static str>>> = OnceLock::new();
    TABLE.get_or_init(|| parse(RUNTIME_SOURCE).into_iter().collect())
}

/// The rows of the `class_parents` array in C `source`, in order: each class
/// name with its parent names. Empty when the array is missing.
fn parse(source: &str) -> Vec<(&str, Vec<&str>)> {
    let Some(start) = source.find(TABLE_START) else {
        return Vec::new();
    };
    let body = &source[start + TABLE_START.len()..];
    let body = body.find("};").map_or(body, |end| &body[..end]);
    body.split('{').filter_map(parse_row).collect()
}

/// The class and parents of one row's text after its `{`: the first string
/// literal names the class, and the literals after it, concatenated as C
/// concatenates adjacent literals, list the parents separated by spaces.
fn parse_row(row: &str) -> Option<(&str, Vec<&str>)> {
    let row = row.split('}').next()?;
    let mut literals = row.split('"').skip(1).step_by(2);
    let name = literals.next()?;
    let parents = literals.flat_map(str::split_whitespace).collect();
    Some((name, parents))
}

#[cfg(test)]
#[path = "../tests/unit/class_hierarchy/mod.rs"]
mod tests;
