//! Top-level `ns-unmap` (#1077): tools.reader hides its record factories with
//! `(ns-unmap *ns* '->TaggedLiteral)`.
//!
//! Namespaces are fixed at build time, so [`apply`] runs before the reflection
//! tables are built (after [`crate::deftypes::lower`], which removes the factory
//! of a `deftype` itself). A top-level `(ns-unmap target 'sym)`, where `target`
//! is `*ns*` or the quoted name of the current namespace, becomes `nil`, the
//! value the JVM returns, and records `ns/sym` as unmapped. A later top-level
//! `def`/`defn` of `sym` in that namespace maps it again. The reflection tables
//! (`resolve`, `ns-resolve`, `ns-interns` and the other mapping forms) omit the
//! names that stay unmapped at the end of the program.
//!
//! Compiled code keeps calling the definition itself, as JVM code compiled
//! before the unmap keeps its Var. Two differences from the JVM remain: the
//! tables hold the final state, so a `resolve` before the unmap also returns
//! nil, and a later reference to the unmapped name still compiles. Any other
//! `ns-unmap` is rejected by the analyzer with E0100.

use crate::global_defs::match_def;
use crate::top_level::{form_ns, match_defn};
use clojure_span::Spanned;
use clojure_syntax::{Form, SForm};
use std::collections::BTreeSet;

/// The E0100 message of an `ns-unmap` that [`apply`] did not replace.
pub(crate) const UNSUPPORTED: &str =
    "ns-unmap só é suportado no nível de topo, com *ns* ou o namespace atual citado e um símbolo citado";

/// `forms` with every supported top-level `ns-unmap` replaced by `nil`, and the
/// `ns/sym` names that remain unmapped after the last form.
pub(crate) fn apply(forms: &[SForm]) -> (Vec<SForm>, BTreeSet<String>) {
    let mut ns = String::from("user");
    let mut unmapped = BTreeSet::new();
    let mut out = Vec::with_capacity(forms.len());
    for form in forms {
        if let Some(name) = form_ns(form) {
            ns = name;
        } else if let Some(sym) = unmapped_symbol(form, &ns) {
            unmapped.insert(format!("{ns}/{sym}"));
            out.push(Spanned::new(Form::Nil, form.span));
            continue;
        } else if let Some(name) = defined_name(form) {
            unmapped.remove(&format!("{ns}/{name}"));
        }
        out.push(form.clone());
    }
    (out, unmapped)
}

/// The name a top-level `def`, `defn` or `defn-` form defines, if any.
fn defined_name(form: &SForm) -> Option<String> {
    match_defn(form)
        .map(|(name, _)| name)
        .or_else(|| match_def(form).map(|decl| decl.name.to_string()))
}

/// The symbol of `(ns-unmap target 'sym)` when `target` names namespace `ns`:
/// `*ns*`, or `'ns` itself.
fn unmapped_symbol<'a>(form: &'a SForm, ns: &str) -> Option<&'a str> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    let [head, target, sym] = items.as_slice() else {
        return None;
    };
    let is_unmap = matches!(head.node.strip_meta(),
        Form::Symbol(n) if n.name == "ns-unmap"
            && n.ns.as_deref().is_none_or(|q| q == "clojure.core"));
    let current = match target.node.strip_meta() {
        Form::Symbol(n) => n.ns.is_none() && n.name == "*ns*",
        _ => quoted_name(target) == Some(ns),
    };
    if !(is_unmap && current) {
        return None;
    }
    quoted_name(sym)
}

/// The name of the unqualified symbol `s` in `(quote s)`, or `None`.
fn quoted_name(form: &SForm) -> Option<&str> {
    let Form::List(quote) = form.node.strip_meta() else {
        return None;
    };
    match quote.as_slice() {
        [q, sym] if matches!(&q.node, Form::Symbol(n) if n.ns.is_none() && n.name == "quote") => {
            match sym.node.strip_meta() {
                Form::Symbol(n) if n.ns.is_none() => Some(&n.name),
                _ => None,
            }
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "../tests/unit/ns_unmap/mod.rs"]
mod tests;
