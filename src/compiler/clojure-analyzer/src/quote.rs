//! Lowering of `quote` to constant-data construction (issue #214).
//!
//! `(quote form)` evaluates to `form` as data. [`quoted`] maps each literal to
//! the AST node that builds it: scalars and keywords as literals, symbols as
//! [`Ast::Symbol`], lists through the `list` primitive (an empty list is the
//! empty list), and vectors, maps and sets through their literal nodes. Nothing
//! inside is evaluated or macro-expanded. Quoted vectors, maps and symbols
//! retain explicit metadata (#987), a regex literal builds its Pattern as an unquoted one does, and a
//! BigInt, ratio or BigDecimal literal form builds its number rather than a
//! list.

use crate::ast::{Ast, Callee, Prim, QueryOp};
use crate::int_literal::int_literal;
use crate::regex_dialect;
use crate::top_level::{keyword_text, mangle};
use clojure_diagnostics::Diagnostic;
use clojure_span::Span;
use clojure_syntax::{BigNumber, Form, SForm};

/// Builds the data denoted by the single operand of `(quote form)`.
///
/// # Errors
///
/// Returns E0105 at `span` unless exactly one operand is given, as the JVM
/// rejects other arities, and E0150/E0151 for a quoted regex literal outside
/// the supported dialect.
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

/// `value`, the quoted vector, map, symbol or list of `form`, carrying the
/// quoted metadata of `form` when it has any (#857, #962, #987, #978).
///
/// # Errors
///
/// Returns E0150/E0151 for an unsupported regex literal inside the metadata.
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
/// Returns E0150/E0151 for an unsupported regex literal anywhere inside `form`.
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
        Form::Symbol(name) => with_quoted_meta(form, Ast::Symbol(keyword_text(name)))?,
        Form::List(items) => match BigNumber::of(form.node.strip_meta()) {
            Some(number) => big_number(number),
            None => with_quoted_meta(
                form,
                Ast::Call {
                    callee: Callee::Prim(Prim::List),
                    args: all_quoted(items)?,
                },
            )?,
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
        Form::Regex(source) => quoted_regex(source, form.span)?,
        Form::Meta { .. } => unreachable!("INVARIANT: strip_meta removes every Meta wrapper"),
    })
}

/// The Pattern of the quoted regex literal `#"source"` at `span`: the same
/// site-cached `clojure.core/__cljn-regex-literal` call that an unquoted
/// literal lowers to, as the JVM reader already yields a Pattern (#404).
///
/// # Errors
///
/// E0150 or E0151 at `span` when the pattern is outside the dialect.
fn quoted_regex(source: &str, span: Span) -> Result<Ast, Diagnostic> {
    regex_dialect::check_literal(source, span)?;
    Ok(Ast::Call {
        callee: Callee::Fn(mangle("clojure.core", "__cljn-regex-literal")),
        args: vec![
            Ast::Str(regex_dialect::site_key(span, source)),
            Ast::Str(source.to_string()),
        ],
    })
}

/// The number of the arbitrary-precision literal `number` (#14, #15, #16): the
/// constructor call it encodes, as the JVM reader already yields the number.
fn big_number(number: BigNumber<'_>) -> Ast {
    Ast::Call {
        callee: Callee::Fn(mangle("clojure.core", number.kind.constructor())),
        args: number
            .texts()
            .map(|text| Ast::Str(text.to_string()))
            .collect(),
    }
}

/// Quotes each of `items` as data.
fn all_quoted(items: &[SForm]) -> Result<Vec<Ast>, Diagnostic> {
    items.iter().map(quoted).collect()
}

#[cfg(test)]
#[path = "../tests/unit/quote/mod.rs"]
mod tests;
