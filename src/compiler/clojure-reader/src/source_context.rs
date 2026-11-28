//! Derives immutable reader snapshots from static top-level namespace declarations.
//!
//! This is source-file reading policy, not namespace evaluation or module loading.
//! Only declared require aliases enter the snapshot; an existing namespace name
//! alone does not make it an alias for an auto-keyword.

use crate::Resolver;
use clojure_syntax::{Form, SForm};
use std::collections::BTreeMap;

/// Returns the snapshot declared by a top-level `ns`, without evaluating the form.
pub(super) fn after_form(
    form: &SForm,
    namespaces: &mut BTreeMap<String, Resolver>,
) -> Option<Resolver> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    if !matches!(items.first().map(|f| f.node.strip_meta()), Some(Form::Symbol(n)) if n.ns.is_none() && n.name == "ns")
    {
        return None;
    }
    let Form::Symbol(namespace) = items.get(1)?.node.strip_meta() else {
        return None;
    };
    let name = namespace.to_string();
    let mut resolver = namespaces
        .get(&name)
        .cloned()
        .unwrap_or_else(|| Resolver::new(&name));
    let mut aliases = Vec::new();
    for clause in items.iter().skip(2) {
        if let Form::List(parts) = clause.node.strip_meta() {
            if matches!(parts.first().map(|f| f.node.strip_meta()), Some(Form::Keyword(k)) if k.ns.is_none() && k.name == "require")
            {
                for spec in parts.iter().skip(1) {
                    collect_aliases(spec, "", &mut aliases);
                }
            }
        }
    }
    for (alias, target) in aliases {
        resolver = resolver.with_alias(alias, target);
    }
    namespaces.insert(name, resolver.clone());
    Some(resolver)
}

fn collect_aliases(form: &SForm, prefix: &str, aliases: &mut Vec<(String, String)>) {
    match form.node.strip_meta() {
        Form::Vector(parts) => {
            let Some(Form::Symbol(target)) = parts.first().map(|f| f.node.strip_meta()) else {
                return;
            };
            for pair in parts[1..].windows(2) {
                if matches!(pair[0].node.strip_meta(), Form::Keyword(k) if k.ns.is_none() && matches!(k.name.as_str(), "as" | "as-alias"))
                {
                    if let Form::Symbol(alias) = pair[1].node.strip_meta() {
                        if alias.ns.is_none() {
                            aliases.push((alias.name.clone(), format!("{prefix}{target}")));
                        }
                    }
                }
            }
        }
        Form::List(parts) => {
            if let Some(Form::Symbol(namespace)) = parts.first().map(|f| f.node.strip_meta()) {
                let prefix = format!("{prefix}{namespace}.");
                for spec in parts.iter().skip(1) {
                    collect_aliases(spec, &prefix, aliases);
                }
            }
        }
        _ => {}
    }
}
