//! Continuation-passing rewrite of one `go` body (ADR-0023, #369).
//!
//! [`Rewriter::rewrite_go`] turns a block body into a function of its
//! continuation `k`. Each method takes the continuation as the name of a local
//! one-argument function and returns a form that evaluates its input and calls
//! `k` with the value in tail position, or, for a park, hands `k` to the
//! compiled-core `__take`/`__put`. `lp` names the rewritten loop that a `recur`
//! re-enters, when there is one. See the parent module for the supported park
//! positions.

use super::{head_is, head_symbol, list_items, Rewriter, ASYNC_NS, OPAQUE_FORMS};
use crate::primitives::unsupported;
use clojure_diagnostics::Diagnostic;
use clojure_expand::builtin_name;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// Small form constructors at one span.
struct At(Span);

impl At {
    /// `node` at this span.
    fn form(&self, node: Form) -> SForm {
        Spanned::new(node, self.0)
    }
    /// Unqualified symbol at this span.
    fn sym(&self, name: &str) -> SForm {
        self.form(Form::sym(name))
    }
    /// Symbol in the core.async namespace.
    fn async_sym(&self, name: &str) -> SForm {
        self.form(Form::Symbol(Name::qualified(ASYNC_NS, name)))
    }
    /// List form at this span.
    fn list(&self, items: Vec<SForm>) -> SForm {
        self.form(Form::List(items))
    }
    /// `(fn* [params...] body)`.
    fn lambda(&self, params: Vec<SForm>, body: SForm) -> SForm {
        let params = self.form(Form::Vector(params));
        self.list(vec![self.sym("fn*"), params, body])
    }
    /// `(let* [name value] body)`.
    fn bind(&self, name: SForm, value: SForm, body: SForm) -> SForm {
        let binding = self.form(Form::Vector(vec![name, value]));
        self.list(vec![self.sym("let*"), binding, body])
    }
    /// `(k value)`.
    fn apply(&self, k: &str, value: SForm) -> SForm {
        self.list(vec![self.sym(k), value])
    }
}

/// How the evaluated values of a sequence of operands are finally used.
type Finish<'f> = &'f dyn Fn(Vec<SForm>) -> SForm;

impl Rewriter<'_> {
    /// `(go body...)` with nested blocks already rewritten.
    pub(super) fn rewrite_go(&mut self, body: &[SForm], span: Span) -> Result<SForm, Diagnostic> {
        let at = At(span);
        let k = self.fresh("k");
        let cps = self.cps_do(body, &k, None, span)?;
        let block = at.lambda(vec![at.sym(&k)], cps);
        Ok(at.list(vec![at.async_sym("__go"), block]))
    }

    /// Whether evaluating `form` parks, or recurs to the rewritten loop `lp`.
    pub(super) fn needs(&self, form: &SForm, lp: Option<&str>) -> bool {
        match form.node.strip_meta() {
            Form::List(_) if head_is(form, "quote") => false,
            Form::List(items) => {
                if self.is_park(form) || (lp.is_some() && head_is(form, "recur")) {
                    return true;
                }
                let inner = if ["loop", "loop*", "fn", "fn*"]
                    .iter()
                    .any(|h| head_is(form, h))
                {
                    None
                } else {
                    lp
                };
                items.iter().any(|item| self.needs(item, inner))
            }
            Form::Vector(items) | Form::Set(items) => items.iter().any(|i| self.needs(i, lp)),
            Form::Map(pairs) => pairs
                .iter()
                .any(|(k, v)| self.needs(k, lp) || self.needs(v, lp)),
            _ => false,
        }
    }

    /// Evaluates `form` and passes its value to the continuation named `k`.
    fn cps(&mut self, form: &SForm, k: &str, lp: Option<&str>) -> Result<SForm, Diagnostic> {
        let at = At(form.span);
        if !self.needs(form, lp) {
            return Ok(at.apply(k, form.clone()));
        }
        match form.node.strip_meta() {
            Form::List(items) => self.cps_list(form, items, k, lp),
            Form::Vector(items) => {
                self.values(items, lp, &|v| at.apply(k, at.form(Form::Vector(v))))
            }
            Form::Set(items) => self.values(items, lp, &|v| at.apply(k, at.form(Form::Set(v)))),
            Form::Map(pairs) => {
                let flat: Vec<SForm> = pairs
                    .iter()
                    .flat_map(|(a, b)| [a.clone(), b.clone()])
                    .collect();
                self.values(&flat, lp, &|v| {
                    let pairs = v
                        .chunks_exact(2)
                        .map(|p| (p[0].clone(), p[1].clone()))
                        .collect();
                    at.apply(k, at.form(Form::Map(pairs)))
                })
            }
            _ => Ok(at.apply(k, form.clone())),
        }
    }

    /// [`Self::cps`] for a list that parks.
    fn cps_list(
        &mut self,
        form: &SForm,
        items: &[SForm],
        k: &str,
        lp: Option<&str>,
    ) -> Result<SForm, Diagnostic> {
        let at = At(form.span);
        let head = head_symbol(form).cloned();
        let args = &items[1..];
        match head {
            Some(h) if self.names.names(&h, "<!") => {
                self.values(args, lp, &|v| park_call(&at, "__take", v, k))
            }
            Some(h) if self.names.names(&h, ">!") => {
                self.values(args, lp, &|v| park_call(&at, "__put", v, k))
            }
            // Core-macro expansions write `clojure.core/let` (#983).
            Some(h) => match builtin_name(&h).unwrap_or_default() {
                "recur" => self.cps_recur(args, lp, form.span),
                "do" => self.cps_do(args, k, lp, form.span),
                "if" => self.cps_if(args, k, lp, form.span),
                "let" | "let*" => self.cps_let(args, k, lp, form.span),
                "loop" | "loop*" => self.cps_loop(args, k, lp, form.span),
                op if OPAQUE_FORMS.contains(&op) => Err(unsupported(
                    format!("<! ou >! dentro de {op} não é suportado em go (ADR-0023)"),
                    form.span,
                )),
                _ => self.cps_call(items, k, lp, form.span),
            },
            _ => self.cps_call(items, k, lp, form.span),
        }
    }

    /// A call: the head stays in place and the operands are evaluated in order.
    fn cps_call(
        &mut self,
        items: &[SForm],
        k: &str,
        lp: Option<&str>,
        span: Span,
    ) -> Result<SForm, Diagnostic> {
        let at = At(span);
        let head = items[0].clone();
        if self.needs(&head, lp) {
            return Err(unsupported(
                "<! ou >! na posição de função não é suportado em go",
                span,
            ));
        }
        self.values(&items[1..], lp, &|v| {
            let mut call = vec![head.clone()];
            call.extend(v);
            at.apply(k, at.list(call))
        })
    }

    /// Evaluates `items` left to right and builds the result with `finish`.
    ///
    /// INVARIANT: effects keep their order. An operand that parks is evaluated
    /// through a continuation; a non-trivial operand before a later park is bound
    /// first; symbols, literals and operands after the last park stay in place.
    fn values(
        &mut self,
        items: &[SForm],
        lp: Option<&str>,
        finish: Finish<'_>,
    ) -> Result<SForm, Diagnostic> {
        self.values_from(items, lp, Vec::new(), finish)
    }

    /// Continues `values` from `items`; `done` holds the operands already placed.
    fn values_from(
        &mut self,
        items: &[SForm],
        lp: Option<&str>,
        mut done: Vec<SForm>,
        finish: Finish<'_>,
    ) -> Result<SForm, Diagnostic> {
        let Some((item, rest)) = items.split_first() else {
            return Ok(finish(done));
        };
        let at = At(item.span);
        if self.needs(item, lp) {
            let (value, k) = (self.fresh("v"), self.fresh("k"));
            done.push(at.sym(&value));
            let rest = self.values_from(rest, lp, done, finish)?;
            let inner = self.cps(item, &k, lp)?;
            return Ok(at.bind(at.sym(&k), at.lambda(vec![at.sym(&value)], rest), inner));
        }
        let later_parks = rest.iter().any(|r| self.needs(r, lp));
        if later_parks && list_items(item).is_some() {
            let value = self.fresh("v");
            done.push(at.sym(&value));
            let rest = self.values_from(rest, lp, done, finish)?;
            return Ok(at.bind(at.sym(&value), item.clone(), rest));
        }
        done.push(item.clone());
        self.values_from(rest, lp, done, finish)
    }

    /// `(do forms...)`: every value but the last is discarded.
    fn cps_do(
        &mut self,
        forms: &[SForm],
        k: &str,
        lp: Option<&str>,
        span: Span,
    ) -> Result<SForm, Diagnostic> {
        let at = At(span);
        let Some((first, rest)) = forms.split_first() else {
            return Ok(at.apply(k, at.form(Form::Nil)));
        };
        if rest.is_empty() {
            return self.cps(first, k, lp);
        }
        let rest = self.cps_do(rest, k, lp, span)?;
        if !self.needs(first, lp) {
            return Ok(at.list(vec![at.sym("do"), first.clone(), rest]));
        }
        let (ignored, next) = (self.fresh("_"), self.fresh("k"));
        let inner = self.cps(first, &next, lp)?;
        let cont = at.lambda(vec![at.sym(&ignored)], rest);
        Ok(at.bind(at.sym(&next), cont, inner))
    }

    /// `(if test then else?)`: both branches continue with `k`.
    fn cps_if(
        &mut self,
        args: &[SForm],
        k: &str,
        lp: Option<&str>,
        span: Span,
    ) -> Result<SForm, Diagnostic> {
        let at = At(span);
        let [test, then, rest @ ..] = args else {
            return Err(unsupported("if requer teste e ramo", span));
        };
        let nil = at.form(Form::Nil);
        let then = self.cps(then, k, lp)?;
        let otherwise = self.cps(rest.first().unwrap_or(&nil), k, lp)?;
        self.values(std::slice::from_ref(test), lp, &|v| {
            let mut items = vec![at.sym("if")];
            items.extend(v);
            items.extend([then.clone(), otherwise.clone()]);
            at.list(items)
        })
    }

    /// `(let [name value ...] body...)`.
    fn cps_let(
        &mut self,
        args: &[SForm],
        k: &str,
        lp: Option<&str>,
        span: Span,
    ) -> Result<SForm, Diagnostic> {
        let (pairs, body) = binding_vector(args, span)?;
        let body = self.cps_do(body, k, lp, span)?;
        self.cps_bindings(&pairs, lp, body)
    }

    /// Binds each `(name value)` pair in order around `body`.
    fn cps_bindings(
        &mut self,
        pairs: &[(SForm, SForm)],
        lp: Option<&str>,
        body: SForm,
    ) -> Result<SForm, Diagnostic> {
        let Some(((name, value), rest)) = pairs.split_first() else {
            return Ok(body);
        };
        let at = At(value.span);
        let rest = self.cps_bindings(rest, lp, body)?;
        if !self.needs(value, lp) {
            return Ok(at.bind(name.clone(), value.clone(), rest));
        }
        if !matches!(name.node.strip_meta(), Form::Symbol(_)) {
            return Err(unsupported(
                "<! ou >! num binding com padrão não é suportado em go",
                value.span,
            ));
        }
        let next = self.fresh("k");
        let inner = self.cps(value, &next, lp)?;
        Ok(at.bind(at.sym(&next), at.lambda(vec![name.clone()], rest), inner))
    }

    /// `(loop [name init ...] body...)` that parks: a local function `lp` whose
    /// body continues with `k`, called with the initial values.
    fn cps_loop(
        &mut self,
        args: &[SForm],
        k: &str,
        lp: Option<&str>,
        span: Span,
    ) -> Result<SForm, Diagnostic> {
        let at = At(span);
        let (pairs, body) = binding_vector(args, span)?;
        let name = self.fresh("loop");
        let body = self.cps_do(body, k, Some(&name), span)?;
        let params: Vec<SForm> = pairs.iter().map(|(p, _)| p.clone()).collect();
        let named = [
            at.sym(&name),
            at.form(Form::Vector(params.clone())),
            body.clone(),
        ];
        // A named `fn` that mentions its name (the `recur` thunks do) becomes the
        // self-reference cell of #308, since this pass runs after that expansion;
        // a loop without `recur` stays a plain function.
        let mut gensym = |prefix: &str| self.fresh(prefix);
        let function = clojure_expand::macros::named_fn::expand("fn", &named, span, &mut gensym)
            .unwrap_or_else(|| at.lambda(params.clone(), body));
        let mut call = vec![function];
        call.extend(params);
        self.cps_bindings(&pairs, lp, at.list(call))
    }

    /// `(recur args...)` in a rewritten loop: re-enters it through the queue.
    fn cps_recur(
        &mut self,
        args: &[SForm],
        lp: Option<&str>,
        span: Span,
    ) -> Result<SForm, Diagnostic> {
        let at = At(span);
        let Some(target) = lp else {
            return Err(unsupported("recur fora de loop dentro de go", span));
        };
        self.values(args, lp, &|v| {
            let mut call = vec![at.sym(target)];
            call.extend(v);
            let thunk = at.lambda(Vec::new(), at.list(call));
            at.list(vec![at.async_sym("__bounce"), thunk])
        })
    }
}

/// `(clojure.core.async/<target> operands... k)`.
fn park_call(at: &At, target: &str, operands: Vec<SForm>, k: &str) -> SForm {
    let mut call = vec![at.async_sym(target)];
    call.extend(operands);
    call.push(at.sym(k));
    at.list(call)
}

/// The `(name value)` binding pairs and the body forms of a `let` or `loop`.
type BindingForm<'a> = (Vec<(SForm, SForm)>, &'a [SForm]);

/// The `(name value)` pairs and body of `([bindings...] body...)`.
fn binding_vector(args: &[SForm], span: Span) -> Result<BindingForm<'_>, Diagnostic> {
    let Some((Form::Vector(bindings), body)) = args
        .split_first()
        .map(|(b, rest)| (b.node.strip_meta(), rest))
    else {
        return Err(unsupported("let/loop requer vetor de bindings", span));
    };
    if bindings.len() % 2 != 0 {
        return Err(unsupported("let/loop: bindings em pares", span));
    }
    let pairs = bindings
        .chunks_exact(2)
        .map(|pair| (pair[0].clone(), pair[1].clone()))
        .collect();
    Ok((pairs, body))
}
