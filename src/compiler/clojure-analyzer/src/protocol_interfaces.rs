//! Protocol interfaces as `extend-type` targets (issue #416).
//!
//! On the JVM, `defprotocol` also generates a Java interface, and a record that
//! implements the protocol inline implements that interface. Extending another
//! protocol to the interface, as `io.pedestal.http.route` extends
//! `ExpandableRoutes` to `RoutingFragment`, therefore reaches every record that
//! implements `RoutingFragment` inline. Native protocols have no interface, so this
//! module rewrites `(extend-type Interface Proto methods...)`, where `Interface`
//! names a protocol of the program and no record, into one `extend-type` per
//! record that implements `Interface` inline, before
//! [`crate::records::split_inline_impls`] erases the difference between inline and
//! external implementations.
//!
//! As on the JVM, a record that implements `Proto` itself (inline or through its
//! own `extend-type`) keeps that implementation: the interface section for `Proto`
//! is not copied to it. A type that satisfies `Interface` only through
//! `extend-type` does not implement the interface and is not reached. An
//! interface without inline implementors yields no declarations. Names are
//! compared by their last dotted segment, as protocol and record names are
//! project-global in the native subset.

use crate::core_names::names_form;
use clojure_span::Spanned;
use clojure_syntax::{Form, SForm};
use std::collections::{HashMap, HashSet};

/// `forms` with every `extend-type` whose target is a protocol interface replaced
/// by the `extend-type` forms of the records that implement it inline.
pub(crate) fn expand_interface_targets(forms: &[SForm]) -> Vec<SForm> {
    let interfaces = Interfaces::collect(forms);
    forms
        .iter()
        .flat_map(|form| {
            interfaces
                .expand(form)
                .unwrap_or_else(|| vec![form.clone()])
        })
        .collect()
}

/// The program facts the rewrite needs, keyed by short names.
#[derive(Default)]
struct Interfaces {
    /// Names declared by `defprotocol`.
    protocols: HashSet<String>,
    /// Names declared by `defrecord`.
    records: HashSet<String>,
    /// Protocol name → records that implement it inline, in source order.
    implementors: HashMap<String, Vec<String>>,
    /// `(type, protocol)` pairs implemented directly, inline or by `extend-type`.
    direct: HashSet<(String, String)>,
}

impl Interfaces {
    /// Collects protocols, records, inline implementors and direct
    /// implementations from the top-level `forms`.
    fn collect(forms: &[SForm]) -> Self {
        let mut facts = Self::default();
        for form in forms {
            if let Some(items) = headed(form, "defprotocol") {
                facts.protocols.extend(items.get(1).and_then(short_symbol));
            } else if let Some(items) = headed(form, "defrecord") {
                facts.add_record(items);
            } else if let Some(items) = headed(form, "extend-type") {
                facts.add_extension(items);
            }
        }
        facts
    }

    /// Records `(defrecord Name [fields] Proto methods...)` and its inline protocols.
    fn add_record(&mut self, items: &[SForm]) {
        let Some(name) = items.get(1).and_then(short_symbol) else {
            return;
        };
        for protocol in items.iter().skip(3).filter_map(short_symbol) {
            let implementors = self.implementors.entry(protocol.clone()).or_default();
            implementors.push(name.clone());
            self.direct.insert((name.clone(), protocol));
        }
        self.records.insert(name);
    }

    /// Records the protocols that `(extend-type Type Proto methods...)` implements.
    fn add_extension(&mut self, items: &[SForm]) {
        let Some(target) = items.get(1).and_then(short_symbol) else {
            return;
        };
        for protocol in items.iter().skip(2).filter_map(short_symbol) {
            self.direct.insert((target.clone(), protocol));
        }
    }

    /// The replacement of `form` when it extends a protocol interface, or `None`.
    fn expand(&self, form: &SForm) -> Option<Vec<SForm>> {
        let items = headed(form, "extend-type")?;
        let target = items.get(1)?;
        let interface = short_symbol(target)?;
        if !self.protocols.contains(&interface) || self.records.contains(&interface) {
            return None;
        }
        let sections = protocol_sections(&items[2..]);
        let implementors = self.implementors.get(&interface).into_iter().flatten();
        let expanded = implementors.filter_map(|record| self.declaration(record, form, &sections));
        Some(expanded.collect())
    }

    /// `(extend-type record sections...)` for the interface extension `form`,
    /// without the sections of protocols `record` implements directly; `None`
    /// when no section remains.
    fn declaration(
        &self,
        record: &str,
        form: &SForm,
        sections: &[(String, Vec<SForm>)],
    ) -> Option<SForm> {
        let items = headed(form, "extend-type")?;
        let target = Spanned::new(Form::sym(record), items.get(1)?.span);
        let mut declaration = vec![items[0].clone(), target];
        for (protocol, section) in sections {
            if !self
                .direct
                .contains(&(record.to_string(), protocol.clone()))
            {
                declaration.extend(section.iter().cloned());
            }
        }
        (declaration.len() > 2).then(|| Spanned::new(Form::List(declaration), form.span))
    }
}

/// The items of list `form` when its head names the core form `head`.
fn headed<'f>(form: &'f SForm, head: &str) -> Option<&'f [SForm]> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    match items.first()?.node.strip_meta() {
        Form::Symbol(name) if names_form(name, head) => Some(items),
        _ => None,
    }
}

/// The last dotted segment of symbol `form`, ignoring its namespace qualifier.
fn short_symbol(form: &SForm) -> Option<String> {
    let Form::Symbol(name) = form.node.strip_meta() else {
        return None;
    };
    name.name.rsplit('.').next().map(str::to_string)
}

/// Splits the tail of an `extend-type` into `(protocol, [protocol method...])`
/// sections, each starting at a protocol symbol and holding the method lists that
/// follow it.
fn protocol_sections(tail: &[SForm]) -> Vec<(String, Vec<SForm>)> {
    let mut sections: Vec<(String, Vec<SForm>)> = Vec::new();
    for item in tail {
        match (short_symbol(item), sections.last_mut()) {
            (Some(protocol), _) => sections.push((protocol, vec![item.clone()])),
            (None, Some((_, section))) => section.push(item.clone()),
            (None, None) => sections.push((String::new(), vec![item.clone()])),
        }
    }
    sections
}

#[cfg(test)]
#[path = "../tests/unit/protocol_interfaces/mod.rs"]
mod tests;
