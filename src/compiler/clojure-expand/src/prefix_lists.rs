//! Prefix lists in `ns` `:require` and `:use` clauses (#872).
//!
//! `clojure.core/require` accepts `[prefix lib [lib2 options...]]` and
//! `(prefix lib ...)`, which name `prefix.lib` and `prefix.lib2`. Every later
//! stage (dependency loading, the macro expander, the bootstrap interpreter and
//! the analyzer) reads an `ns` form's libspecs literally, through
//! [`crate::namespace_decl`], so [`flatten`] rewrites each prefix list of a
//! read file into its libspecs right after reading, in the CLI's build and in
//! the interpreter's `run` alike (#1193):
//! `[clojure [set :as s] walk]` becomes `[clojure.set :as s] clojure.walk`, with
//! the options kept and each libspec's span.
//!
//! A libspec vector whose second element is absent or a keyword is a libspec
//! itself, as on the JVM; any other vector or list is a prefix list. A bare lib
//! name inside one may not contain a period, as on the JVM; that name, a
//! qualified lib name, a prefix list without a prefix symbol and a nested prefix
//! list are E0137 at the offending form.

use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// `forms` with the prefix lists of every top-level `ns` form flattened.
///
/// # Errors
///
/// E0137 for a malformed prefix list, as the module documentation lists.
pub fn flatten(forms: Vec<SForm>) -> Result<Vec<SForm>, Diagnostic> {
    forms.into_iter().map(flatten_ns).collect()
}

/// `form` with its `:require`/`:use` prefix lists flattened when it is an `ns`
/// form, else `form` itself.
fn flatten_ns(form: SForm) -> Result<SForm, Diagnostic> {
    let Form::List(items) = &form.node else {
        return Ok(form);
    };
    if !is_ns_head(items.first()) || !items.iter().skip(2).any(has_prefix_list) {
        return Ok(form);
    }
    let mut flattened = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        flattened.push(match index {
            0 | 1 => item.clone(),
            _ => flatten_clause(item)?,
        });
    }
    Ok(Spanned::new(Form::List(flattened), form.span))
}

/// Whether `head` is the symbol `ns` or `clojure.core/ns`.
fn is_ns_head(head: Option<&SForm>) -> bool {
    matches!(head.map(|h| h.node.strip_meta()),
        Some(Form::Symbol(n)) if n.name == "ns" && n.ns.as_deref().is_none_or(|q| q == "clojure.core"))
}

/// The libspecs of `clause` when it is a `(:require ...)` or `(:use ...)` list.
fn loading_specs(clause: &SForm) -> Option<&[SForm]> {
    let Form::List(items) = clause.node.strip_meta() else {
        return None;
    };
    let (head, specs) = items.split_first()?;
    matches!(head.node.strip_meta(),
        Form::Keyword(k) if k.ns.is_none() && (k.name == "require" || k.name == "use"))
    .then_some(specs)
}

/// Whether `clause` loads libraries through at least one prefix list.
fn has_prefix_list(clause: &SForm) -> bool {
    loading_specs(clause).is_some_and(|specs| specs.iter().any(|s| prefix_parts(s).is_some()))
}

/// The items of `spec` when it is a prefix list: a list, or a vector whose
/// second element is present and not a keyword.
fn prefix_parts(spec: &SForm) -> Option<&[SForm]> {
    match spec.node.strip_meta() {
        Form::List(parts) => Some(parts),
        Form::Vector(parts)
            if parts
                .get(1)
                .is_some_and(|second| !matches!(second.node.strip_meta(), Form::Keyword(_))) =>
        {
            Some(parts)
        }
        _ => None,
    }
}

/// `clause` with each prefix list replaced by its libspecs, in order.
fn flatten_clause(clause: &SForm) -> Result<SForm, Diagnostic> {
    let Some(specs) = loading_specs(clause) else {
        return Ok(clause.clone());
    };
    let Form::List(items) = clause.node.strip_meta() else {
        return Ok(clause.clone());
    };
    let mut flattened = vec![items[0].clone()];
    for spec in specs {
        match prefix_parts(spec) {
            Some(parts) => flattened.extend(expand_prefix_list(parts, spec.span)?),
            None => flattened.push(spec.clone()),
        }
    }
    Ok(Spanned::new(Form::List(flattened), clause.span))
}

/// The libspecs of prefix list `parts`, spanning `span`, each named
/// `prefix.lib`.
fn expand_prefix_list(parts: &[SForm], span: Span) -> Result<Vec<SForm>, Diagnostic> {
    let prefix = match parts.first().map(|p| p.node.strip_meta()) {
        Some(Form::Symbol(prefix)) if prefix.ns.is_none() => prefix.name.as_str(),
        _ => return Err(malformed("lista de prefixo sem símbolo de prefixo", span)),
    };
    parts[1..]
        .iter()
        .map(|lib| prefixed_libspec(prefix, lib))
        .collect()
}

/// Libspec `lib` of a prefix list under `prefix`: a bare name without a
/// period, or a vector of a name and its options, whose name the JVM does not
/// check for periods.
fn prefixed_libspec(prefix: &str, lib: &SForm) -> Result<SForm, Diagnostic> {
    match lib.node.strip_meta() {
        Form::Symbol(name) if name.ns.is_none() && name.name.contains('.') => Err(malformed(
            format!(
                "nome de lib '{}' com ponto na lista de prefixo '{prefix}': nomes de lib dentro de listas de prefixo não podem conter pontos",
                name.name
            ),
            lib.span,
        )),
        Form::Symbol(name) if name.ns.is_none() => Ok(prefixed_name(prefix, name, lib.span)),
        Form::Vector(items) if prefix_parts(lib).is_none() => match items.split_first() {
            Some((head, options)) => match head.node.strip_meta() {
                Form::Symbol(name) if name.ns.is_none() => {
                    let head = prefixed_name(prefix, name, head.span);
                    let vector = std::iter::once(head).chain(options.iter().cloned());
                    Ok(Spanned::new(Form::Vector(vector.collect()), lib.span))
                }
                _ => Err(malformed(
                    format!("libspec inválido na lista de prefixo '{prefix}'"),
                    head.span,
                )),
            },
            None => Err(malformed("libspec vazio na lista de prefixo", lib.span)),
        },
        _ => Err(malformed(
            format!("libspec inválido na lista de prefixo '{prefix}'"),
            lib.span,
        )),
    }
}

/// The symbol `prefix.name`, with the span of `name`.
fn prefixed_name(prefix: &str, name: &Name, span: Span) -> SForm {
    Spanned::new(Form::sym(&format!("{prefix}.{}", name.name)), span)
}

/// The E0137 diagnostic `message` at `span`.
fn malformed(message: impl Into<String>, span: Span) -> Diagnostic {
    Diagnostic::error("E0137", message).with_span(span)
}

#[cfg(test)]
#[path = "../tests/unit/prefix_lists/mod.rs"]
mod tests;
