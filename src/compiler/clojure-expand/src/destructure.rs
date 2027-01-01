//! Sequential and associative destructuring for the compiled pipeline.
//!
//! Core-macro expansion calls this module to rewrite vector and map binding
//! patterns in `let`, `loop`, `fn`, `defn`, `defn-`, `defmethod`, and inline
//! methods (`defrecord`, `deftype`, `extend-type`, `extend-protocol`, `reify`)
//! into simple-symbol bindings before semantic analysis. Patterns follow the Clojure 1.12.5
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
//! A map pattern coerces its value as the JVM does (issue #275): a seq of keyword
//! arguments, as after `&`, becomes a map, and a one-item seq yields that item.
//! `:syms` reads quoted-symbol keys (#1150). Malformed patterns are left unexpanded; the
//! analyzer then calls [`binding_error`], [`fn_form_error`], or
//! [`definition_error`], which rerun the same grammar and report E0110 at the
//! offending element. Positional patterns over a string bind its UTF-16 units
//! (issues #216, #322).

mod associative;
mod pattern;

use crate::core_symbol;
use crate::subset::unsupported;
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, SForm};
use pattern::{
    is_amp, is_keyword, is_symbol, is_vector, list, malformed, rest_operand, symbol, with_body,
    Emitter,
};

use crate::macros::prefix_len;
use crate::Gensym;
pub(crate) use pattern::validate;

/// Rewrites a `let` whose bindings contain patterns into one flat `let*`.
///
/// Returns `Ok(None)` when every binding is already a symbol or the binding
/// vector is malformed (the analyzer reports E0104).
///
/// # Errors
///
/// Returns the E0110/E0100 diagnostic of the first invalid pattern.
pub fn expand_let(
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
pub fn expand_loop(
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
            let local = symbol(&gensym("G__"), pattern.span);
            outer.extend([local.clone(), init, pattern.clone(), local.clone()]);
            local
        };
        iterated.extend([local.clone(), local.clone()]);
        inner.extend([pattern.clone(), local]);
    }
    let vector = |items| Spanned::new(Form::Vector(items), args[0].span);
    let inner_let = with_body(
        vec![core_symbol("let", span), vector(inner)],
        &args[1..],
        span,
    );
    let looped = list(
        vec![symbol("loop*", span), vector(iterated), inner_let],
        span,
    );
    Ok(Some(list(
        vec![core_symbol("let", span), vector(outer), looped],
        span,
    )))
}

/// Rewrites destructured parameters of `fn`, `defn`, or `defn-`.
///
/// Each pattern parameter becomes a generated parameter destructured by an
/// inner `let` around the method body; simple parameters and `&` are kept, so
/// arities are unchanged. The name, docstring, and attribute map are kept.
/// A rewritten parameter vector keeps its metadata, such as a return tag.
///
/// # Errors
///
/// Returns the E0110/E0100 diagnostic of the first invalid parameter.
pub fn expand_fn(
    head: &str,
    args: &[SForm],
    span: Span,
    gensym: &mut Gensym<'_>,
) -> Result<Option<SForm>, Diagnostic> {
    let prefix = prefix_len(args);
    let Some(methods) = rewrite_methods(&args[prefix..], span, gensym)? else {
        return Ok(None);
    };
    // The head names clojure.core's form, which a namespace may exclude (#1349).
    let mut items = vec![core_symbol(head, span)];
    items.extend(args[..prefix].iter().cloned());
    items.extend(methods);
    Ok(Some(list(items, span)))
}

/// Rewrites destructured parameters of `(defmethod name dispatch-value fn-tail)`.
///
/// The fn tail is rewritten as [`expand_fn`] rewrites one, so a pattern
/// parameter becomes a generated parameter bound by an inner `let` (#1350).
/// `None` when the form is too short or no parameter is a pattern.
///
/// # Errors
///
/// Returns the E0110/E0100 diagnostic of the first invalid parameter.
pub fn expand_defmethod(
    args: &[SForm],
    span: Span,
    gensym: &mut Gensym<'_>,
) -> Result<Option<SForm>, Diagnostic> {
    let Some(tail) = args.get(2..).filter(|tail| !tail.is_empty()) else {
        return Ok(None);
    };
    let Some(methods) = rewrite_methods(tail, span, gensym)? else {
        return Ok(None);
    };
    let mut items = vec![core_symbol("defmethod", span)];
    items.extend(args[..2].iter().cloned());
    items.extend(methods);
    Ok(Some(list(items, span)))
}

/// Rewrites destructured parameters of the inline methods of `defrecord`,
/// `deftype`, `extend-type`, `extend-protocol`, or `reify` named `head`.
///
/// Each list operand after the form's fixed prefix (the name and fields, the
/// type, or the protocol) is a method `(name fn-tail)`, whose fn tail is
/// rewritten as [`expand_fn`] rewrites one (#1350). The head stays the
/// unqualified symbol, which the analyzer's record and type lowering expect.
/// `None` for another head or when no parameter is a pattern.
///
/// # Errors
///
/// Returns the E0110/E0100 diagnostic of the first invalid parameter.
pub fn expand_inline_methods(
    head: &str,
    args: &[SForm],
    span: Span,
    gensym: &mut Gensym<'_>,
) -> Result<Option<SForm>, Diagnostic> {
    let prefix = match head {
        "defrecord" | "deftype" => 2,
        "extend-type" | "extend-protocol" => 1,
        "reify" => 0,
        _ => return Ok(None),
    };
    let Some(specs) = args.get(prefix..) else {
        return Ok(None);
    };
    let mut changed = false;
    let mut items = vec![symbol(head, span)];
    items.extend(args[..prefix].iter().cloned());
    for spec in specs {
        let rewritten = inline_method(spec, gensym)?;
        changed |= rewritten.is_some();
        items.push(rewritten.unwrap_or_else(|| spec.clone()));
    }
    Ok(changed.then(|| list(items, span)))
}

/// The method `(name fn-tail)` with its patterns rewritten, or `None` for
/// another operand or a method without patterns.
fn inline_method(spec: &SForm, gensym: &mut Gensym<'_>) -> Result<Option<SForm>, Diagnostic> {
    let Form::List(parts) = spec.node.strip_meta() else {
        return Ok(None);
    };
    let Some((name, tail)) = parts.split_first().filter(|(_, tail)| !tail.is_empty()) else {
        return Ok(None);
    };
    let Some(methods) = rewrite_methods(tail, spec.span, gensym)? else {
        return Ok(None);
    };
    let items = [vec![name.clone()], methods].concat();
    Ok(Some(list(items, spec.span)))
}

/// Diagnoses a non-symbol `let`/`loop` binding that expansion did not rewrite.
///
/// Invalid patterns report their grammar error. A valid vector pattern can only
/// reach the analyzer under `let*` or `loop*`, which do not destructure.
pub fn binding_error(form: &str, pattern: &SForm) -> Diagnostic {
    match validate(pattern) {
        Err(diagnostic) => diagnostic,
        Ok(()) => malformed(
            pattern,
            format!("{form} não faz destructuring; use let ou loop"),
        ),
    }
}

/// Diagnoses an `fn` whose method list could not be parsed.
pub fn fn_form_error(methods: &[SForm], span: Span) -> Diagnostic {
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
pub fn definition_error(args: &[SForm], span: Span) -> Diagnostic {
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
        let local = symbol(&gensym("p__"), item.span);
        bindings.extend([item.clone(), local.clone()]);
        simple.push(local);
    }
    let vector = Spanned::new(Form::Vector(bindings), params.span);
    let inner = with_body(vec![core_symbol("let", span), vector], body, span);
    let vector = Spanned::new(Form::Vector(simple), params.span);
    Ok(Some((with_metadata_of(params, vector), vec![inner])))
}

/// `vector` under the metadata layers of the parameter vector `params`, so a
/// return tag such as `^long` survives the rewrite (#1530).
fn with_metadata_of(params: &SForm, vector: SForm) -> SForm {
    let Form::Meta { meta, form } = &params.node else {
        return vector;
    };
    let form = Box::new(with_metadata_of(form, vector));
    let meta = meta.clone();
    Spanned::new(Form::Meta { meta, form }, params.span)
}

/// Rejects `:as` and malformed `&` placement in a parameter vector.
fn check_parameter_grammar(items: &[SForm]) -> Result<(), Diagnostic> {
    if let Some(marker) = items.iter().find(|item| is_keyword(item, "as")) {
        return Err(malformed(marker, "`:as` não é permitido em parâmetros"));
    }
    let Some(position) = items.iter().position(is_amp) else {
        return Ok(());
    };
    rest_operand(&items[position], items.get(position + 1))?;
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

#[cfg(test)]
#[path = "../tests/unit/destructure/mod.rs"]
mod tests;
