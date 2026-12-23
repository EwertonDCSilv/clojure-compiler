//! Closure methods of the bootstrap interpreter: parsing a `([params] body...)`
//! method of `fn` and binding call arguments to its parameters.
//!
//! [`crate::Interp`] builds a [`FnMethod`] per arity when it evaluates `fn`
//! and binds the arguments of every call through [`bind_params`] after
//! selecting the method by arity.

use crate::{destructure, EvalError};
use clojure_span::Span;
use clojure_syntax::{Form, SForm};
use clojure_value::{FnMethod, List, Value};

/// Parses `([params] body...)`. Pattern parameters become generated names
/// destructured around the body; `& rest` names the variadic parameter.
pub(crate) fn parse_method(items: &[SForm], span: Span) -> Result<FnMethod, EvalError> {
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
    // Pattern parameters become generated names destructured around the body.
    let mut patterns = destructure::ParameterPatterns::default();
    let mut it = params_vec.iter();
    while let Some(p) = it.next() {
        match p.node.strip_meta() {
            Form::Symbol(n) if n.ns.is_none() && n.name == "&" => {
                let r = it
                    .next()
                    .ok_or_else(|| EvalError::at("fn: `&` sem símbolo de rest", p.span))?;
                rest = Some(patterns.name(r));
            }
            _ => params.push(patterns.name(p)),
        }
    }
    Ok(FnMethod {
        params,
        rest,
        body: patterns.wrap(&items[1..], span),
    })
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
