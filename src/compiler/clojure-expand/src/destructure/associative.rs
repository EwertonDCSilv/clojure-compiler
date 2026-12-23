//! Associative (map) binding-pattern grammar.
//!
//! [`parse`] turns one map pattern into a [`MapPlan`]: the optional `:as` name
//! and, in source order, every binding target with the key form it reads and
//! its `:or` default. It follows the Clojure 1.12.5 `destructure` grammar:
//!
//! - `:keys`, `:strs`, `:syms` and their namespaced forms (`:x/keys`) take a
//!   vector of symbols (`:keys` also accepts keywords); each becomes a simple
//!   local read with a keyword, string or quoted-symbol key;
//! - `:as` takes a simple symbol and `:or` a map from simple symbols to default
//!   forms; each may appear once;
//! - any other entry is `binding-form key-form`, recursing through the caller.
//!
//! Other keywords on the left side are rejected with E0110, as the JVM spec
//! rejects them. Defaults are plain forms: the emitter passes them as the
//! third argument of `get`, so they are evaluated even when the key is present,
//! exactly as on the JVM.

use super::pattern::{is_keyword, is_local_name, malformed};
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// The resolved reads of one map pattern.
pub(super) struct MapPlan<'f> {
    /// The simple symbol bound to the whole value, from `:as`.
    pub(super) whole: Option<&'f SForm>,
    /// Binding targets in source order.
    pub(super) entries: Vec<MapEntry>,
}

/// One binding target of a map pattern and the lookup that feeds it.
pub(super) struct MapEntry {
    /// A simple symbol, or a nested vector/map pattern for explicit entries.
    pub(super) target: SForm,
    /// The key form passed to `get`; keywords and strings for `:keys`/`:strs`.
    pub(super) key: SForm,
    /// The `:or` default form for a simple-symbol target, if any.
    pub(super) default: Option<SForm>,
}

/// Which key family a `:keys`-like entry produces.
#[derive(Clone, Copy)]
enum Family {
    Keys,
    Strs,
    Syms,
}

/// Parses `entries` of a map pattern into a [`MapPlan`].
///
/// # Errors
///
/// Returns E0110 at the offending entry for a malformed pattern.
pub(super) fn parse(entries: &[(SForm, SForm)]) -> Result<MapPlan<'_>, Diagnostic> {
    let mut whole = None;
    let mut defaults: Option<&[(SForm, SForm)]> = None;
    let mut planned = Vec::new();
    for (left, right) in entries {
        if is_keyword(left, "as") {
            whole = Some(once(left, whole, as_name(right)?)?);
        } else if is_keyword(left, "or") {
            defaults = Some(once(left, defaults, or_map(right)?)?);
        } else if let Some(family) = family(left) {
            planned.extend(named_entries(left, family, right)?);
        } else if let Form::Keyword(name) = left.node.strip_meta() {
            return Err(malformed(
                left,
                format!("chave de padrão associativo inválida: :{name}"),
            ));
        } else {
            planned.push(explicit(left, right));
        }
    }
    let entries = planned
        .into_iter()
        .map(|entry| entry.with_default(defaults.unwrap_or_default()))
        .collect();
    Ok(MapPlan { whole, entries })
}

impl MapEntry {
    /// Attaches the `:or` default named by a simple-symbol target.
    fn with_default(mut self, defaults: &[(SForm, SForm)]) -> Self {
        let local = local_name(&self.target);
        self.default = defaults
            .iter()
            .find(|(name, _)| local.is_some() && local_name(name) == local)
            .map(|(_, default)| default.clone());
        self
    }
}

/// Rejects a second `:as` or `:or` entry at its key.
fn once<T>(key: &SForm, previous: Option<T>, value: T) -> Result<T, Diagnostic> {
    match previous {
        Some(_) => Err(malformed(
            key,
            format!("{} duplicado no padrão associativo", key.node),
        )),
        None => Ok(value),
    }
}

/// Validates the `:as` operand.
fn as_name(operand: &SForm) -> Result<&SForm, Diagnostic> {
    if is_local_name(operand) {
        return Ok(operand);
    }
    Err(malformed(
        operand,
        "`:as` deve ser seguido de um símbolo simples",
    ))
}

/// Validates the `:or` operand, a map from simple symbols to default forms.
fn or_map(operand: &SForm) -> Result<&[(SForm, SForm)], Diagnostic> {
    let Form::Map(pairs) = operand.node.strip_meta() else {
        return Err(malformed(
            operand,
            "`:or` deve ser um mapa de símbolos simples para valores padrão",
        ));
    };
    match pairs.iter().find(|(name, _)| !is_local_name(name)) {
        Some((name, _)) => Err(malformed(
            name,
            "`:or` aceita apenas símbolos simples como chaves",
        )),
        None => Ok(pairs),
    }
}

/// Classifies `:keys`/`:strs`/`:syms`, optionally namespaced.
fn family(left: &SForm) -> Option<Family> {
    let Form::Keyword(name) = left.node.strip_meta() else {
        return None;
    };
    match name.name.as_str() {
        "keys" => Some(Family::Keys),
        "strs" => Some(Family::Strs),
        "syms" => Some(Family::Syms),
        _ => None,
    }
}

/// Expands one `:keys`/`:strs`/`:syms` vector into simple-local entries.
fn named_entries(left: &SForm, family: Family, right: &SForm) -> Result<Vec<MapEntry>, Diagnostic> {
    let Form::Vector(items) = right.node.strip_meta() else {
        return Err(malformed(
            right,
            format!("{} deve ser seguido de um vetor", left.node),
        ));
    };
    let group = match left.node.strip_meta() {
        Form::Keyword(name) => name.ns.clone(),
        _ => None,
    };
    items
        .iter()
        .map(|item| named_entry(item, family, group.as_deref()))
        .collect()
}

/// Builds the local and key for one `:keys`/`:strs`/`:syms` element.
///
/// A qualified element keeps its own namespace; otherwise a namespaced family
/// (`:x/keys`) supplies the key namespace. The local is always the simple name.
fn named_entry(item: &SForm, family: Family, group: Option<&str>) -> Result<MapEntry, Diagnostic> {
    let name = match (family, item.node.strip_meta()) {
        (Family::Keys, Form::Symbol(name) | Form::Keyword(name)) => name,
        (Family::Strs, Form::Symbol(name)) if name.ns.is_none() => name,
        (Family::Syms, Form::Symbol(name)) => name,
        (Family::Keys, _) => {
            return Err(malformed(
                item,
                format!("`:keys` aceita apenas símbolos ou keywords: {}", item.node),
            ))
        }
        (Family::Strs, _) => {
            return Err(malformed(
                item,
                format!("`:strs` aceita apenas símbolos simples: {}", item.node),
            ))
        }
        (Family::Syms, _) => {
            return Err(malformed(
                item,
                format!("`:syms` aceita apenas símbolos: {}", item.node),
            ))
        }
    };
    if name.name == "&" || name.name.is_empty() {
        return Err(malformed(
            item,
            format!("binding local inválido: {}", item.node),
        ));
    }
    let key = match family {
        Family::Keys => Form::Keyword(Name {
            ns: name.ns.clone().or_else(|| group.map(str::to_owned)),
            name: name.name.clone(),
        }),
        Family::Strs => Form::Str(name.name.clone()),
        Family::Syms => quoted_symbol(
            Name {
                ns: name.ns.clone().or_else(|| group.map(str::to_owned)),
                name: name.name.clone(),
            },
            item.span,
        ),
    };
    Ok(MapEntry {
        target: Spanned::new(Form::Symbol(Name::simple(&name.name)), item.span),
        key: Spanned::new(key, item.span),
        default: None,
    })
}

/// The form `(quote name)`, the key a `:syms` element at `span` reads.
fn quoted_symbol(name: Name, span: Span) -> Form {
    Form::List(vec![
        Spanned::new(Form::sym("quote"), span),
        Spanned::new(Form::Symbol(name), span),
    ])
}

/// An explicit `binding-form key-form` entry; the caller validates the target.
fn explicit(target: &SForm, key: &SForm) -> MapEntry {
    MapEntry {
        target: target.clone(),
        key: key.clone(),
        default: None,
    }
}

/// The simple name of a symbol target, used to match `:or` entries.
fn local_name(form: &SForm) -> Option<&str> {
    match form.node.strip_meta() {
        Form::Symbol(name) if name.ns.is_none() => Some(&name.name),
        _ => None,
    }
}
