//! Expands syntax-quote templates into spanned Clojure constructor forms.
//!
//! Resolution uses the reader's explicit snapshot. Gensym environments nest per
//! template, while identifiers use source ID and read-local ordinal. Constructor
//! nodes keep source ranges; generated operators use points in the same buffer.
//! Map/set traversal follows the native form's source order. A BigInt, ratio
//! or BigDecimal literal form is quoted whole, so it stays a number rather
//! than becoming a list constructor (#14, #15, #16).

use crate::anon_fn_args::{placeholder, Placeholder};
use crate::metadata::{accepts_metadata, merge_metadata, metadata_entries, MetadataPairs};
use crate::Reader;
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{BigNumber, Form, Name, SForm};
use std::collections::BTreeMap;

impl Reader<'_> {
    /// Expands one template and restores the enclosing gensym scope on errors.
    pub(super) fn read_syntax_quote(&mut self, start: u32) -> Result<SForm, Diagnostic> {
        self.bump();
        let outer = self.gensyms.replace(BTreeMap::new());
        let result = (|| {
            let input = self.read_required_form("`", start)?;
            let expanded = self.syntax_quote(&input)?;
            Ok(anchored(expanded, self.span_from(start)))
        })();
        // INVARIANT: restore the outer scope on both parse and expansion errors.
        self.gensyms = outer;
        result
    }

    /// Reads an unquote marker structurally; template expansion validates splicing.
    pub(super) fn read_unquote(&mut self, start: u32) -> Result<SForm, Diagnostic> {
        self.bump();
        let splicing = self.peek() == Some('@');
        if splicing {
            self.bump();
        }
        let syntax = if splicing { "~@" } else { "~" };
        let operand = self.read_required_form(syntax, start)?;
        Ok(call(
            self.span_from(start),
            if splicing {
                "unquote-splicing"
            } else {
                "unquote"
            },
            vec![operand],
        ))
    }

    /// Expands one syntax-quoted form. Symbols are resolved and quoted; collections
    /// become `seq`/`concat` calls (through `apply vector`, `hash-set` or `hash-map`);
    /// meaningful metadata becomes `with-meta`; `~x` yields `x`. A splice outside a
    /// collection is E0026.
    fn syntax_quote(&mut self, form: &SForm) -> Result<SForm, Diagnostic> {
        if let Some((splicing, operand)) = unquote(form) {
            return if splicing {
                Err(self.err("E0026", "unquote-splicing fora de uma coleção", form.span))
            } else {
                Ok(operand)
            };
        }
        let span = form.span;
        match &form.node {
            Form::Symbol(symbol) => {
                let resolved = self.quoted_symbol(symbol);
                Ok(quoted(Spanned::new(Form::Symbol(resolved), span)))
            }
            Form::List(items) if items.is_empty() => Ok(call(span, "list", vec![])),
            Form::List(_) if BigNumber::of(&form.node).is_some() => Ok(quoted(form.clone())),
            Form::List(items) => self.quoted_sequence(items, span),
            Form::Vector(items) | Form::Set(items) => {
                let constructor = if matches!(form.node, Form::Vector(_)) {
                    "vector"
                } else {
                    "hash-set"
                };
                let sequence = self.quoted_sequence(items, span)?;
                Ok(call(
                    span,
                    "apply",
                    vec![core_symbol(constructor, span), sequence],
                ))
            }
            Form::Map(pairs) => {
                let items = pairs
                    .iter()
                    .flat_map(|(key, value)| [key.clone(), value.clone()])
                    .collect::<Vec<_>>();
                let sequence = self.quoted_sequence(&items, span)?;
                Ok(call(
                    span,
                    "apply",
                    vec![core_symbol("hash-map", span), sequence],
                ))
            }
            Form::Meta {
                meta: descriptor, ..
            } => {
                let meta_span = descriptor.span;
                let (base, metadata) = explicit_metadata(form)?;
                let expanded = self.syntax_quote(base)?;
                let meaningful = metadata.iter().any(|(key,_)| !matches!(&key.node, Form::Keyword(k) if k.ns.is_none() && matches!(k.name.as_str(), "line"|"column")));
                if !meaningful {
                    return Ok(expanded);
                }
                let meta = Spanned::new(Form::Map(metadata), meta_span);
                let metadata = self.syntax_quote(&meta)?;
                Ok(call(span, "with-meta", vec![expanded, metadata]))
            }
            Form::Nil | Form::Bool(_) | Form::Regex(_) => Ok(quoted(form.clone())),
            _ => Ok(form.clone()),
        }
    }

    /// `(seq (concat ...))` of the items: `~x` becomes `(list x)`, `~@x` is inserted
    /// as is, and any other item is syntax-quoted inside `(list ...)`.
    fn quoted_sequence(&mut self, items: &[SForm], span: Span) -> Result<SForm, Diagnostic> {
        let mut parts = Vec::with_capacity(items.len());
        for item in items {
            let part = if let Some((splicing, operand)) = unquote(item) {
                if splicing {
                    operand
                } else {
                    call(item.span, "list", vec![operand])
                }
            } else {
                let expanded = self.syntax_quote(item)?;
                call(item.span, "list", vec![expanded])
            };
            parts.push(part);
        }
        Ok(call(span, "seq", vec![call(span, "concat", parts)]))
    }

    /// Counts `symbol` as an argument of the anonymous function being read
    /// when it is a placeholder, and returns that placeholder.
    fn syntax_quoted_placeholder(&mut self, symbol: &Name) -> Option<Placeholder> {
        let args = self.discarded_args.as_mut()?;
        let placeholder = symbol
            .ns
            .is_none()
            .then(|| placeholder(&symbol.name))
            .flatten()?;
        args.record(placeholder);
        Some(placeholder)
    }

    /// Resolves a symbol for syntax quote. Special forms stay; `x#` becomes the
    /// scope's auto-gensym; classes, aliases and referred vars resolve through the
    /// context; other unqualified symbols take the current namespace.
    fn quoted_symbol(&mut self, symbol: &Name) -> Name {
        if is_special(symbol) {
            return symbol.clone();
        }
        if let Some(placeholder) = self.syntax_quoted_placeholder(symbol) {
            // A placeholder becomes the auto-gensym of its parameter name.
            return self.quoted_symbol(&Name::simple(format!("{}#", placeholder.canonical_name())));
        }
        if symbol.ns.is_none() && symbol.name.ends_with('#') {
            if let Some(existing) = self
                .gensyms
                .as_ref()
                .and_then(|scope| scope.get(&symbol.name))
            {
                return existing.clone();
            }
            let stem = &symbol.name[..symbol.name.len() - 1];
            let generated =
                Name::simple(format!("{stem}__{}_{}__auto__", self.src, self.next_gensym));
            self.next_gensym += 1;
            // INVARIANT: only active syntax-quote expansion requests gensyms.
            self.gensyms
                .as_mut()
                .expect("active syntax-quote scope")
                .insert(symbol.name.clone(), generated.clone());
            return generated;
        }
        if symbol.ns.is_none() && symbol.name.ends_with('.') {
            let class = Name::simple(&symbol.name[..symbol.name.len() - 1]);
            let class = self
                .resolver
                .as_ref()
                .and_then(|r| r.resolve_class(&class))
                .unwrap_or(&class);
            return Name::simple(format!("{}.", class.name));
        }
        if symbol.ns.is_none() && symbol.name.starts_with('.') {
            return symbol.clone();
        }
        let Some(resolver) = &self.resolver else {
            return symbol.clone();
        };
        if let Some(namespace) = &symbol.ns {
            let class = resolver.resolve_class(&Name::simple(namespace));
            let target = class
                .map(|c| c.name.as_str())
                .or_else(|| resolver.resolve_alias(namespace));
            return target.map_or_else(
                || symbol.clone(),
                |target| Name::qualified(target, &symbol.name),
            );
        }
        resolver
            .resolve_class(symbol)
            .or_else(|| resolver.resolve_var(symbol))
            .cloned()
            .unwrap_or_else(|| Name::qualified(resolver.current_namespace(), &symbol.name))
    }
}

/// Gives the expansion of a whole template the span `span` of `` `form ``.
///
/// INVARIANT: a synthetic operator heading the expansion, such as `seq`,
/// `quote`, `apply` or `with-meta`, has an empty span at the start of its list;
/// it moves with the list to the backtick. Literal results keep no operator.
fn anchored(mut expanded: SForm, span: Span) -> SForm {
    if let Form::List(items) = &mut expanded.node {
        if let Some(head) = items
            .first_mut()
            .filter(|head| head.span.start == head.span.end)
        {
            head.span = Span::point(span.source, span.start);
        }
    }
    expanded.span = span;
    expanded
}

/// `clojure.core`-qualified symbol at the start of `span`.
fn core_symbol(name: &str, span: Span) -> SForm {
    Spanned::new(
        Form::Symbol(Name::qualified("clojure.core", name)),
        Span::point(span.source, span.start),
    )
}

/// `(clojure.core/name args...)`.
fn call(span: Span, name: &str, args: Vec<SForm>) -> SForm {
    let mut items = vec![core_symbol(name, span)];
    items.extend(args);
    Spanned::new(Form::List(items), span)
}

/// `(quote form)`.
fn quoted(form: SForm) -> SForm {
    let span = form.span;
    Spanned::new(
        Form::List(vec![
            Spanned::new(Form::sym("quote"), Span::point(span.source, span.start)),
            form,
        ]),
        span,
    )
}

/// Whether `form` is `~x` (false) or `~@x` (true), with its operand; a missing
/// operand is nil.
fn unquote(form: &SForm) -> Option<(bool, SForm)> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    let Some(Form::Symbol(op)) = items.first().map(|f| f.node.strip_meta()) else {
        return None;
    };
    if op.ns.as_deref() != Some("clojure.core") {
        return None;
    }
    let splicing = match op.name.as_str() {
        "unquote" => false,
        "unquote-splicing" => true,
        _ => return None,
    };
    Some((
        splicing,
        items.get(1).cloned().unwrap_or_else(|| {
            Spanned::new(Form::Nil, Span::point(form.span.source, form.span.start))
        }),
    ))
}

/// Whether `symbol` names a special form, which syntax quote leaves unqualified.
fn is_special(symbol: &Name) -> bool {
    (symbol.ns.is_none()
        && matches!(
            symbol.name.as_str(),
            "&" | "."
                | "case*"
                | "catch"
                | "def"
                | "deftype*"
                | "do"
                | "finally"
                | "fn*"
                | "if"
                | "let*"
                | "letfn*"
                | "loop*"
                | "monitor-enter"
                | "monitor-exit"
                | "new"
                | "quote"
                | "recur"
                | "reify*"
                | "set!"
                | "throw"
                | "try"
                | "var"
        ))
        || (symbol.ns.as_deref() == Some("clojure.core") && symbol.name == "import*")
}

/// Splits `form` into its unannotated base and the merged entries of every
/// metadata wrapper around it, outer entries winning.
///
/// The reader already merges chained metadata into one wrapper; this also
/// accepts nested wrappers built by later stages.
///
/// # Errors
///
/// E0027 when a base cannot carry metadata or a descriptor is invalid.
fn explicit_metadata(form: &SForm) -> Result<(&SForm, MetadataPairs), Diagnostic> {
    let Form::Meta { meta, form: inner } = &form.node else {
        return Ok((form, vec![]));
    };
    let (base, pairs) = explicit_metadata(inner)?;
    if !accepts_metadata(&base.node) {
        return Err(Diagnostic::error(
            "E0027",
            "metadata só pode ser aplicada a símbolos e coleções",
        )
        .with_span(form.span));
    }
    let entries = metadata_entries(meta).ok_or_else(|| {
        Diagnostic::error(
            "E0027",
            "metadata deve ser símbolo, keyword, string, map ou vetor",
        )
        .with_span(meta.span)
    })?;
    Ok((base, merge_metadata(pairs, entries)))
}

#[cfg(test)]
#[path = "../tests/unit/syntax_quote/mod.rs"]
mod tests;
