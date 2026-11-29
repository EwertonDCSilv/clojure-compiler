//! Sequential and associative destructuring for the compiled pipeline.
//!
//! Core-macro expansion calls this module to rewrite vector and map binding
//! patterns in `let`, `loop`, `fn`, `defn`, and `defn-` into simple-symbol
//! bindings before semantic analysis. Patterns follow the Clojure 1.12.5
//! `destructure` grammar, nested to any depth: `[binding* (& binding)? (:as
//! name)?]` for vectors and `:keys`/`:strs`/`:as`/`:or` plus explicit
//! `binding key` entries for maps (see `associative`).
//!
//! Each vector pattern binds its value once to a generated local. Positional
//! elements read `(nth v i nil)`; the `&` element binds the remaining sequence,
//! or `nil` when nothing remains; `:as` binds the whole value. The generated
//! calls use only primitives, which the analyzer resolves before lexical locals,
//! so user bindings cannot capture them. Bindings keep source order, so a later
//! name shadows an earlier one as in Clojure. Each map pattern also binds its
//! value once; `:as` comes first, then every read is `(get m key)` or, with an
//! `:or` default, `(get m key default)`.
//!
//! Map patterns after `&` (keyword arguments) and `:syms` are rejected with
//! E0100; the JVM coercion of a seq bound to a map pattern is not reproduced, so
//! such a value reads `nil`. Malformed patterns are left unexpanded; the
//! analyzer then calls [`binding_error`], [`fn_form_error`], or
//! [`definition_error`], which rerun the same grammar and report E0110 at the
//! offending element. Native `nth` does not
//! index strings, so positional string patterns fail at runtime, unlike the JVM
//! (issue #216).

mod associative;
mod pattern;

use crate::primitives::unsupported;
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, SForm};
use pattern::{
    is_amp, is_keyword, is_symbol, is_vector, list, malformed, reject_keyword_arguments,
    rest_operand, symbol, with_body, Emitter,
};

pub(crate) use pattern::{validate, Gensym};

/// Rewrites a `let` whose bindings contain patterns into one flat `let*`.
///
/// Returns `Ok(None)` when every binding is already a symbol or the binding
/// vector is malformed (the analyzer reports E0104).
///
/// # Errors
///
/// Returns the E0110/E0100 diagnostic of the first invalid pattern.
pub(crate) fn expand_let(
    args: &[SForm],
    span: Span,
    gensym: &mut Gensym<'_>,
) -> Result<Option<SForm>, Diagnostic> {
    let Some(bindings) = pattern_bindings(args) else {
        return Ok(None);
    };
    let mut emitter = Emitter::new(gensym);
    for pair in bindings.chunks_exact(2) {
        emitter.bind(&pair[0], pair[1].clone())?;
    }
    Ok(Some(emitter.into_let(args[0].span, &args[1..], span)))
}

/// Rewrites a destructuring `loop` as Clojure's `loop` macro does.
///
/// Initial values are destructured by an outer `let`, so later initializers see
/// earlier destructured names. `loop*` iterates over one generated local per
/// pattern, and an inner `let` destructures them again on every iteration. The
/// `recur` arity therefore stays equal to the number of source bindings.
///
/// # Errors
///
/// Returns the E0110/E0100 diagnostic of the first invalid pattern.
pub(crate) fn expand_loop(
    args: &[SForm],
    span: Span,
    gensym: &mut Gensym<'_>,
) -> Result<Option<SForm>, Diagnostic> {
    let Some(bindings) = pattern_bindings(args) else {
        return Ok(None);
    };
    let (mut outer, mut iterated, mut inner) = (Vec::new(), Vec::new(), Vec::new());
    for pair in bindings.chunks_exact(2) {
        let (pattern, init) = (&pair[0], pair[1].clone());
        let local = if is_symbol(pattern) {
            outer.extend([pattern.clone(), init]);
            pattern.clone()
        } else {
            validate(pattern)?;
            let local = symbol(&gensym("loop"), pattern.span);
            outer.extend([local.clone(), init, pattern.clone(), local.clone()]);
            local
        };
        iterated.extend([local.clone(), local.clone()]);
        inner.extend([pattern.clone(), local]);
    }
    let vector = |items| Spanned::new(Form::Vector(items), args[0].span);
    let inner_let = with_body(vec![symbol("let", span), vector(inner)], &args[1..], span);
    let looped = list(
        vec![symbol("loop*", span), vector(iterated), inner_let],
        span,
    );
    Ok(Some(list(
        vec![symbol("let", span), vector(outer), looped],
        span,
    )))
}

/// Rewrites destructured parameters of `fn`, `defn`, or `defn-`.
///
/// Each pattern parameter becomes a generated parameter destructured by an
/// inner `let` around the method body; simple parameters and `&` are kept, so
/// arities are unchanged. The name, docstring, and attribute map are kept.
/// Metadata on a rewritten parameter vector is dropped; the analyzer ignores it.
///
/// # Errors
///
/// Returns the E0110/E0100 diagnostic of the first invalid parameter.
pub(crate) fn expand_fn(
    head: &str,
    args: &[SForm],
    span: Span,
    gensym: &mut Gensym<'_>,
) -> Result<Option<SForm>, Diagnostic> {
    let prefix = prefix_len(args);
    let Some(methods) = rewrite_methods(&args[prefix..], span, gensym)? else {
        return Ok(None);
    };
    let mut items = vec![symbol(head, span)];
    items.extend(args[..prefix].iter().cloned());
    items.extend(methods);
    Ok(Some(list(items, span)))
}

/// Diagnoses a non-symbol `let`/`loop` binding that expansion did not rewrite.
///
/// Invalid patterns report their grammar error. A valid vector pattern can only
/// reach the analyzer under `let*` or `loop*`, which do not destructure.
pub(crate) fn binding_error(form: &str, pattern: &SForm) -> Diagnostic {
    match validate(pattern) {
        Err(diagnostic) => diagnostic,
        Ok(()) => malformed(
            pattern,
            format!("{form} não faz destructuring; use let ou loop"),
        ),
    }
}

/// Diagnoses an `fn` whose method list could not be parsed.
pub(crate) fn fn_form_error(methods: &[SForm], span: Span) -> Diagnostic {
    first_parameter_error(methods).unwrap_or_else(|| {
        unsupported(
            "fn: forma inválida (esperava [params] corpo ou aridades)",
            span,
        )
    })
}

/// Diagnoses a `def`/`defn` that top-level recognition did not accept.
///
/// An invalid parameter pattern is reported first; otherwise the definition is
/// misplaced, because a well-formed top-level `defn` never reaches the analyzer.
pub(crate) fn definition_error(args: &[SForm], span: Span) -> Diagnostic {
    let methods = args.get(prefix_len(args)..).unwrap_or_default();
    first_parameter_error(methods)
        .unwrap_or_else(|| unsupported("def/defn só é permitido no nível de topo", span))
}

/// Rewrites each method's parameters; `None` when no parameter is a pattern.
fn rewrite_methods(
    methods: &[SForm],
    span: Span,
    gensym: &mut Gensym<'_>,
) -> Result<Option<Vec<SForm>>, Diagnostic> {
    if let Some(params) = methods.first().filter(|form| is_vector(form)) {
        let rewritten = rewrite_method(params, &methods[1..], span, gensym)?;
        return Ok(rewritten.map(|(params, body)| [vec![params], body].concat()));
    }
    let mut output = Vec::with_capacity(methods.len());
    let mut changed = false;
    for method in methods {
        let Form::List(parts) = method.node.strip_meta() else {
            return Ok(None);
        };
        let Some(params) = parts.first() else {
            return Ok(None);
        };
        match rewrite_method(params, &parts[1..], method.span, gensym)? {
            Some((params, body)) => {
                changed = true;
                let items = [vec![params], body].concat();
                output.push(list(items, method.span));
            }
            None => output.push(method.clone()),
        }
    }
    Ok(changed.then_some(output))
}

/// Rewrites one parameter vector and body; `None` when nothing destructures.
///
/// Parameters follow `[binding* (& binding)?]`; `:as` is not allowed here.
fn rewrite_method(
    params: &SForm,
    body: &[SForm],
    span: Span,
    gensym: &mut Gensym<'_>,
) -> Result<Option<(SForm, Vec<SForm>)>, Diagnostic> {
    let Form::Vector(items) = params.node.strip_meta() else {
        return Ok(None);
    };
    check_parameter_grammar(items)?;
    if items.iter().all(is_symbol) {
        return Ok(None);
    }
    let (mut simple, mut bindings) = (Vec::with_capacity(items.len()), Vec::new());
    for item in items {
        if is_symbol(item) {
            simple.push(item.clone());
            continue;
        }
        validate(item)?;
        let local = symbol(&gensym("p"), item.span);
        bindings.extend([item.clone(), local.clone()]);
        simple.push(local);
    }
    let vector = Spanned::new(Form::Vector(bindings), params.span);
    let inner = with_body(vec![symbol("let", span), vector], body, span);
    Ok(Some((
        Spanned::new(Form::Vector(simple), params.span),
        vec![inner],
    )))
}

/// Rejects `:as` and malformed `&` placement in a parameter vector.
fn check_parameter_grammar(items: &[SForm]) -> Result<(), Diagnostic> {
    if let Some(marker) = items.iter().find(|item| is_keyword(item, "as")) {
        return Err(malformed(marker, "`:as` não é permitido em parâmetros"));
    }
    let Some(position) = items.iter().position(is_amp) else {
        return Ok(());
    };
    let rest = rest_operand(&items[position], items.get(position + 1))?;
    reject_keyword_arguments(rest)?;
    match items.get(position + 2) {
        Some(extra) => Err(malformed(extra, "apenas um binding pode seguir `&`")),
        None => Ok(()),
    }
}

/// Returns the first parameter-pattern diagnostic among `fn`/`defn` methods.
fn first_parameter_error(methods: &[SForm]) -> Option<Diagnostic> {
    let mut discard = |_: &str| String::new();
    let params: Vec<&SForm> = match methods.first() {
        Some(first) if is_vector(first) => vec![first],
        _ => methods
            .iter()
            .filter_map(|method| match method.node.strip_meta() {
                Form::List(parts) => parts.first(),
                _ => None,
            })
            .collect(),
    };
    params
        .into_iter()
        .find_map(|params| rewrite_method(params, &[], params.span, &mut discard).err())
}

/// Returns the binding vector when it is well formed and contains a pattern.
fn pattern_bindings(args: &[SForm]) -> Option<&[SForm]> {
    let Form::Vector(bindings) = args.first()?.node.strip_meta() else {
        return None;
    };
    let has_pattern = bindings
        .iter()
        .step_by(2)
        .any(|pattern| !is_symbol(pattern));
    (bindings.len() % 2 == 0 && has_pattern).then_some(bindings.as_slice())
}

/// Counts the leading name, docstring, and attribute-map forms before methods.
fn prefix_len(args: &[SForm]) -> usize {
    args.iter()
        .take_while(|form| {
            matches!(
                form.node.strip_meta(),
                Form::Symbol(_) | Form::Str(_) | Form::Map(_)
            )
        })
        .count()
}

#[cfg(test)]
#[path = "../tests/unit/destructure/mod.rs"]
mod tests;
