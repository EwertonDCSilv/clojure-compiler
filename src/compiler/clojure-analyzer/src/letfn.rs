//! `letfn`: mutually recursive local functions (issue #465).
//!
//! `(letfn [(f params body...) ...] body...)` binds each name to its function in
//! the body and inside every function. A native closure captures values when it
//! is created, so a function that mentions a `letfn` name reads it from a cell,
//! as a self-referring named `fn` does ([`crate::named_fn`]). The cells are
//! filled before the body runs:
//!
//! ```text
//! (let* [cell-f (clojure.core/atom nil) cell-g (clojure.core/atom nil)
//!        f (fn [n] (let* [g (clojure.core/deref cell-g)] (g n)))
//!        g (fn [n] (let* [f (clojure.core/deref cell-f)] (f n)))]
//!   (clojure.core/reset! cell-f f) (clojure.core/reset! cell-g g)
//!   body...)
//! ```
//!
//! Each method binds only the names it mentions and its parameters do not
//! shadow; `recur` still targets the method, because the `let*` wraps its whole
//! body after an optional condition map. Names no function mentions get no cell.
//! A malformed `letfn` stays unexpanded and is reported by the analyzer.

use crate::destructure::Gensym;
use crate::named_fn::mentions;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// One function of a `letfn` binding vector.
struct FnSpec<'a> {
    /// The name symbol as written.
    name: &'a SForm,
    /// The unqualified name.
    text: &'a str,
    /// Each method as `[params] body...`.
    methods: Vec<&'a [SForm]>,
    /// Whether the methods were written without their own lists, `(f [x] ...)`.
    single: bool,
}

/// Parses `(name [params] body...)` or `(name ([params] body...)...)`, or `None`.
fn parse_spec(spec: &SForm) -> Option<FnSpec<'_>> {
    let Form::List(items) = spec.node.strip_meta() else {
        return None;
    };
    let (name, tail) = items.split_first()?;
    let Form::Symbol(sym) = name.node.strip_meta() else {
        return None;
    };
    if sym.ns.is_some() || tail.is_empty() {
        return None;
    }
    if matches!(tail[0].node.strip_meta(), Form::Vector(_)) {
        return Some(FnSpec {
            name,
            text: &sym.name,
            methods: vec![tail],
            single: true,
        });
    }
    let methods = tail
        .iter()
        .map(|method| match method.node.strip_meta() {
            Form::List(m) if matches!(m.first()?.node.strip_meta(), Form::Vector(_)) => {
                Some(m.as_slice())
            }
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    Some(FnSpec {
        name,
        text: &sym.name,
        methods,
        single: false,
    })
}

/// Form builders sharing the span of the `letfn` call.
struct Builder {
    span: Span,
}

impl Builder {
    /// Unqualified symbol at the expansion span.
    fn sym(&self, text: &str) -> SForm {
        Spanned::new(Form::sym(text), self.span)
    }

    /// `clojure.core`-qualified symbol, which user locals cannot shadow.
    fn core(&self, text: &str) -> SForm {
        Spanned::new(
            Form::Symbol(Name::qualified("clojure.core", text)),
            self.span,
        )
    }

    /// List form at the expansion span.
    fn list(&self, items: Vec<SForm>) -> SForm {
        Spanned::new(Form::List(items), self.span)
    }

    /// Vector form at the expansion span.
    fn vector(&self, items: Vec<SForm>) -> SForm {
        Spanned::new(Form::Vector(items), self.span)
    }
}

/// The method `[params] body...` with each celled name it mentions, and its
/// parameters do not, bound from its cell around the body (after a leading
/// condition map).
fn wrap_method(b: &Builder, method: &[SForm], cells: &[(&FnSpec<'_>, SForm)]) -> Vec<SForm> {
    // INVARIANT: `parse_spec` only accepts methods that start with a params vector.
    let (params, body) = method.split_first().expect("parse_spec checked the params");
    let mut bindings = Vec::new();
    for (spec, cell) in cells {
        if body.iter().any(|f| mentions(f, spec.text)) && !mentions(params, spec.text) {
            bindings.push(spec.name.clone());
            bindings.push(b.list(vec![b.core("deref"), cell.clone()]));
        }
    }
    if bindings.is_empty() {
        return method.to_vec();
    }
    let has_conditions = body.len() > 1 && matches!(body[0].node.strip_meta(), Form::Map(_));
    let (conditions, rest) = body.split_at(usize::from(has_conditions));
    let mut inner = vec![b.sym("let*"), b.vector(bindings)];
    inner.extend(rest.iter().cloned());
    let mut out = vec![params.clone()];
    out.extend(conditions.iter().cloned());
    out.push(b.list(inner));
    out
}

/// The anonymous `fn` of `spec`, its methods reading celled names.
fn function(b: &Builder, spec: &FnSpec<'_>, cells: &[(&FnSpec<'_>, SForm)]) -> SForm {
    let mut items = vec![b.sym("fn")];
    if spec.single {
        items.extend(wrap_method(b, spec.methods[0], cells));
    } else {
        items.extend(
            spec.methods
                .iter()
                .map(|m| b.list(wrap_method(b, m, cells))),
        );
    }
    b.list(items)
}

/// Whether some function of `specs` mentions `name` in a method.
fn is_referenced(specs: &[FnSpec<'_>], name: &str) -> bool {
    specs
        .iter()
        .flat_map(|s| s.methods.iter())
        .any(|m| m.iter().any(|f| mentions(f, name)))
}

/// Rewrites `(letfn [fnspecs...] body...)`, or returns `None` for another head
/// or a malformed call.
pub(crate) fn expand(
    head: &str,
    args: &[SForm],
    span: Span,
    gensym: &mut Gensym<'_>,
) -> Option<SForm> {
    if head != "letfn" {
        return None;
    }
    let (bindings, body) = args.split_first()?;
    let Form::Vector(forms) = bindings.node.strip_meta() else {
        return None;
    };
    let specs = forms.iter().map(parse_spec).collect::<Option<Vec<_>>>()?;
    let b = Builder { span };
    let cells: Vec<(&FnSpec<'_>, SForm)> = specs
        .iter()
        .filter(|s| is_referenced(&specs, s.text))
        .map(|s| (s, b.sym(&gensym("cell"))))
        .collect();
    let mut locals = Vec::new();
    for (_, cell) in &cells {
        locals.push(cell.clone());
        locals.push(b.list(vec![b.core("atom"), Spanned::new(Form::Nil, span)]));
    }
    for spec in &specs {
        locals.push(spec.name.clone());
        locals.push(function(&b, spec, &cells));
    }
    let mut out = vec![b.sym("let*"), b.vector(locals)];
    for (spec, cell) in &cells {
        out.push(b.list(vec![b.core("reset!"), cell.clone(), spec.name.clone()]));
    }
    out.extend(body.iter().cloned());
    Some(b.list(out))
}

#[cfg(test)]
#[path = "../tests/unit/letfn/mod.rs"]
mod tests;
