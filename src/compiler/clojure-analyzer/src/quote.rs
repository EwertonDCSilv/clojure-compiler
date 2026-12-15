//! Lowering of `quote` to constant-data construction (issue #214).
//!
//! `(quote form)` evaluates to `form` as data. [`quoted`] maps each literal to
//! the AST node that builds it: scalars and keywords as literals, symbols as
//! [`Ast::Symbol`], lists through the `list` primitive (an empty list is the
//! empty list), and vectors, maps and sets through their literal nodes. Nothing
//! inside is evaluated or macro-expanded. Only quoted vectors retain explicit metadata,
//! and regex literals are rejected until a native regex value exists.

use crate::ast::{Ast, Callee, Prim, QueryOp};
use crate::int_literal::int_literal;
use crate::primitives::unsupported;
use crate::top_level::keyword_text;
use clojure_diagnostics::Diagnostic;
use clojure_span::Span;
use clojure_syntax::{Form, SForm};

/// Builds the data denoted by the single operand of `(quote form)`.
///
/// # Errors
///
/// Returns E0105 at `span` unless exactly one operand is given, as the JVM
/// rejects other arities, and E0100 for a quoted regex literal.
pub(crate) fn quote_operands(args: &[SForm], span: Span) -> Result<Ast, Diagnostic> {
    match args {
        [form] => quoted(form),
        _ => Err(Diagnostic::error(
            "E0105",
            format!(
                "quote requer exatamente 1 argumento (recebeu {})",
                args.len()
            ),
        )
        .with_span(span)),
    }
}

/// `value`, the quoted vector or map of `form`, carrying the quoted metadata
/// of `form` when it has any (#857, #962).
///
/// # Errors
///
/// Returns E0100 for a regex literal inside the metadata.
fn with_quoted_meta(form: &SForm, value: Ast) -> Result<Ast, Diagnostic> {
    let Form::Meta { meta, .. } = &form.node else {
        return Ok(value);
    };
    Ok(Ast::Call {
        callee: Callee::Prim(Prim::Query(QueryOp::VecWithMeta)),
        args: vec![value, quoted(meta)?],
    })
}

/// Builds the data denoted by one quoted form, recursively.
///
/// # Errors
///
/// Returns E0100 for a regex literal anywhere inside `form`.
pub(crate) fn quoted(form: &SForm) -> Result<Ast, Diagnostic> {
    Ok(match form.node.strip_meta() {
        Form::Nil => Ast::Nil,
        Form::Bool(b) => Ast::Bool(*b),
        Form::Int(n) => int_literal(*n),
        Form::Float(x) => Ast::Float(*x),
        Form::Str(s) => Ast::Str(s.clone()),
        Form::Char(c) => Ast::Call {
            callee: Callee::Prim(Prim::CharOf),
            args: vec![Ast::Int(*c as u32 as i64)],
        },
        Form::Keyword(name) => Ast::Keyword(keyword_text(name)),
        Form::Symbol(name) => Ast::Symbol(keyword_text(name)),
        Form::List(items) => Ast::Call {
            callee: Callee::Prim(Prim::List),
            args: all_quoted(items)?,
        },
        Form::Vector(items) => with_quoted_meta(form, Ast::VecLit(all_quoted(items)?))?,
        Form::Set(items) => Ast::SetLit(all_quoted(items)?),
        Form::Map(pairs) => {
            let map = Ast::MapLit(
                pairs
                    .iter()
                    .map(|(key, value)| Ok((quoted(key)?, quoted(value)?)))
                    .collect::<Result<_, Diagnostic>>()?,
            );
            with_quoted_meta(form, map)?
        }
        Form::Regex(_) => {
            return Err(unsupported(
                "regex citado ainda não é compilável",
                form.span,
            ))
        }
        Form::Meta { .. } => unreachable!("INVARIANT: strip_meta removes every Meta wrapper"),
    })
}

/// Quotes each of `items` as data.
fn all_quoted(items: &[SForm]) -> Result<Vec<Ast>, Diagnostic> {
    items.iter().map(quoted).collect()
}

#[cfg(test)]
#[path = "../tests/unit/quote/mod.rs"]
mod tests;
