//! `letfn`: mutually recursive local functions (issue #465).
//!
//! `(letfn [(f params body...) ...] body...)` binds each name to its function in
//! the body and inside every function. A native closure captures values when it
//! is created, so a function that mentions a `letfn` name reads it from a cell,
//! as a self-referring named `fn` does ([`super::named_fn`]). The cells are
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
//!
//! `letfn` itself expands one step, as the JVM macro does, to the special form
//! `(letfn* [f (clojure.core/fn f params body...) ...] body...)` (#1232), and
//! `letfn*` goes through the lowering above (issue #728). A function
//! name equal to its binding is dropped, because the cell already provides it; a
//! different name stays on the `fn` and refers to the function itself.
//!
//! A malformed `letfn` stays unexpanded and is reported by the analyzer; a
//! malformed `letfn*` is reported as E0115 by [`star_error`].

use super::named_fn::mentions;
use super::{auto_gensym, Gensym};
use clojure_diagnostics::Diagnostic;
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
    /// The `letfn*` function's own name, kept when it differs from the binding.
    self_name: Option<&'a SForm>,
}

/// Parses `(name [params] body...)` or `(name ([params] body...)...)`, or `None`.
fn parse_spec(spec: &SForm) -> Option<FnSpec<'_>> {
    let Form::List(items) = spec.node.strip_meta() else {
        return None;
    };
    let (name, tail) = items.split_first()?;
    let text = binding_name(name)?;
    let (methods, single) = parse_methods(tail)?;
    Some(FnSpec {
        name,
        text,
        methods,
        single,
        self_name: None,
    })
}

/// Parses one `letfn*` pair `name (fn name? methods...)`, or `None`.
fn parse_star_pair<'a>(name: &'a SForm, value: &'a SForm) -> Option<FnSpec<'a>> {
    let text = binding_name(name)?;
    let tail = fn_tail(value)?;
    let (own_name, tail) = match tail.first().map(|f| f.node.strip_meta()) {
        Some(Form::Symbol(own)) => (Some((&tail[0], own.name.as_str())), &tail[1..]),
        _ => (None, tail),
    };
    let (methods, single) = parse_methods(tail)?;
    let self_name = own_name
        .filter(|(_, own)| *own != text)
        .map(|(form, _)| form);
    Some(FnSpec {
        name,
        text,
        methods,
        single,
        self_name,
    })
}

/// The unqualified name of a binding symbol, or `None`.
fn binding_name(name: &SForm) -> Option<&str> {
    match name.node.strip_meta() {
        Form::Symbol(sym) if sym.ns.is_none() => Some(&sym.name),
        _ => None,
    }
}

/// The operands of a `(fn ...)`, `(fn* ...)` or `(clojure.core/fn ...)` form.
fn fn_tail(value: &SForm) -> Option<&[SForm]> {
    let Form::List(items) = value.node.strip_meta() else {
        return None;
    };
    let (head, tail) = items.split_first()?;
    match head.node.strip_meta() {
        Form::Symbol(sym)
            if matches!(sym.name.as_str(), "fn" | "fn*")
                && matches!(sym.ns.as_deref(), None | Some("clojure.core")) =>
        {
            Some(tail)
        }
        _ => None,
    }
}

/// Splits `[params] body...` or `([params] body...)...` into methods; the flag
/// says whether the single-method form was used. `None` when empty or malformed.
fn parse_methods(tail: &[SForm]) -> Option<(Vec<&[SForm]>, bool)> {
    if matches!(tail.first()?.node.strip_meta(), Form::Vector(_)) {
        return Some((vec![tail], true));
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
    Some((methods, false))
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
    let mut items = vec![b.core("fn")];
    items.extend(spec.self_name.cloned());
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

/// Rewrites `(letfn [fnspecs...] body...)` as the JVM's `letfn*` form, and
/// lowers `(letfn* [name fn ...] body...)`; returns `None` for another head or
/// a malformed call.
pub fn expand(head: &str, args: &[SForm], span: Span, gensym: &mut Gensym<'_>) -> Option<SForm> {
    let (bindings, body) = args.split_first()?;
    let Form::Vector(forms) = bindings.node.strip_meta() else {
        return None;
    };
    let specs = match head {
        "letfn" => return star_form(forms, body, span),
        "letfn*" if forms.len() % 2 == 0 => forms
            .chunks_exact(2)
            .map(|pair| parse_star_pair(&pair[0], &pair[1]))
            .collect::<Option<Vec<_>>>()?,
        _ => return None,
    };
    Some(lower(&specs, body, span, gensym))
}

/// `(letfn* [f (clojure.core/fn f params body...) ...] body...)`: each
/// `fnspec` with `clojure.core/fn` in front, as the JVM `letfn` writes it, or
/// `None` when a `fnspec` is malformed.
fn star_form(fnspecs: &[SForm], body: &[SForm], span: Span) -> Option<SForm> {
    let b = Builder { span };
    let mut pairs = Vec::with_capacity(fnspecs.len() * 2);
    for fnspec in fnspecs {
        let spec = parse_spec(fnspec)?;
        let Form::List(items) = fnspec.node.strip_meta() else {
            return None;
        };
        pairs.push(spec.name.clone());
        let function = std::iter::once(b.core("fn")).chain(items.iter().cloned());
        pairs.push(Spanned::new(Form::List(function.collect()), fnspec.span));
    }
    let mut out = vec![b.sym("letfn*"), b.vector(pairs)];
    out.extend(body.iter().cloned());
    Some(b.list(out))
}

/// The `let*` that fills a cell for each referenced function before `body`.
fn lower(specs: &[FnSpec<'_>], body: &[SForm], span: Span, gensym: &mut Gensym<'_>) -> SForm {
    let b = Builder { span };
    let cells: Vec<(&FnSpec<'_>, SForm)> = specs
        .iter()
        .filter(|s| is_referenced(specs, s.text))
        .map(|s| (s, b.sym(&auto_gensym(gensym, "cell"))))
        .collect();
    let mut locals = Vec::new();
    for (_, cell) in &cells {
        locals.push(cell.clone());
        locals.push(b.list(vec![b.core("atom"), Spanned::new(Form::Nil, span)]));
    }
    for spec in specs {
        locals.push(spec.name.clone());
        locals.push(function(&b, spec, &cells));
    }
    let mut out = vec![b.sym("let*"), b.vector(locals)];
    for (spec, cell) in &cells {
        out.push(b.list(vec![b.core("reset!"), cell.clone(), spec.name.clone()]));
    }
    out.extend(body.iter().cloned());
    b.list(out)
}

/// E0115 for a `letfn*` call that [`expand`] left unexpanded, at the first
/// offending form: the bindings, an odd vector, a name, or a value that is not
/// a `fn` form.
pub fn star_error(args: &[SForm], span: Span) -> Diagnostic {
    let error = |message: String, at: Span| Diagnostic::error("E0115", message).with_span(at);
    let Some(bindings) = args.first() else {
        return error("letfn* requer vetor de bindings".into(), span);
    };
    let Form::Vector(forms) = bindings.node.strip_meta() else {
        return error("letfn* requer vetor de bindings".into(), bindings.span);
    };
    if forms.len() % 2 != 0 {
        return error("letfn*: bindings em pares".into(), bindings.span);
    }
    for pair in forms.chunks_exact(2) {
        let Some(text) = binding_name(&pair[0]) else {
            let message = "letfn*: o nome deve ser um símbolo sem namespace";
            return error(message.into(), pair[0].span);
        };
        if parse_star_pair(&pair[0], &pair[1]).is_none() {
            let message = format!("letfn*: o valor de `{text}` deve ser uma forma (fn ...)");
            return error(message, pair[1].span);
        }
    }
    error("letfn* malformado".into(), span)
}

#[cfg(test)]
#[path = "../../tests/unit/macros/letfn/mod.rs"]
mod tests;
