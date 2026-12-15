//! The class tables of `Class/forName` (#907) and constructor reflection (#933).
//!
//! Classes are fixed at build time, so `(Class/forName name)` looks `name` up in
//! a synthesized `clojure.core/__cljn-class-names` function, which the
//! reflection pass ([`crate::reflection`]) appends when a program uses
//! `Class/forName`. It maps each fully qualified JVM class name string to the
//! native class value:
//!
//! - every registered host class that resolves under the build's
//!   [`JdkEmulation`], and every class of the native value hierarchy, to its
//!   name symbol;
//! - every `deftype` class to its class symbol, the munged namespace and name;
//! - every record of namespace `a.b-c` named `R`, JVM class `a.b_c.R`, to its
//!   name keyword `:R`, as `class` returns it.
//!
//! [`static_extra_args`] passes the table to the compiled-core `forName`
//! functions as their last argument. It passes the constructor table of
//! [`crate::constructor_table`] to `Reflector/invokeConstructor` and
//! `Reflector/invokeStaticMethod`, and [`instance_extra_args`] passes it to
//! `.getConstructors`.

use crate::host_classes::{find_class, registry, HostClass};
use crate::top_level::{form_ns, match_defrecord};
use crate::type_names::HIERARCHY_CLASSES;
use crate::JdkEmulation;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use std::collections::{BTreeMap, HashMap};

/// The build facts that decide which classes exist.
pub(crate) struct BuildClasses<'a> {
    /// Each `deftype` short name to its class name, from [`crate::deftypes::lower`].
    pub(crate) deftypes: &'a HashMap<String, String>,
    /// Whether the emulated JDK classes resolve (#893).
    pub(crate) emulation: JdkEmulation,
}

/// Whether symbol `name` calls a member that reads a class table:
/// `Class/forName`, `Reflector/invokeConstructor`,
/// `Reflector/invokeStaticMethod` (by short or full class name) or
/// `.getConstructors`.
pub(crate) fn uses_class_tables(name: &Name) -> bool {
    match (name.ns.as_deref(), name.name.as_str()) {
        (Some("Class" | "java.lang.Class"), "forName") => true,
        (Some("Reflector" | "clojure.lang.Reflector"), member) => {
            matches!(member, "invokeConstructor" | "invokeStaticMethod")
        }
        (None, member) => member == ".getConstructors",
        _ => false,
    }
}

/// The JVM class name of record `name` defined in namespace `ns`.
fn record_class_name(ns: &str, name: &str) -> String {
    format!("{}.{name}", ns.replace('-', "_"))
}

/// The `"name" class-value` entries of the class table of `forms`.
fn class_entries(forms: &[SForm], classes: &BuildClasses<'_>) -> BTreeMap<String, String> {
    let quoted = |name: &str| (format!("{name:?}"), format!("(quote {name})"));
    let mut entries: BTreeMap<String, String> = registry()
        .filter(|class| find_class(class.name, classes.emulation).is_some())
        .map(|class: &HostClass| quoted(class.name))
        .chain(HIERARCHY_CLASSES.iter().map(|name| quoted(name)))
        .chain(classes.deftypes.values().map(|class| quoted(class)))
        .collect();
    let mut ns = String::from("user");
    for form in forms {
        if let Some(name) = form_ns(form) {
            ns = name;
        } else if let Some((name, _)) = match_defrecord(form) {
            entries.insert(
                format!("{:?}", record_class_name(&ns, &name)),
                format!(":{name}"),
            );
        }
    }
    entries
}

/// The Clojure source of `__cljn-class-names` for `forms`, in namespace
/// `clojure.core`.
pub(crate) fn table_source(forms: &[SForm], classes: &BuildClasses<'_>) -> String {
    let entries: Vec<String> = class_entries(forms, classes)
        .into_iter()
        .map(|(name, value)| format!("{name} {value}"))
        .collect();
    format!(
        "(defn __cljn-class-names [] {{{}}})\n{}",
        entries.join(" "),
        crate::constructor_table::table_source(forms, classes.deftypes)
    )
}

/// The call `(clojure.core/<table>)` of synthesized table function `table`.
fn table_call(table: &str, span: Span) -> Vec<SForm> {
    let function = Form::Symbol(Name::qualified("clojure.core", table));
    vec![Spanned::new(
        Form::List(vec![Spanned::new(function, span)]),
        span,
    )]
}

/// The arguments appended to the compiled-core call of static `member` of
/// `host`: the class table for `Class/forName`, the constructor table for the
/// `Reflector` invocations, none otherwise.
pub(crate) fn static_extra_args(host: &HostClass, member: &str, span: Span) -> Vec<SForm> {
    match (host.name, member) {
        ("java.lang.Class", "forName") => table_call("__cljn-class-names", span),
        ("clojure.lang.Reflector", _) => table_call("__cljn-constructor-table", span),
        _ => Vec::new(),
    }
}

/// The arguments appended to the compiled-core call of instance method `method`
/// with `argc` arguments: the constructor table for `.getConstructors`, none
/// otherwise.
pub(crate) fn instance_extra_args(method: &str, argc: usize, span: Span) -> Vec<SForm> {
    if method == "getConstructors" && argc == 0 {
        table_call("__cljn-constructor-table", span)
    } else {
        Vec::new()
    }
}

#[cfg(test)]
#[path = "../tests/unit/class_names/mod.rs"]
mod tests;
