//! Primitive `^long` and `^double` hints of function methods (#1530).
//!
//! On Clojure 1.12.5 a `fn`, `defn` or `defn-` method whose parameters or
//! parameter vector carry the tag `long` or `double` coerces those arguments
//! and its result on every call, through every call path (`apply` and higher-
//! order calls included). This module rewrites such a method into explicit
//! coercions that the analyzer and the bootstrap interpreter both run:
//! - a `^double` value becomes `(double x)`: a number converted, nil a
//!   NullPointerException and any other value a ClassCastException;
//! - a `^long` argument becomes `(long x)` of `x` cast to `Number` first, as
//!   `RT.longCast` converts it: a character throws ClassCastException where
//!   `long` alone would take its code, a double or ratio truncates toward
//!   zero, and a value outside the long range throws IllegalArgumentException;
//! - a `^long` result becomes `(unchecked-long x)`, Java's
//!   `Number.longValue()`, as the JVM returns it: a double truncates and
//!   saturates at the long bounds and a BigInt keeps its low 64 bits.
//!
//! ```text
//! ([^long n ^double x] body...) => ([n x] (let* [n (long (if (char? n) (num n) n))
//!                                                x (double x)] body...))
//! (^double [a b] body...)       => ([a b] (double (loop* [a a b b] body...)))
//! (^long [a] body...)           => ([a] (unchecked-long (do body...)))
//! ```
//!
//! The rebinding `let*` keeps the arity, and a `recur` to the method runs it
//! again, as the JVM converts at the method entry. A result coercion wraps the
//! body, so a body that may `recur` is first wrapped in a `loop*` over the
//! parameters, which the `recur` then targets. A `defn`'s name tag, or the
//! `:tag` of its attribute map, is the return tag of every method whose
//! parameter vector has no tag of its own, as the JVM `defn` passes it as
//! `:rettag`. The rewritten methods and name carry no primitive tag, so a
//! second expansion finds nothing to do.
//!
//! A method with a primitive parameter or vector tag is a JVM primitive
//! method: it takes at most four parameters and no rest parameter, otherwise
//! [`validate`] and the rewrite report E0118 at the parameter vector. A
//! `defn` name tag alone does not make a method primitive.
//!
//! Unlike the JVM, checks that need static types are not made: a body whose
//! type differs from a primitive return tag (`Mismatched primitive return`)
//! and a `recur` argument of another type compile and are coerced at run
//! time. Tags other than `long` and `double`, such as `^int`, are ignored.

use crate::macros::{prefix_len, Gensym};
use crate::{core_symbol, names_form};
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, SForm};
use tags::{map_tag, rewrap, strip, tag_of, without_primitive_tag, Prim, Tag};

mod tags;

/// The most parameters a JVM primitive method takes.
const MAX_PRIMITIVE_PARAMETERS: usize = 4;

/// Rewrites the primitive hints of `(head args...)` when `head` is `fn`,
/// `defn` or `defn-`, as the module documentation describes; `None` for
/// another head or when no method coerces anything.
///
/// The name, docstring and attribute map are kept, without their primitive
/// `:tag`.
///
/// # Errors
///
/// E0118 at the parameter vector of a primitive method with more than four
/// parameters or a rest parameter.
pub fn expand(head: &str, args: &[SForm], span: Span) -> Result<Option<SForm>, Diagnostic> {
    let defines = matches!(head, "defn" | "defn-");
    if !defines && head != "fn" {
        return Ok(None);
    }
    let prefix = prefix_len(args);
    let return_tag = if defines {
        prefix_tag(&args[..prefix])
    } else {
        None
    };
    let Some(methods) = coerce_methods(&args[prefix..], return_tag, span)? else {
        return Ok(None);
    };
    let mut items = vec![core_symbol(head, span)];
    items.extend(args[..prefix].iter().map(without_primitive_tag));
    items.extend(methods);
    Ok(Some(Spanned::new(Form::List(items), span)))
}

/// The next method rewrite of `(head args...)` for `fn`, `defn` or `defn-`:
/// the pattern parameters first ([`crate::destructure::expand_fn`]), then,
/// once every parameter is a symbol, the primitive hints ([`expand`]).
/// `None` when neither rewrites anything.
///
/// # Errors
///
/// The E0110/E0100 diagnostic of an invalid pattern, or E0118 as [`expand`].
pub fn expand_methods(
    head: &str,
    args: &[SForm],
    span: Span,
    gensym: &mut Gensym<'_>,
) -> Result<Option<SForm>, Diagnostic> {
    match crate::destructure::expand_fn(head, args, span, gensym)? {
        Some(destructured) => Ok(Some(destructured)),
        None => expand(head, args, span),
    }
}

/// Checks the primitive methods of every `fn`, `defn` and `defn-` form of
/// the expanded program `forms`, outside quoted data, as [`validate`] does.
/// For an engine that drops expansion errors: [`expand`] removes the tags it
/// rewrites, so only a rejected method still carries them.
///
/// # Errors
///
/// E0118 of the first invalid method, in source order.
pub fn check_program(forms: &[SForm]) -> Result<(), Diagnostic> {
    forms.iter().try_for_each(check_form)
}

/// [`check_program`] of one form and the forms inside it.
fn check_form(form: &SForm) -> Result<(), Diagnostic> {
    match &form.node {
        Form::List(items) if is_quote(items) => Ok(()),
        Form::List(items) => {
            if let Some((_, args)) = items.split_first().filter(|(head, _)| names_fn(head)) {
                validate(&args[prefix_len(args)..])?;
            }
            items.iter().try_for_each(check_form)
        }
        Form::Vector(items) | Form::Set(items) => items.iter().try_for_each(check_form),
        Form::Map(pairs) => pairs
            .iter()
            .try_for_each(|(key, value)| check_form(key).and_then(|()| check_form(value))),
        Form::Meta { form, .. } => check_form(form),
        _ => Ok(()),
    }
}

/// Whether `head` names `fn`, `defn` or `defn-`.
fn names_fn(head: &SForm) -> bool {
    matches!(&head.node, Form::Symbol(name) if ["fn", "defn", "defn-"].iter().any(|form| names_form(name, form)))
}

/// The methods of `(defn args...)` with their pattern parameters and then
/// their primitive hints rewritten, the name tag included; `None` when
/// nothing coerces. For an engine that builds the `fn` of a `defn` itself
/// and keeps the name's metadata.
///
/// # Errors
///
/// As [`expand_methods`].
pub fn defn_methods(
    args: &[SForm],
    span: Span,
    gensym: &mut Gensym<'_>,
) -> Result<Option<Vec<SForm>>, Diagnostic> {
    let destructured = crate::destructure::expand_fn("defn", args, span, gensym)?;
    let args = match destructured.as_ref().map(|form| &form.node) {
        Some(Form::List(items)) => &items[1..],
        _ => args,
    };
    let prefix = prefix_len(args);
    coerce_methods(&args[prefix..], prefix_tag(&args[..prefix]), span)
}

/// Checks that every primitive method of the `fn` methods `methods` takes
/// at most four parameters and no rest parameter.
///
/// # Errors
///
/// E0118 at the parameter vector of the first method that does not.
pub fn validate(methods: &[SForm]) -> Result<(), Diagnostic> {
    method_parts(methods)
        .iter()
        .try_for_each(|(params, _)| primitive_parameters(params).map(drop))
}

/// The primitive return tag of a `defn` prefix (name, docstring, attribute
/// map): the attribute map's `:tag`, which the JVM merges over the name's.
fn prefix_tag(prefix: &[SForm]) -> Option<Prim> {
    let attributes = prefix
        .iter()
        .rev()
        .find_map(|form| match &form.node {
            Form::Map(pairs) => Some(map_tag(pairs)),
            _ => None,
        })
        .unwrap_or(Tag::Absent);
    let tag = match attributes {
        Tag::Absent => prefix.first().map_or(Tag::Absent, tag_of),
        tag => tag,
    };
    match tag {
        Tag::Primitive(prim) => Some(prim),
        _ => None,
    }
}

/// Rewrites every method of `methods`, a single `[params] body...` method or
/// `([params] body...)` arities followed by an optional attribute map;
/// `None` when no method coerces anything.
fn coerce_methods(
    methods: &[SForm],
    return_tag: Option<Prim>,
    span: Span,
) -> Result<Option<Vec<SForm>>, Diagnostic> {
    if let Some(params) = methods.first().filter(|form| is_vector(form)) {
        let method = coerce_method(params, &methods[1..], return_tag, span)?;
        return Ok(method.map(|(params, body)| [vec![params], body].concat()));
    }
    let mut changed = false;
    let mut output = Vec::with_capacity(methods.len());
    for method in methods {
        let Form::List(parts) = &method.node else {
            output.push(method.clone());
            continue;
        };
        let Some((params, body)) = parts.split_first().filter(|(params, _)| is_vector(params))
        else {
            output.push(method.clone());
            continue;
        };
        match coerce_method(params, body, return_tag, method.span)? {
            Some((params, body)) => {
                changed = true;
                let items = [vec![params], body].concat();
                output.push(Spanned::new(Form::List(items), method.span));
            }
            None => output.push(method.clone()),
        }
    }
    Ok(changed.then_some(output))
}

/// The parameter vector and body of each method of `methods`.
fn method_parts(methods: &[SForm]) -> Vec<(&SForm, &[SForm])> {
    if let Some(params) = methods.first().filter(|form| is_vector(form)) {
        return vec![(params, &methods[1..])];
    }
    methods
        .iter()
        .filter_map(|method| match &method.node {
            Form::List(parts) => parts.split_first().filter(|(params, _)| is_vector(params)),
            _ => None,
        })
        .collect()
}

/// One method `params body...` rewritten, or `None` when it coerces
/// nothing. `return_tag` applies when `params` has no tag of its own.
fn coerce_method(
    params: &SForm,
    body: &[SForm],
    return_tag: Option<Prim>,
    span: Span,
) -> Result<Option<(SForm, Vec<SForm>)>, Diagnostic> {
    let coerced = primitive_parameters(params)?;
    let result = match tag_of(params) {
        Tag::Primitive(prim) => Some(prim),
        Tag::Other => None,
        Tag::Absent => return_tag,
    };
    if coerced.is_empty() && result.is_none() {
        return Ok(None);
    }
    let Form::Vector(items) = params.node.strip_meta() else {
        return Ok(None);
    };
    let mut body = body.to_vec();
    if !coerced.is_empty() {
        body = vec![coerce_parameters(&coerced, &body, span)];
    }
    if let Some(prim) = result {
        body = vec![coerce_result(prim, items, body, span)];
    }
    let simple = items.iter().map(without_primitive_tag).collect();
    let vector = Spanned::new(Form::Vector(simple), params.span);
    Ok(Some((rewrap(params, vector), body)))
}

/// The primitive parameters of the parameter vector `params`, each with its
/// type, in order.
///
/// # Errors
///
/// E0118 at `params` when it makes a primitive method, by a primitive
/// parameter or vector tag, with a rest parameter or more than four
/// parameters.
fn primitive_parameters(params: &SForm) -> Result<Vec<(SForm, Prim)>, Diagnostic> {
    let Form::Vector(items) = params.node.strip_meta() else {
        return Ok(Vec::new());
    };
    let coerced: Vec<(SForm, Prim)> = items
        .iter()
        .filter_map(|item| match (tag_of(item), item.node.strip_meta()) {
            (Tag::Primitive(prim), Form::Symbol(_)) => Some((strip(item), prim)),
            _ => None,
        })
        .collect();
    let primitive = !coerced.is_empty() || matches!(tag_of(params), Tag::Primitive(_));
    if !primitive {
        return Ok(coerced);
    }
    let error = |message: &str| Err(Diagnostic::error("E0118", message).with_span(params.span));
    if items.iter().any(is_amp) {
        return error("funções com hints primitivos não podem ser variádicas");
    }
    if items.len() > MAX_PRIMITIVE_PARAMETERS {
        return error("funções com hints primitivos aceitam no máximo 4 parâmetros");
    }
    Ok(coerced)
}

/// `(let* [p (coerce p) ...] body...)` for the primitive parameters
/// `coerced`.
fn coerce_parameters(coerced: &[(SForm, Prim)], body: &[SForm], span: Span) -> SForm {
    let bindings = coerced
        .iter()
        .flat_map(|(name, prim)| [name.clone(), coerce_local(*prim, name, span)])
        .collect();
    let mut items = vec![
        symbol("let*", span),
        Spanned::new(Form::Vector(bindings), span),
    ];
    items.extend(body.iter().cloned());
    Spanned::new(Form::List(items), span)
}

/// The coercion of the result of `body`, a method whose parameters are
/// `params`, to `prim`: `(double value)` or `(unchecked-long value)`. A body
/// that may `recur` runs in a `loop*` over the parameters, so the `recur`
/// stays in tail position.
fn coerce_result(prim: Prim, params: &[SForm], body: Vec<SForm>, span: Span) -> SForm {
    let value = if body.iter().any(may_recur) {
        let bindings = params
            .iter()
            .filter(|item| !is_amp(item))
            .map(strip)
            .flat_map(|name| [name.clone(), name])
            .collect();
        let head = vec![
            symbol("loop*", span),
            Spanned::new(Form::Vector(bindings), span),
        ];
        Spanned::new(Form::List([head, body].concat()), span)
    } else {
        let head = vec![symbol("do", span)];
        Spanned::new(Form::List([head, body].concat()), span)
    };
    match prim {
        Prim::Double => call("double", vec![value], span),
        Prim::Long => call("unchecked-long", vec![value], span),
    }
}

/// The coercion of the parameter `name` to `prim`: `(double name)`, or
/// `(long (if (char? name) (num name) name))`, where `num` throws the JVM's
/// ClassCastException of a character cast to `Number`.
fn coerce_local(prim: Prim, name: &SForm, span: Span) -> SForm {
    match prim {
        Prim::Double => call("double", vec![name.clone()], span),
        Prim::Long => {
            let test = call("char?", vec![name.clone()], span);
            let cast = call("num", vec![name.clone()], span);
            let branch = vec![symbol("if", span), test, cast, name.clone()];
            call("long", vec![Spanned::new(Form::List(branch), span)], span)
        }
    }
}

/// Whether `form` may hold a `recur` outside quoted data: any `recur`
/// symbol counts, also one that a nested loop or function targets, so the
/// answer errs toward the `loop*`, which is always correct.
fn may_recur(form: &SForm) -> bool {
    match &form.node {
        Form::Symbol(name) => name.ns.is_none() && name.name == "recur",
        Form::List(items) if is_quote(items) => false,
        Form::List(items) | Form::Vector(items) | Form::Set(items) => items.iter().any(may_recur),
        Form::Map(pairs) => pairs.iter().any(|(k, v)| may_recur(k) || may_recur(v)),
        Form::Meta { form, .. } => may_recur(form),
        _ => false,
    }
}

/// Whether `items` is a `(quote ...)` form.
fn is_quote(items: &[SForm]) -> bool {
    matches!(items.first().map(|head| &head.node), Some(Form::Symbol(name)) if name.ns.is_none() && name.name == "quote")
}

/// Whether `form` is a vector, under any metadata.
fn is_vector(form: &SForm) -> bool {
    matches!(form.node.strip_meta(), Form::Vector(_))
}

/// Whether `form` is the `&` of a rest parameter.
fn is_amp(form: &SForm) -> bool {
    matches!(form.node.strip_meta(), Form::Symbol(name) if name.ns.is_none() && name.name == "&")
}

/// The unqualified special-form symbol `name` at `span`.
fn symbol(name: &str, span: Span) -> SForm {
    Spanned::new(Form::sym(name), span)
}

/// `(clojure.core/function arguments...)` at `span`.
fn call(function: &str, arguments: Vec<SForm>, span: Span) -> SForm {
    let items = [vec![core_symbol(function, span)], arguments].concat();
    Spanned::new(Form::List(items), span)
}

#[cfg(test)]
#[path = "../tests/unit/prim_hints/mod.rs"]
mod tests;
