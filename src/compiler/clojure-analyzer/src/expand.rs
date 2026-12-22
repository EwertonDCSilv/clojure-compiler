//! Deterministic core-macro expansion for the compiled pipeline.
//!
//! AOT compilation does not execute a general macro interpreter. This module
//! expands the supported `clojure.core` macros (`when`, `when-not`, `if-not`,
//! `cond`, `and`, `or`, `->`, `->>`, and `doto`) into forms handled directly by
//! semantic analysis. Top-level `extend-protocol` becomes ordered `extend-type`
//! declarations, and so does `extend` with literal method maps
//! ([`crate::extend_maps`], #905). `let`, `loop`, `fn`, `defn`, and `defn-` with vector or map binding
//! patterns are rewritten by [`crate::destructure`]; without patterns they remain
//! intact. Condition maps of `fn`/`defn`/`defn-` are rewritten first by
//! [`crate::fn_conditions`]. `proxy` of a ThreadLocal is rewritten by
//! [`crate::proxy`] (#899), and `time`, `memfn`, `locking` and `with-redefs` by
//! [`crate::host_macros`] (#999). Other special forms are kept, and quoted data
//! is never traversed.
//!
//! Core-macro expansion mirrors the bootstrap interpreter without creating a
//! dependency on it; destructuring is implemented only for the compiled pipeline.
//! Generated symbols use a deterministic per-call counter.

use crate::core_names::{builtin_name, core_symbol, names_form};
use crate::destructure;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, SForm};

/// Recursively expands supported macros in all top-level forms.
///
/// Source spans are preserved or inherited from the enclosing macro call.
/// Malformed macro forms remain unexpanded so semantic analysis can issue the
/// appropriate source diagnostic.
pub fn expand_all(forms: &[SForm]) -> Vec<SForm> {
    let mut ex = Expander { g: 0 };
    let arities = crate::extend_maps::protocol_arities(forms);
    let mut extensions = 0;
    let extended: Vec<SForm> = forms
        .iter()
        .flat_map(|form| {
            crate::extend_maps::expand(form, &arities, &mut extensions)
                .unwrap_or_else(|| vec![form.clone()])
        })
        .collect();
    extended
        .iter()
        .flat_map(|form| expand_protocol(form).unwrap_or_else(|| vec![form.clone()]))
        .map(|form| ex.expand(form))
        .collect()
}

/// Desugars a top-level protocol extension without crossing expression boundaries.
///
/// Targets and method forms retain their original spans. Validate every target
/// before returning any declarations so malformed tails cannot be discarded.
/// A method is `(name [params] body...)` or, with several arities (#364),
/// `(name ([params] body...) ...)`; parameters are simple symbols without `&`.
fn expand_protocol(form: &SForm) -> Option<Vec<SForm>> {
    let Form::List(items) = &form.node else {
        return None;
    };
    if !matches!(items.first()?.node.strip_meta(), Form::Symbol(n) if names_form(n, "extend-protocol"))
    {
        return None;
    }
    let protocol = items.get(1)?;
    if !matches!(protocol.node.strip_meta(), Form::Symbol(_)) {
        return None;
    }
    let mut output = Vec::new();
    let mut index = 2;
    while let Some(target) = items.get(index) {
        if !matches!(target.node.strip_meta(), Form::Nil | Form::Symbol(_)) {
            return None;
        }
        let mut declaration = vec![
            Spanned::new(Form::sym("extend-type"), form.span),
            target.clone(),
            protocol.clone(),
        ];
        index += 1;
        while let Some(method) = items.get(index) {
            let Form::List(parts) = method.node.strip_meta() else {
                break;
            };
            if !matches!(parts.first()?.node.strip_meta(), Form::Symbol(n) if n.ns.is_none()) {
                return None;
            }
            if !method_arities_ok(&parts[1..]) {
                return None;
            }
            declaration.push(method.clone());
            index += 1;
        }
        output.push(Spanned::new(Form::List(declaration), form.span));
    }
    Some(output)
}

/// Whether `params` is a vector of simple, non-`&` symbols.
fn simple_params(params: &SForm) -> bool {
    let Form::Vector(params) = params.node.strip_meta() else {
        return false;
    };
    params
        .iter()
        .all(|p| matches!(p.node.strip_meta(), Form::Symbol(n) if n.ns.is_none() && n.name != "&"))
}

/// Whether the forms after a protocol method name are `[params] body...` or one
/// or more `([params] body...)` arities, each with simple parameters.
fn method_arities_ok(forms: &[SForm]) -> bool {
    let Some(first) = forms.first() else {
        return false;
    };
    if matches!(first.node.strip_meta(), Form::Vector(_)) {
        return simple_params(first);
    }
    forms.iter().all(|arity| match arity.node.strip_meta() {
        Form::List(parts) => parts.first().is_some_and(simple_params),
        _ => false,
    })
}

/// Core-macro expander; `g` numbers its generated symbols.
struct Expander {
    g: u64,
}

impl Expander {
    /// Fresh `__cljn_<prefix>_<n>` symbol name.
    fn gensym(&mut self, prefix: &str) -> String {
        self.g += 1;
        format!("__cljn_{prefix}_{}", self.g)
    }

    /// Expands `f` and its subforms until no supported macro remains; quoted forms
    /// are left intact.
    fn expand(&mut self, f: SForm) -> SForm {
        match &f.node {
            Form::List(items) if !items.is_empty() => {
                if let Form::Symbol(n) = items[0].node.strip_meta() {
                    // `clojure.core/when` (syntax-quote output) expands like `when`.
                    if let Some(name) = builtin_name(n) {
                        if name == "quote" {
                            return f; // Quoted data is an expansion boundary.
                        }
                        let args = items[1..].to_vec();
                        if let Some(expanded) = self.try_expand(name, &args, f.span) {
                            return self.expand(expanded); // Reach a fixed point.
                        }
                    }
                }
                let span = f.span;
                let new_items = items.iter().cloned().map(|it| self.expand(it)).collect();
                Spanned::new(Form::List(new_items), span)
            }
            Form::Vector(items) => {
                let span = f.span;
                let v = items.iter().cloned().map(|it| self.expand(it)).collect();
                Spanned::new(Form::Vector(v), span)
            }
            Form::Set(items) => {
                let span = f.span;
                let v = items.iter().cloned().map(|it| self.expand(it)).collect();
                Spanned::new(Form::Set(v), span)
            }
            Form::Map(pairs) => {
                let span = f.span;
                let v = pairs
                    .iter()
                    .cloned()
                    .map(|(k, val)| (self.expand(k), self.expand(val)))
                    .collect();
                Spanned::new(Form::Map(v), span)
            }
            Form::Meta { meta, form } => {
                let span = f.span;
                let form = Box::new(self.expand((**form).clone()));
                Spanned::new(
                    Form::Meta {
                        meta: meta.clone(),
                        form,
                    },
                    span,
                )
            }
            _ => f,
        }
    }

    /// Performs one supported macro rewrite, or returns `None`.
    fn try_expand(&mut self, name: &str, args: &[SForm], span: Span) -> Option<SForm> {
        let sym = |s: &str| Spanned::new(Form::sym(s), span);
        let list = |v: Vec<SForm>| Spanned::new(Form::List(v), span);
        let nilf = || Spanned::new(Form::Nil, span);

        // Malformed patterns stay unexpanded; the analyzer reports them through
        // the same grammar in `destructure`, so the error is not lost here.
        let mut gensym = |prefix: &str| self.gensym(prefix);
        if let Some(expanded) = crate::conditional::expand(name, args, span, &mut gensym) {
            return Some(expanded);
        }
        if let Some(expanded) = crate::comprehension::expand(name, args, span, &mut gensym) {
            return Some(expanded);
        }
        if let Some(expanded) = crate::fn_conditions::expand(name, args, span) {
            return Some(expanded);
        }
        if let Some(expanded) = crate::named_fn::expand(name, args, span, &mut gensym) {
            return Some(expanded);
        }
        if let Some(expanded) = crate::case_star::expand(name, args, span) {
            return Some(expanded);
        }
        if let Some(expanded) = crate::letfn::expand(name, args, span, &mut gensym) {
            return Some(expanded);
        }
        if let Some(expanded) = crate::reify::expand(name, args, span, &mut gensym) {
            return Some(expanded);
        }
        if let Some(expanded) = crate::loops::expand(name, args, span, &mut gensym) {
            return Some(expanded);
        }
        if let Some(expanded) = crate::host_macros::expand(name, args, span, &mut gensym) {
            return Some(expanded);
        }
        if let Some(expanded) = crate::var_objects::expand(name, args, span) {
            return Some(expanded);
        }
        if let Some(expanded) = crate::proxy::expand(name, args, span) {
            return Some(expanded);
        }
        let destructured = match name {
            "let" => destructure::expand_let(args, span, &mut gensym),
            "loop" => destructure::expand_loop(args, span, &mut gensym),
            "fn" | "defn" | "defn-" => destructure::expand_fn(name, args, span, &mut gensym),
            _ => Ok(None),
        };
        if let Ok(Some(expanded)) = destructured {
            return Some(expanded);
        }
        match name {
            "when" => {
                let test = args.first()?.clone();
                let mut body = vec![sym("do")];
                body.extend(args[1..].iter().cloned());
                Some(list(vec![sym("if"), test, list(body)]))
            }
            "when-not" => {
                let test = args.first()?.clone();
                let mut body = vec![sym("do")];
                body.extend(args[1..].iter().cloned());
                Some(list(vec![sym("if"), test, nilf(), list(body)]))
            }
            "if-not" => {
                let test = args.first()?.clone();
                let then = args.get(1)?.clone();
                let els = args.get(2).cloned().unwrap_or_else(nilf);
                Some(list(vec![sym("if"), test, els, then]))
            }
            "cond" => {
                if args.len() & 1 != 0 {
                    return None; // Let semantic analysis report malformed cond.
                }
                let mut result = nilf();
                for pair in args.chunks_exact(2).rev() {
                    let test = pair[0].clone();
                    let expr = pair[1].clone();
                    let is_else = matches!(&test.node, Form::Keyword(n) if n.ns.is_none() && n.name == "else");
                    result = if is_else {
                        expr
                    } else {
                        list(vec![sym("if"), test, expr, result])
                    };
                }
                Some(result)
            }
            "and" => match args.len() {
                0 => Some(Spanned::new(Form::Bool(true), span)),
                1 => Some(args[0].clone()),
                _ => {
                    let g = self.gensym("and");
                    let gsym = Spanned::new(Form::sym(&g), span);
                    let mut rest = vec![core_symbol("and", span)];
                    rest.extend(args[1..].iter().cloned());
                    let binding =
                        Spanned::new(Form::Vector(vec![gsym.clone(), args[0].clone()]), span);
                    Some(list(vec![
                        sym("let*"),
                        binding,
                        list(vec![sym("if"), gsym.clone(), list(rest), gsym]),
                    ]))
                }
            },
            "or" => match args.len() {
                0 => Some(nilf()),
                1 => Some(args[0].clone()),
                _ => {
                    let g = self.gensym("or");
                    let gsym = Spanned::new(Form::sym(&g), span);
                    let mut rest = vec![core_symbol("or", span)];
                    rest.extend(args[1..].iter().cloned());
                    let binding =
                        Spanned::new(Form::Vector(vec![gsym.clone(), args[0].clone()]), span);
                    Some(list(vec![
                        sym("let*"),
                        binding,
                        list(vec![sym("if"), gsym.clone(), gsym, list(rest)]),
                    ]))
                }
            },
            "->" => {
                let mut expr = args.first()?.clone();
                for step in &args[1..] {
                    expr = thread_into(step, expr, true, span);
                }
                Some(expr)
            }
            "->>" => {
                let mut expr = args.first()?.clone();
                for step in &args[1..] {
                    expr = thread_into(step, expr, false, span);
                }
                Some(expr)
            }
            // The `dissoc` primitive removes one key (issue #274): `(dissoc m)` is
            // `m`, and several keys nest, `(dissoc (dissoc m k1) k2)`.
            "dissoc" if args.len() == 1 => Some(args[0].clone()),
            "dissoc" if args.len() > 2 => {
                let mut form = list(vec![
                    core_symbol("dissoc", span),
                    args[0].clone(),
                    args[1].clone(),
                ]);
                for key in &args[2..] {
                    form = list(vec![core_symbol("dissoc", span), form, key.clone()]);
                }
                Some(form)
            }
            "doto" => {
                let obj = args.first()?.clone();
                let g = self.gensym("doto");
                let gsym = Spanned::new(Form::sym(&g), span);
                let binding = Spanned::new(Form::Vector(vec![gsym.clone(), obj]), span);
                let mut body = vec![sym("let*"), binding];
                for step in &args[1..] {
                    body.push(thread_into(step, gsym.clone(), true, span));
                }
                body.push(gsym.clone());
                Some(list(body))
            }
            _ => None,
        }
    }
}

/// Inserts `expr` first for `->` or last for `->>` in one threading step.
pub(crate) fn thread_into(step: &SForm, expr: SForm, first: bool, span: Span) -> SForm {
    match step.node.strip_meta() {
        Form::List(items) if !items.is_empty() => {
            let head = items[0].clone();
            let mut v = vec![head];
            if first {
                v.push(expr);
                v.extend(items[1..].iter().cloned());
            } else {
                v.extend(items[1..].iter().cloned());
                v.push(expr);
            }
            Spanned::new(Form::List(v), span)
        }
        _ => Spanned::new(Form::List(vec![step.clone(), expr]), span),
    }
}

#[cfg(test)]
#[path = "../tests/unit/expand/mod.rs"]
mod tests;
