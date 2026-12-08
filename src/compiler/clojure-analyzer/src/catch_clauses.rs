//! `try` clauses and class-based `catch` dispatch (ADR-0021 slice 3, #325).
//!
//! [`split_try`] separates a `try` form into its body, `catch` clauses and
//! optional `finally`. [`catch_handler`] turns the clauses into the single
//! one-argument handler that `Prim::Try` calls with the thrown value:
//!
//! - A `Throwable` clause matches every thrown value: it binds the value
//!   directly and ends the chain.
//! - A registered class tests the value's host class against the class and its
//!   registered subclasses: `(contains? '#{...} (__cljn-host-object-class v))`.
//! - `cljn.io/IOException` names the native I/O errors (IO_SPEC): `cljn.io` and
//!   the runtime throw `{:kind ...}` maps directly, so it selects exactly the
//!   values without a host class.
//! - Any other name is E0140 at the class symbol, as the JVM rejects an unknown
//!   class at compile time (#357); a misspelled class never catches silently.
//! - When no clause matches, the handler rethrows the value; the runtime still
//!   runs `finally` (`cljn_try`).
//!
//! Values thrown directly (data maps, keywords) have no host class: they match
//! `Exception` (the set then also holds `nil`) and the catch-all clauses, as
//! their JVM counterparts, exceptions of other classes, would.

use crate::host_classes::subclasses_of;
use crate::interop::{unsupported_class, ClassResolver, JavaNamer};
use crate::jvm_interop::{self, JvmOp};
use crate::primitives::unsupported as malformed;
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// Name of the handler parameter that holds the thrown value while the clauses
/// test it. The `__cljn` prefix keeps it out of user code's namespace.
const CAUGHT: &str = "__cljn-caught";

/// The `catch` class of native I/O errors, which are maps thrown directly.
const NATIVE_IO_ERROR: &str = "cljn.io/IOException";

/// One `(catch Class binding body...)` clause.
#[derive(Debug, Clone)]
pub(crate) struct CatchClause {
    /// The class symbol as written, e.g. `IllegalArgumentException`.
    pub(crate) class: String,
    /// The span of the class symbol, for E0140.
    pub(crate) class_span: Span,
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
    /// Java handles that are instances of this unregistered class, through the
    /// JVM bridge (spike #437).
    Java(String),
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
        class_span: items[1].span,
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

/// The values a `catch` of `class` selects, or `None` for a name that is neither
/// registered nor [`NATIVE_IO_ERROR`]. `Throwable` catches everything; other
/// registered classes catch their own instances and those of their registered
/// subclasses, and `Exception` also catches values thrown directly, which have no
/// host class; the native I/O error class catches only those values.
pub(crate) fn catch_match(class: &str, resolve: ClassResolver<'_>) -> Option<CatchMatch> {
    if class == NATIVE_IO_ERROR {
        return Some(CatchMatch::Classes {
            classes: Vec::new(),
            plain_values: true,
        });
    }
    let c = resolve(class)?;
    if c.name == "java.lang.Throwable" {
        return Some(CatchMatch::All);
    }
    Some(CatchMatch::Classes {
        classes: subclasses_of(c),
        plain_values: c.name == "java.lang.Exception",
    })
}

/// Builds the dispatch over `catches`, whose selections are `matches`, for the
/// thrown value in [`CAUGHT`]: each clause binds the value and runs its body
/// when its class matches, otherwise the next clause is tried; after the last,
/// the value is rethrown.
///
/// `bridged` holds, per clause, the Java name of its class when the build uses
/// the JVM bridge: a Java exception handle of that class then matches too.
fn dispatch(
    catches: &[CatchClause],
    matches: Vec<CatchMatch>,
    bridged: Vec<Option<String>>,
    span: Span,
) -> SForm {
    let form = |f: Form| Spanned::new(f, span);
    let symbol = |n: &str| form(Form::sym(n));
    let core = |n: &str| form(Form::Symbol(Name::qualified("clojure.core", n)));
    let list = |items: Vec<SForm>| form(Form::List(items));
    let mut chain = list(vec![symbol("throw"), symbol(CAUGHT)]);
    let handle_of = |class: &str| {
        let payload = vec![symbol(CAUGHT)];
        jvm_interop::bridge_call(
            JvmOp::HandleInstanceP,
            jvm_interop::string(class, span),
            payload,
            span,
        )
    };
    for ((clause, selected), java) in catches.iter().zip(matches).zip(bridged).rev() {
        let mut bound = vec![
            symbol("let*"),
            form(Form::Vector(vec![symbol(&clause.binding), symbol(CAUGHT)])),
        ];
        bound.extend(clause.body.iter().cloned());
        let (classes, plain_values) = match selected {
            CatchMatch::All => {
                chain = list(bound);
                continue;
            }
            CatchMatch::Classes {
                classes,
                plain_values,
            } => (classes, plain_values),
            CatchMatch::Java(class) => {
                chain = list(vec![symbol("if"), handle_of(&class), list(bound), chain]);
                continue;
            }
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
        let test = match java {
            Some(class) => list(vec![
                symbol("if"),
                test,
                form(Form::Bool(true)),
                handle_of(&class),
            ]),
            None => test,
        };
        chain = list(vec![symbol("if"), test, list(bound), chain]);
    }
    chain
}

/// The single handler for `catches` as `(parameter, body)`, or `None` without
/// clauses. One catch-all clause keeps its own binding and body unchanged.
/// `resolve` maps class names as written to registered classes (`:import`).
///
/// # Errors
///
/// E0140 at the class symbol of the first clause whose class is unknown and,
/// without `java` (the JVM bridge namer, spike #437), unregistered.
pub(crate) fn catch_handler(
    catches: &[CatchClause],
    span: Span,
    resolve: ClassResolver<'_>,
    java: Option<JavaNamer<'_>>,
) -> Result<Option<(String, Vec<SForm>)>, Diagnostic> {
    let matches = catches
        .iter()
        .map(|c| {
            catch_match(&c.class, resolve)
                .or_else(|| java.map(|name| CatchMatch::Java(name(&c.class))))
                .ok_or_else(|| unsupported_class(&c.class, c.class_span))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let bridged = catches
        .iter()
        .map(|c| {
            java.filter(|_| c.class != NATIVE_IO_ERROR)
                .map(|name| name(&c.class))
        })
        .collect();
    Ok(match (catches, matches.as_slice()) {
        ([], _) => None,
        ([only], [CatchMatch::All]) => Some((only.binding.clone(), only.body.clone())),
        _ => Some((
            CAUGHT.to_string(),
            vec![dispatch(catches, matches, bridged, span)],
        )),
    })
}

#[cfg(test)]
#[path = "../tests/unit/catch_clauses/mod.rs"]
mod tests;
