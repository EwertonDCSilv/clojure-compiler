//! The `case*` special form (issue #729).
//!
//! The JVM `case` macro emits
//! `(case* local shift mask default imap switch-type test-type skip-check?)`.
//! `imap` maps an integer key, derived from the hash of each test constant, to
//! `[test result]`. A key listed in `skip-check` marks a hash collision: its
//! result is `(condp = local 'test result ... default)` over the colliding
//! constants. The native runtime has no JVM hash, so [`expand`] ignores `shift`,
//! `mask` and the switch and test types, and rewrites the form as an equality
//! chain over the local, ending in `default`:
//!
//! ```text
//! (if (clojure.core/= local 'test1) result1
//!   (if (clojure.core/= local 'test2) result2 default))
//! ```
//!
//! A collision bucket contributes one link per `condp` pair. The constants of
//! different keys are disjoint, so the chain order does not change the result.
//! A value that matches no constant yields `default`; the `condp` fallback of a
//! bucket is not used, because the macro always emits the same `default` there.
//!
//! The first operand must be a symbol. The JVM also requires it to name a local;
//! the expander cannot see bindings, so a global symbol is accepted natively.
//! A malformed `case*` stays unexpanded and [`error`] reports it as E0116.

use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// One link of the chain: the constant expression compared with the local and
/// the result when it matches.
struct Clause<'a> {
    /// An expression that evaluates to the test constant.
    test: SForm,
    /// The result form.
    result: &'a SForm,
}

/// A well-formed `case*`: its local, default and clauses in source order.
struct CaseStar<'a> {
    local: &'a SForm,
    default: &'a SForm,
    clauses: Vec<Clause<'a>>,
}

/// Rewrites `(case* ...)` as an equality chain, or returns `None` for another
/// head or a malformed call.
pub(crate) fn expand(head: &str, args: &[SForm], span: Span) -> Option<SForm> {
    if head != "case*" {
        return None;
    }
    let parsed = parse(args, span).ok()?;
    Some(lower(&parsed, span))
}

/// E0116 for a `case*` call that [`expand`] left unexpanded, at the first
/// offending operand.
pub(crate) fn error(args: &[SForm], span: Span) -> Diagnostic {
    match parse(args, span) {
        Err(diagnostic) => diagnostic,
        Ok(_) => fail("case* malformado", span),
    }
}

/// The E0116 diagnostic with `message` at `at`.
fn fail(message: &str, at: Span) -> Diagnostic {
    Diagnostic::error("E0116", message).with_span(at)
}

/// Validates the operands and collects the clauses.
fn parse(args: &[SForm], span: Span) -> Result<CaseStar<'_>, Diagnostic> {
    let [local, shift, mask, default, imap, switch, test_type, rest @ ..] = args else {
        return Err(fail("case* requer 7 ou 8 operandos", span));
    };
    if rest.len() > 1 {
        return Err(fail("case* requer 7 ou 8 operandos", span));
    }
    let Some(local_name) = local_symbol(local) else {
        return Err(fail(
            "case*: o primeiro operando deve ser um local",
            local.span,
        ));
    };
    for operand in [shift, mask] {
        if !matches!(operand.node.strip_meta(), Form::Int(_)) {
            return Err(fail("case*: shift e mask devem ser inteiros", operand.span));
        }
    }
    check_keyword(
        switch,
        &["compact", "sparse"],
        "case*: switch-type deve ser :compact ou :sparse",
    )?;
    check_keyword(
        test_type,
        &["int", "hash-equiv", "hash-identity"],
        "case*: test-type deve ser :int, :hash-equiv ou :hash-identity",
    )?;
    let skip = skip_keys(rest.first())?;
    let clauses = clauses(imap, &skip, local_name)?;
    Ok(CaseStar {
        local,
        default,
        clauses,
    })
}

/// The name of an unqualified symbol operand, or `None`.
fn local_symbol(form: &SForm) -> Option<&str> {
    match form.node.strip_meta() {
        Form::Symbol(name) if name.ns.is_none() => Some(&name.name),
        _ => None,
    }
}

/// Fails with `message` unless `form` is one of the unqualified `keywords`.
fn check_keyword(form: &SForm, keywords: &[&str], message: &str) -> Result<(), Diagnostic> {
    match form.node.strip_meta() {
        Form::Keyword(k) if k.ns.is_none() && keywords.contains(&k.name.as_str()) => Ok(()),
        _ => Err(fail(message, form.span)),
    }
}

/// The keys of the optional `skip-check` operand: absent, `nil` or a set of
/// integers.
fn skip_keys(operand: Option<&SForm>) -> Result<Vec<i64>, Diagnostic> {
    let message = "case*: skip-check deve ser nil ou um conjunto de chaves";
    let Some(form) = operand else {
        return Ok(Vec::new());
    };
    match form.node.strip_meta() {
        Form::Nil => Ok(Vec::new()),
        Form::Set(items) => items
            .iter()
            .map(|item| match item.node.strip_meta() {
                Form::Int(key) => Ok(*key),
                _ => Err(fail(message, item.span)),
            })
            .collect(),
        _ => Err(fail(message, form.span)),
    }
}

/// The clauses of `imap`, expanding each collision bucket into its pairs.
fn clauses<'a>(imap: &'a SForm, skip: &[i64], local: &str) -> Result<Vec<Clause<'a>>, Diagnostic> {
    let message = "case*: imap deve mapear inteiros para [teste resultado]";
    let Form::Map(entries) = imap.node.strip_meta() else {
        return Err(fail(message, imap.span));
    };
    let mut out = Vec::new();
    for (key, value) in entries {
        let Form::Int(key) = key.node.strip_meta() else {
            return Err(fail(message, key.span));
        };
        let Form::Vector(pair) = value.node.strip_meta() else {
            return Err(fail(message, value.span));
        };
        let [test, result] = pair.as_slice() else {
            return Err(fail(message, value.span));
        };
        if skip.contains(key) {
            out.extend(bucket(result, local)?);
        } else {
            out.push(Clause {
                test: quoted(test),
                result,
            });
        }
    }
    Ok(out)
}

/// The pairs of a collision bucket's `(condp = local test result ... default)`.
fn bucket<'a>(result: &'a SForm, local: &str) -> Result<Vec<Clause<'a>>, Diagnostic> {
    let malformed = || {
        fail(
            "case*: entrada em skip-check deve ser (condp = local teste resultado ... default)",
            result.span,
        )
    };
    let Form::List(items) = result.node.strip_meta() else {
        return Err(malformed());
    };
    let [head, predicate, expr, pairs @ ..] = items.as_slice() else {
        return Err(malformed());
    };
    let shape_ok = is_core_symbol(head, "condp")
        && is_core_symbol(predicate, "=")
        && local_symbol(expr) == Some(local)
        && pairs.len() % 2 == 1;
    if !shape_ok {
        return Err(malformed());
    }
    let tests = &pairs[..pairs.len() - 1];
    Ok(tests
        .chunks_exact(2)
        .map(|pair| Clause {
            test: pair[0].clone(),
            result: &pair[1],
        })
        .collect())
}

/// Whether `form` is `name` or `clojure.core/name`.
fn is_core_symbol(form: &SForm, name: &str) -> bool {
    matches!(
        form.node.strip_meta(),
        Form::Symbol(sym) if sym.name == name && matches!(sym.ns.as_deref(), None | Some("clojure.core"))
    )
}

/// `(quote form)` at the span of `form`.
fn quoted(form: &SForm) -> SForm {
    let quote = Spanned::new(Form::sym("quote"), form.span);
    Spanned::new(Form::List(vec![quote, form.clone()]), form.span)
}

/// The equality chain of `parsed`, built from the last clause outwards.
fn lower(parsed: &CaseStar<'_>, span: Span) -> SForm {
    let list = |items: Vec<SForm>| Spanned::new(Form::List(items), span);
    let equals = Spanned::new(Form::Symbol(Name::qualified("clojure.core", "=")), span);
    parsed
        .clauses
        .iter()
        .rev()
        .fold(parsed.default.clone(), |otherwise, clause| {
            let test = list(vec![
                equals.clone(),
                parsed.local.clone(),
                clause.test.clone(),
            ]);
            list(vec![
                Spanned::new(Form::sym("if"), span),
                test,
                clause.result.clone(),
                otherwise,
            ])
        })
}

#[cfg(test)]
#[path = "../tests/unit/case_star/mod.rs"]
mod tests;
