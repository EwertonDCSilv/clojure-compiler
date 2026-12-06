//! `try` clauses and class-based `catch` dispatch (ADR-0021 slice 3, #325).
//!
//! [`split_try`] separates a `try` form into its body, `catch` clauses and
//! optional `finally`. [`catch_handler`] turns the clauses into the single
//! one-argument handler that `Prim::Try` calls with the thrown value:
//!
//! - A clause whose class matches every thrown value (`Throwable`, or a name
//!   outside the host-class registry, which keeps the catch-all meaning of the
//!   native subset) binds the value directly and ends the chain.
//! - A registered class tests the value's host class against the class and its
//!   registered subclasses: `(contains? '#{...} (__cljn-host-object-class v))`.
//! - When no clause matches, the handler rethrows the value; the runtime still
//!   runs `finally` (`cljn_try`).
//!
//! Values thrown directly (data maps, keywords) have no host class: they match
//! `Exception` (the set then also holds `nil`) and the catch-all clauses, as
//! their JVM counterparts, exceptions of other classes, would.

use crate::host_classes::subclasses_of;
use crate::interop::ClassResolver;
use crate::primitives::unsupported as malformed;
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// Name of the handler parameter that holds the thrown value while the clauses
/// test it. The `__cljn` prefix keeps it out of user code's namespace.
const CAUGHT: &str = "__cljn-caught";

/// One `(catch Class binding body...)` clause.
#[derive(Debug, Clone)]
pub(crate) struct CatchClause {
    /// The class symbol as written, e.g. `IllegalArgumentException`.
    pub(crate) class: String,
    /// The local bound to the thrown value.
    pub(crate) binding: String,
    /// The handler body.
    pub(crate) body: Vec<SForm>,
}

/// A `try` form split into its parts, in source order.
#[derive(Debug, Clone)]
pub(crate) struct TryParts {
    /// Expressions before the first `catch` or `finally`.
    pub(crate) body: Vec<SForm>,
    /// The `catch` clauses, tried in order.
    pub(crate) catches: Vec<CatchClause>,
    /// The `finally` body, if any.
    pub(crate) finally: Option<Vec<SForm>>,
}

/// How a `catch` class selects thrown values.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CatchMatch {
    /// Every thrown value.
    All,
    /// Host objects whose class is one of these fully qualified names and, when
    /// `plain_values` holds, values without a host class.
    Classes {
        /// Fully qualified names of the selected classes.
        classes: Vec<&'static str>,
        /// Whether values thrown directly (no host class) are selected too.
        plain_values: bool,
    },
}

/// The operator name of `form` when it is a list headed by an unqualified symbol.
fn clause_head(form: &SForm) -> Option<&str> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    match items.first()?.node.strip_meta() {
        Form::Symbol(name) if name.ns.is_none() => Some(name.name.as_str()),
        _ => None,
    }
}

/// Parses `(catch Class binding body...)`, given as its list items.
fn parse_catch(items: &[SForm], span: Span) -> Result<CatchClause, Diagnostic> {
    if items.len() < 3 {
        return Err(malformed("catch requer classe, binding e corpo", span));
    }
    let Form::Symbol(class) = items[1].node.strip_meta() else {
        return Err(malformed(
            "catch: classe deve ser um símbolo",
            items[1].span,
        ));
    };
    let Form::Symbol(binding) = items[2].node.strip_meta() else {
        return Err(malformed(
            "catch: binding deve ser um símbolo",
            items[2].span,
        ));
    };
    let class = match &class.ns {
        Some(ns) => format!("{ns}/{}", class.name),
        None => class.name.clone(),
    };
    Ok(CatchClause {
        class,
        binding: binding.name.clone(),
        body: items[3..].to_vec(),
    })
}

/// Splits the arguments of `(try ...)` at `span` into body, catches and finally.
///
/// # Errors
///
/// E0100 for a malformed `catch`, a second `finally`, or an expression after a
/// `catch`/`finally` clause.
pub(crate) fn split_try(args: &[SForm], span: Span) -> Result<TryParts, Diagnostic> {
    let mut parts = TryParts {
        body: Vec::new(),
        catches: Vec::new(),
        finally: None,
    };
    for form in args {
        let items = match form.node.strip_meta() {
            Form::List(items) => items.as_slice(),
            _ => &[],
        };
        match clause_head(form) {
            Some("catch") if parts.finally.is_none() => {
                parts.catches.push(parse_catch(items, form.span)?);
            }
            Some("finally") if parts.finally.is_none() => {
                parts.finally = Some(items[1..].to_vec());
            }
            Some("finally") => return Err(malformed("try: múltiplos finally", span)),
            _ if !parts.catches.is_empty() || parts.finally.is_some() => {
                return Err(malformed(
                    "try: expressão de corpo após catch/finally",
                    form.span,
                ));
            }
            _ => parts.body.push(form.clone()),
        }
    }
    Ok(parts)
}

/// The values a `catch` of `class` selects: unregistered names and `Throwable`
/// catch everything; other registered classes catch their own instances and
/// those of their registered subclasses, and `Exception` also catches values
/// thrown directly, which have no host class.
pub(crate) fn catch_match(class: &str, resolve: ClassResolver<'_>) -> CatchMatch {
    match resolve(class) {
        None => CatchMatch::All,
        Some(c) if c.name == "java.lang.Throwable" => CatchMatch::All,
        Some(c) => CatchMatch::Classes {
            classes: subclasses_of(c),
            plain_values: c.name == "java.lang.Exception",
        },
    }
}

/// Builds the dispatch over `catches` for the thrown value in [`CAUGHT`]: each
/// clause binds the value and runs its body when its class matches, otherwise
/// the next clause is tried; after the last, the value is rethrown.
fn dispatch(catches: &[CatchClause], span: Span, resolve: ClassResolver<'_>) -> SForm {
    let form = |f: Form| Spanned::new(f, span);
    let symbol = |n: &str| form(Form::sym(n));
    let core = |n: &str| form(Form::Symbol(Name::qualified("clojure.core", n)));
    let list = |items: Vec<SForm>| form(Form::List(items));
    let mut chain = list(vec![symbol("throw"), symbol(CAUGHT)]);
    for clause in catches.iter().rev() {
        let mut bound = vec![
            symbol("let*"),
            form(Form::Vector(vec![symbol(&clause.binding), symbol(CAUGHT)])),
        ];
        bound.extend(clause.body.iter().cloned());
        let (classes, plain_values) = match catch_match(&clause.class, resolve) {
            CatchMatch::All => {
                chain = list(bound);
                continue;
            }
            CatchMatch::Classes {
                classes,
                plain_values,
            } => (classes, plain_values),
        };
        let mut names: Vec<SForm> = classes.iter().map(|c| symbol(c)).collect();
        if plain_values {
            names.push(form(Form::Nil));
        }
        let names = form(Form::Set(names));
        let test = list(vec![
            core("contains?"),
            list(vec![symbol("quote"), names]),
            list(vec![core("__cljn-host-object-class"), symbol(CAUGHT)]),
        ]);
        chain = list(vec![symbol("if"), test, list(bound), chain]);
    }
    chain
}

/// The single handler for `catches` as `(parameter, body)`, or `None` without
/// clauses. One catch-all clause keeps its own binding and body unchanged.
/// `resolve` maps class names as written to registered classes (`:import`).
pub(crate) fn catch_handler(
    catches: &[CatchClause],
    span: Span,
    resolve: ClassResolver<'_>,
) -> Option<(String, Vec<SForm>)> {
    match catches {
        [] => None,
        [only] if catch_match(&only.class, resolve) == CatchMatch::All => {
            Some((only.binding.clone(), only.body.clone()))
        }
        _ => Some((CAUGHT.to_string(), vec![dispatch(catches, span, resolve)])),
    }
}

#[cfg(test)]
#[path = "../tests/unit/catch_clauses/mod.rs"]
mod tests;
