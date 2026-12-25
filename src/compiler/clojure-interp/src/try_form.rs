//! `throw` and `try`/`catch`/`finally` in the build-time interpreter (#921).
//!
//! `(throw e)` raises the exception value `e` as [`Control::Thrown`]. `try`
//! evaluates its body; when it fails with a thrown exception or an
//! interpreter error, the first `catch` clause whose class is the exception's
//! class or a superclass binds it and yields its body's value, and otherwise
//! the failure goes on unchanged. `finally` runs after the body and any
//! handler, on every path, and its value is discarded; a failure inside it
//! replaces the original outcome, as on the JVM. A `recur` passes through.

use crate::exceptions::{exception, is_a, resolve_class, RUNTIME_EXCEPTION};
use crate::{Control, EvalError, Interp, E};
use clojure_span::Span;
use clojure_syntax::{Form, SForm};
use clojure_value::{Scope, Value};
use std::rc::Rc;

/// The parts of a `try` form.
struct TryParts<'f> {
    body: &'f [SForm],
    catches: Vec<Catch<'f>>,
    finally: Option<&'f [SForm]>,
}

/// One `(catch Class local body...)` clause.
struct Catch<'f> {
    class: &'static str,
    local: String,
    body: &'f [SForm],
}

impl Control {
    /// The error this failure reports where evaluation stops: an
    /// interpreter error as is, an uncaught exception as its message (or its
    /// class without one), and a `recur` as the error `recur` builds.
    pub(crate) fn into_error(self, recur: impl FnOnce() -> EvalError) -> EvalError {
        match self {
            Control::Err(error) | Control::Typed(error, _) => error,
            Control::Thrown(value, span) => EvalError {
                msg: uncaught_message(&value),
                span,
            },
            Control::Recur(_) => recur(),
        }
    }
}

/// The message an uncaught exception reports.
fn uncaught_message(value: &Value) -> String {
    match value {
        Value::Exception(thrown) => thrown
            .message
            .as_deref()
            .unwrap_or(&thrown.class)
            .to_string(),
        other => clojure_value::print_str(other),
    }
}

impl Interp {
    /// `(throw e)`: raises the exception `e`, or the exception that a
    /// Throwable host object of the compiled core stands for (#1292).
    pub(crate) fn sf_throw(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let [form] = args else {
            return Err(EvalError::at("throw requer 1 argumento", span).into());
        };
        match self.eval(form, env)? {
            value @ Value::Exception(_) => Err(Control::Thrown(value, Some(span))),
            other => {
                if let Some(thrown) = crate::exceptions::from_host_object(&other) {
                    return Err(Control::Thrown(thrown, Some(span)));
                }
                let message = format!("throw requer uma exceção, não {}", other.type_name());
                Err(EvalError::at(message, span).into())
            }
        }
    }

    /// `(try body... (catch Class e handler...)... (finally cleanup...))`.
    pub(crate) fn sf_try(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let imports = &self.referrals.imports;
        let parts = try_parts(args, span, &|short| imports.get(short).cloned())?;
        let outcome = match self.sf_do(parts.body, env) {
            Err(failure @ (Control::Err(_) | Control::Thrown(..) | Control::Typed(..))) => {
                self.handle(failure, &parts.catches, env)
            }
            other => other,
        };
        if let Some(cleanup) = parts.finally {
            self.sf_do(cleanup, env)?;
        }
        outcome
    }

    /// Runs the first clause of `catches` that matches `failure`, or returns
    /// `failure` unchanged when none does.
    fn handle(&mut self, failure: Control, catches: &[Catch<'_>], env: &Option<Rc<Scope>>) -> E {
        let caught = caught_value(&failure);
        let Value::Exception(thrown) = &caught else {
            return Err(failure);
        };
        let Some(clause) = catches.iter().find(|c| is_a(&thrown.class, c.class)) else {
            return Err(failure);
        };
        let scope = Some(Scope::child(
            env.clone(),
            vec![(clause.local.clone(), caught.clone())],
        ));
        self.sf_do(clause.body, &scope)
    }
}

/// The exception value `failure` carries: the thrown value, or a
/// `RuntimeException` with the message of an interpreter error.
fn caught_value(failure: &Control) -> Value {
    match failure {
        Control::Thrown(value, _) | Control::Typed(_, value) => value.clone(),
        Control::Err(error) => {
            exception(RUNTIME_EXCEPTION, Some(&error.msg), Value::Nil, Value::Nil)
        }
        Control::Recur(_) => Value::Nil,
    }
}

/// Splits the arguments of `try` into its body, `catch` clauses and `finally`.
///
/// # Errors
///
/// A malformed `catch`, an unknown class, a body form after a clause or a
/// clause after `finally` is an error at `span`. `imported` gives the full
/// name of a class the namespace imports by its short name.
fn try_parts<'f>(
    args: &'f [SForm],
    span: Span,
    imported: &dyn Fn(&str) -> Option<String>,
) -> Result<TryParts<'f>, EvalError> {
    let first_clause = args.iter().position(|form| clause_head(form).is_some());
    let (body, clauses) = args.split_at(first_clause.unwrap_or(args.len()));
    let mut parts = TryParts {
        body,
        catches: Vec::new(),
        finally: None,
    };
    for clause in clauses {
        let (head, rest) =
            clause_head(clause).ok_or_else(|| try_error("forma após catch", span))?;
        if parts.finally.is_some() {
            return Err(try_error("cláusula após finally", span));
        }
        match head {
            "catch" => parts.catches.push(catch_clause(rest, span, imported)?),
            _ => parts.finally = Some(rest),
        }
    }
    Ok(parts)
}

/// The head (`catch` or `finally`) and the remaining forms of a clause.
fn clause_head(form: &SForm) -> Option<(&'static str, &[SForm])> {
    let Form::List(items) = &form.node else {
        return None;
    };
    let (head, rest) = items.split_first()?;
    match head.node.strip_meta() {
        Form::Symbol(name) if name.ns.is_none() && name.name == "catch" => Some(("catch", rest)),
        Form::Symbol(name) if name.ns.is_none() && name.name == "finally" => {
            Some(("finally", rest))
        }
        _ => None,
    }
}

/// The class, local and body of the arguments of a `catch` clause; a class
/// is found by its written name, else by the name `imported` gives (#1280).
fn catch_clause<'f>(
    rest: &'f [SForm],
    span: Span,
    imported: &dyn Fn(&str) -> Option<String>,
) -> Result<Catch<'f>, EvalError> {
    let [class, local, body @ ..] = rest else {
        return Err(try_error("catch requer classe e local", span));
    };
    let (Form::Symbol(class), Form::Symbol(local)) =
        (class.node.strip_meta(), local.node.strip_meta())
    else {
        return Err(try_error("catch requer classe e local simbólicos", span));
    };
    let written = class.to_string();
    let class = resolve_class(&written)
        .or_else(|| imported(&written).and_then(|full| resolve_class(&full)))
        .ok_or_else(|| try_error(&format!("classe desconhecida em catch: {written}"), span))?;
    Ok(Catch {
        class,
        local: local.name.clone(),
        body,
    })
}

/// A `try` syntax error at `span`.
fn try_error(message: &str, span: Span) -> EvalError {
    EvalError::at(format!("try: {message}"), span)
}

#[cfg(test)]
#[path = "../tests/unit/try_form/mod.rs"]
mod tests;
