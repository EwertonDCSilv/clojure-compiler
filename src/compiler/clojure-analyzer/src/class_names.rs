//! The class table of `Class/forName` (#907).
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
//! functions as their last argument.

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

/// Whether symbol `name` is `Class/forName` or `java.lang.Class/forName`.
pub(crate) fn names_for_name(name: &Name) -> bool {
    name.name == "forName" && matches!(name.ns.as_deref(), Some("Class" | "java.lang.Class"))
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
    format!("(defn __cljn-class-names [] {{{}}})\n", entries.join(" "))
}

/// The arguments appended to the compiled-core call of static `member` of
/// `host`: the class table for `Class/forName`, none otherwise.
pub(crate) fn static_extra_args(host: &HostClass, member: &str, span: Span) -> Vec<SForm> {
    if host.name != "java.lang.Class" || member != "forName" {
        return Vec::new();
    }
    let table = Form::Symbol(Name::qualified("clojure.core", "__cljn-class-names"));
    vec![Spanned::new(
        Form::List(vec![Spanned::new(table, span)]),
        span,
    )]
}

#[cfg(test)]
#[path = "../tests/unit/class_names/mod.rs"]
mod tests;
