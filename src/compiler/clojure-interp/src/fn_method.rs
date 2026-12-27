//! Closure methods of the bootstrap interpreter: parsing a `([params] body...)`
//! method of `fn` and binding call arguments to its parameters.
//!
//! [`crate::Interp`] builds a [`FnMethod`] per arity when it first evaluates a
//! `fn` form ([`crate::expansion_cache`]) and binds the arguments of every call through [`bind_params`] after
//! selecting the method by arity.

use crate::EvalError;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use clojure_value::{FnMethod, List, Value};

/// Adds the private flag of defn- to a Var's existing reader metadata.
pub(crate) fn private_name(name: SForm) -> SForm {
    let span = name.span;
    let key = Spanned::new(Form::Keyword(Name::simple("private")), span);
    let mut pairs = match &name.node {
        Form::Meta { meta, .. } => match &meta.node {
            Form::Map(pairs) => pairs.clone(),
            Form::Keyword(_) => vec![(meta.as_ref().clone(), Spanned::new(Form::Bool(true), span))],
            Form::Symbol(_) | Form::Str(_) => vec![(
                Spanned::new(Form::Keyword(Name::simple("tag")), span),
                meta.as_ref().clone(),
            )],
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    pairs.retain(|(candidate, _)| candidate.node != key.node);
    pairs.push((key, Spanned::new(Form::Bool(true), span)));
    Spanned::new(
        Form::Meta {
            meta: Box::new(Spanned::new(Form::Map(pairs), span)),
            form: Box::new(Spanned::new(name.node.strip_meta().clone(), span)),
        },
        span,
    )
}

/// Drops a trailing attribute map after multi-arity `defn` methods.
pub(crate) fn defn_body(mut forms: Vec<SForm>) -> Vec<SForm> {
    if matches!(
        forms.first().map(|f| f.node.strip_meta()),
        Some(Form::List(_))
    ) && matches!(
        forms.last().map(|f| f.node.strip_meta()),
        Some(Form::Map(_))
    ) {
        forms.pop();
    }
    forms
}

/// Parses the methods of `fn` operands `forms` after the optional name: one
/// `[params] body...` method, or one `([params] body...)` list per arity.
///
/// # Errors
///
/// An error at the span of a method that is no list, or of a malformed one.
pub(crate) fn parse_methods(forms: &[SForm], span: Span) -> Result<Vec<FnMethod>, EvalError> {
    if forms
        .first()
        .is_some_and(|f| matches!(f.node.strip_meta(), Form::Vector(_)))
    {
        return Ok(vec![parse_method(forms, span)?]);
    }
    forms
        .iter()
        .map(|m| match m.node.strip_meta() {
            Form::List(items) => parse_method(items, m.span),
            _ => Err(EvalError::at(
                "fn: método deve ser (params body...)",
                m.span,
            )),
        })
        .collect()
}

/// Parses `([params] body...)` of `fn*`: every parameter is a simple symbol,
/// since `fn` patterns were rewritten by the shared destructuring (#1150);
/// `& rest` names the variadic parameter.
fn parse_method(items: &[SForm], span: Span) -> Result<FnMethod, EvalError> {
    let params_form = items
        .first()
        .ok_or_else(|| EvalError::at("fn: faltam parâmetros", span))?;
    let params_vec = match params_form.node.strip_meta() {
        Form::Vector(p) => p,
        _ => {
            return Err(EvalError::at(
                "fn: parâmetros devem ser um vetor",
                params_form.span,
            ))
        }
    };
    let mut params = Vec::new();
    let mut rest = None;
    let mut it = params_vec.iter();
    while let Some(p) = it.next() {
        match p.node.strip_meta() {
            Form::Symbol(n) if n.ns.is_none() && n.name == "&" => {
                let r = it
                    .next()
                    .ok_or_else(|| EvalError::at("fn: `&` sem símbolo de rest", p.span))?;
                rest = Some(parameter_name(r)?);
            }
            _ => params.push(parameter_name(p)?),
        }
    }
    Ok(FnMethod {
        params,
        rest,
        body: items[1..].to_vec(),
    })
}

/// The simple symbol `param` names; a pattern under `fn*` is an error, as on
/// the JVM.
fn parameter_name(param: &SForm) -> Result<String, EvalError> {
    match param.node.strip_meta() {
        Form::Symbol(n) if n.ns.is_none() => Ok(n.name.clone()),
        _ => Err(EvalError::at(
            format!("fn* não faz destructuring; use fn: {}", param.node),
            param.span,
        )),
    }
}

/// Pairs `args` with the parameters of `method` after the arity check; the rest
/// arguments bind as a list, or nil when there are none.
pub(crate) fn bind_params(
    method: &FnMethod,
    args: &[Value],
) -> Result<Vec<(String, Value)>, EvalError> {
    if method.rest.is_some() {
        if args.len() < method.params.len() {
            return Err(EvalError::new(format!(
                "aridade errada: esperava ao menos {}, recebeu {}",
                method.params.len(),
                args.len()
            )));
        }
    } else if args.len() != method.params.len() {
        return Err(EvalError::new(format!(
            "aridade errada: esperava {}, recebeu {}",
            method.params.len(),
            args.len()
        )));
    }
    let mut bindings = Vec::with_capacity(method.params.len() + 1);
    for (p, a) in method.params.iter().zip(args.iter()) {
        bindings.push((p.clone(), a.clone()));
    }
    if let Some(rest) = &method.rest {
        let rest_vals: Vec<Value> = args[method.params.len()..].to_vec();
        let rest_list = if rest_vals.is_empty() {
            Value::Nil
        } else {
            Value::List(List::from_vec(rest_vals))
        };
        bindings.push((rest.clone(), rest_list));
    }
    Ok(bindings)
}
