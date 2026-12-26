//! Protocol interfaces in `instance?` and protocol `:impls` maps (#905).
//!
//! On the JVM, `defprotocol P` in namespace `a.b-c` also defines the interface
//! `a.b_c.P`, which records and deftypes that implement `P` inline implement,
//! and the protocol value is a map whose `:impls` holds every external
//! extension (`extend`, `extend-type`, `extend-protocol`) by class. Native
//! protocols have neither, so before `deftype` lowering erases the difference
//! between inline and external implementations this pass rewrites:
//!
//! - `(instance? a.b_c.P x)` into a test of `(type x)` against the class values
//!   of the inline implementors: record name keywords and deftype class symbols;
//! - `(:impls P)` into a literal map from each extended class value to a map of
//!   its method keywords to functions that call the protocol method.
//!
//! An `:impls` function calls the protocol method itself, which dispatches on
//! its first argument; called with an instance of its class it behaves as the
//! extension's function. Class names resolve as the analyzer does for
//! `extend-type`: records, deftypes, `nil`, registered classes by short name and
//! other names as written. Quoted forms are not rewritten.

use crate::host_classes::find_class;
use crate::top_level::form_ns;
use crate::JdkEmulation;
use clojure_expand::names_form;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, SForm};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The program facts the rewrite needs.
#[derive(Default)]
struct Protocols {
    /// Interface class name (`a.b_c.P`) to the protocol short name.
    interfaces: HashMap<String, String>,
    /// Protocol short name to its namespace.
    namespaces: HashMap<String, String>,
    /// Protocol short name to the class values implementing it inline.
    implementors: HashMap<String, BTreeSet<String>>,
    /// Record short names.
    records: BTreeSet<String>,
    /// Deftype short name to its class name.
    deftypes: HashMap<String, String>,
    /// Protocol short name to each extended class value's method names.
    extensions: HashMap<String, BTreeMap<String, BTreeSet<String>>>,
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

/// The text of symbol `form` without its namespace, and its last dotted segment.
fn symbol_names(form: &SForm) -> Option<(String, String)> {
    let Form::Symbol(name) = form.node.strip_meta() else {
        return None;
    };
    let short = name
        .name
        .rsplit('.')
        .next()
        .unwrap_or(&name.name)
        .to_string();
    Some((name.name.clone(), short))
}

/// The namespace `ns` as a JVM package name.
fn package(ns: &str) -> String {
    ns.replace('-', "_")
}

impl Protocols {
    /// Collects protocols, inline implementors and extensions from `forms`.
    fn collect(forms: &[SForm]) -> Self {
        let mut facts = Self::default();
        let mut ns = String::from("user");
        for form in forms {
            if let Some(name) = form_ns(form) {
                ns = name;
            } else if let Some(items) = headed(form, "defprotocol") {
                facts.add_protocol(&ns, items);
            } else if let Some(items) = headed(form, "defrecord") {
                facts.add_implementor(items, |name| format!(":{name}"));
                facts
                    .records
                    .extend(items.get(1).and_then(symbol_names).map(|n| n.1));
            } else if let Some(items) = headed(form, "deftype*") {
                facts.add_inline_type(items);
            } else if let Some(items) = headed(form, "deftype") {
                let class = |name: &str| format!("{}.{name}", package(&ns));
                facts.add_implementor(items, class);
                if let Some((_, short)) = items.get(1).and_then(symbol_names) {
                    facts.deftypes.insert(short.clone(), class(&short));
                }
            }
        }
        // Extensions need every record and deftype, wherever it is defined.
        forms
            .iter()
            .filter_map(|form| headed(form, "extend-type"))
            .for_each(|items| facts.add_extension(items));
        facts
    }

    /// Records `(defprotocol P ...)` of namespace `ns`.
    fn add_protocol(&mut self, ns: &str, items: &[SForm]) {
        if let Some((_, short)) = items.get(1).and_then(symbol_names) {
            self.interfaces
                .insert(format!("{}.{short}", package(ns)), short.clone());
            self.namespaces.insert(short, ns.to_string());
        }
    }

    /// Records the inline protocols of `(defrecord|deftype Name [fields] P ...)`,
    /// whose class value `class` gives from its short name.
    fn add_implementor(&mut self, items: &[SForm], class: impl Fn(&str) -> String) {
        let Some((_, name)) = items.get(1).and_then(symbol_names) else {
            return;
        };
        for (_, protocol) in items.iter().skip(3).filter_map(symbol_names) {
            self.implementors
                .entry(protocol)
                .or_default()
                .insert(class(&name));
        }
    }

    /// Records the declared interfaces of an internal type, including reify.
    fn add_inline_type(&mut self, items: &[SForm]) {
        let [_, _, class, _, option, interfaces, ..] = items else {
            return;
        };
        if !matches!(option.node.strip_meta(), Form::Keyword(key) if key.name == "implements") {
            return;
        }
        let (Some((class, _)), Form::Vector(interfaces)) =
            (symbol_names(class), interfaces.node.strip_meta())
        else {
            return;
        };
        for (_, protocol) in interfaces.iter().filter_map(symbol_names) {
            self.implementors
                .entry(protocol)
                .or_default()
                .insert(class.clone());
        }
    }

    /// The class value source of `extend-type` target `target`.
    fn class_value(&self, target: &SForm) -> Option<String> {
        if matches!(target.node.strip_meta(), Form::Nil) {
            return Some("nil".to_string());
        }
        let (full, short) = symbol_names(target)?;
        if self.records.contains(&short) {
            return Some(format!(":{short}"));
        }
        if let Some(class) = self.deftypes.get(&short) {
            return Some(format!("(quote {class})"));
        }
        let class = find_class(&full, JdkEmulation::Enabled).map_or(full.as_str(), |c| c.name);
        Some(format!("(quote {class})"))
    }

    /// Records the protocol sections of `(extend-type Type P (m ...) ...)`.
    fn add_extension(&mut self, items: &[SForm]) {
        let Some(class) = items.get(1).and_then(|t| self.class_value(t)) else {
            return;
        };
        let mut protocol: Option<String> = None;
        for item in &items[2..] {
            match item.node.strip_meta() {
                Form::Symbol(_) => protocol = symbol_names(item).map(|n| n.1),
                Form::List(method) => {
                    let (Some(p), Some((name, _))) =
                        (&protocol, method.first().and_then(symbol_names))
                    else {
                        continue;
                    };
                    let classes = self.extensions.entry(p.clone()).or_default();
                    classes.entry(class.clone()).or_default().insert(name);
                }
                _ => {}
            }
        }
    }
}

/// Builds replacement forms at one span.
struct Builder {
    /// The span of the replaced form.
    span: Span,
}

impl Builder {
    /// Reads the fixed-shape `source` at the builder's span.
    fn read(&self, source: &str) -> SForm {
        // INVARIANT: callers build `source` from reader symbols and keywords.
        let mut forms = clojure_reader::read_all(self.span.source, source)
            .expect("synthesized protocol form reads");
        forms.remove(0)
    }

    /// `(contains? #{classes} (type x))` for `(instance? Interface x)`.
    fn instance_test(&self, classes: Option<&BTreeSet<String>>, x: &SForm) -> SForm {
        let classes: Vec<&str> = classes.into_iter().flatten().map(String::as_str).collect();
        let template = format!(
            "(clojure.core/contains? (quote #{{{}}}) (clojure.core/type __cljn_x))",
            classes.join(" ")
        );
        substitute(self.read(&template), x)
    }
}

/// Replaces the placeholder `__cljn_x` in `template` by `x`.
fn substitute(template: SForm, x: &SForm) -> SForm {
    let span = template.span;
    let node = match template.node {
        Form::Symbol(n) if n.ns.is_none() && n.name == "__cljn_x" => return x.clone(),
        Form::List(items) => Form::List(items.into_iter().map(|f| substitute(f, x)).collect()),
        other => other,
    };
    Spanned::new(node, span)
}

/// The `{class {:m (fn [& args] (apply ns/m args))}}` source of the `:impls` of
/// protocol `protocol`.
fn impls_source(facts: &Protocols, protocol: &str) -> String {
    let ns = facts
        .namespaces
        .get(protocol)
        .map_or("user", String::as_str);
    let classes = facts.extensions.get(protocol).into_iter().flatten();
    let entries: Vec<String> = classes
        .map(|(class, methods)| {
            let fns: Vec<String> = methods
                .iter()
                .map(|m| format!(":{m} (fn [& args] (clojure.core/apply {ns}/{m} args))"))
                .collect();
            format!("{class} {{{}}}", fns.join(" "))
        })
        .collect();
    format!("{{{}}}", entries.join(" "))
}

impl Protocols {
    /// `form` with its protocol interface tests and `:impls` reads rewritten.
    fn rewrite(&self, form: &SForm) -> SForm {
        let span = form.span;
        let node = match &form.node {
            Form::Meta { meta, form: inner } => Form::Meta {
                meta: meta.clone(),
                form: Box::new(self.rewrite(inner)),
            },
            Form::List(items) => {
                if let Some(replacement) = self.replacement(items, span) {
                    return replacement;
                }
                if headed(form, "quote").is_some() {
                    return form.clone();
                }
                Form::List(items.iter().map(|f| self.rewrite(f)).collect())
            }
            Form::Vector(items) => Form::Vector(items.iter().map(|f| self.rewrite(f)).collect()),
            Form::Set(items) => Form::Set(items.iter().map(|f| self.rewrite(f)).collect()),
            Form::Map(pairs) => Form::Map(
                pairs
                    .iter()
                    .map(|(k, v)| (self.rewrite(k), self.rewrite(v)))
                    .collect(),
            ),
            _ => return form.clone(),
        };
        Spanned::new(node, span)
    }

    /// The replacement of call `items` when it is `(instance? Interface x)` or
    /// `(:impls P)` for a program protocol.
    fn replacement(&self, items: &[SForm], span: Span) -> Option<SForm> {
        let builder = Builder { span };
        match items {
            [head, interface, x] if matches!(head.node.strip_meta(), Form::Symbol(n) if names_form(n, "instance?")) =>
            {
                let (full, _) = symbol_names(interface)?;
                let protocol = self.interfaces.get(&full)?;
                Some(builder.instance_test(self.implementors.get(protocol), &self.rewrite(x)))
            }
            [head, protocol] if matches!(head.node.strip_meta(), Form::Keyword(k) if k.ns.is_none() && k.name == "impls") =>
            {
                let (_, short) = symbol_names(protocol)?;
                self.namespaces
                    .contains_key(&short)
                    .then(|| builder.read(&impls_source(self, &short)))
            }
            _ => None,
        }
    }
}

/// `forms` with every protocol interface `instance?` test and protocol
/// `:impls` read of the program rewritten; see the module documentation.
pub(crate) fn rewrite(forms: &[SForm]) -> Vec<SForm> {
    let facts = Protocols::collect(forms);
    if facts.interfaces.is_empty() {
        return forms.to_vec();
    }
    forms.iter().map(|form| facts.rewrite(form)).collect()
}

#[cfg(test)]
#[path = "../tests/unit/protocol_values/mod.rs"]
mod tests;
