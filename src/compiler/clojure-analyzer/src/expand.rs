//! Deterministic core-macro expansion for the compiled pipeline.
//!
//! AOT compilation does not execute a general macro interpreter. This module
//! expands the supported `clojure.core` macros into forms handled directly by
//! semantic analysis. The conditional, threading and loop macros come from the
//! shared expanders in [`clojure_expand::macros`] (#1148); the others are still
//! rewritten by analyzer modules. Top-level `extend-protocol` becomes ordered `extend-type`
//! declarations, and so does `extend` with literal method maps
//! ([`crate::extend_maps`], #905). `let`, `loop`, `fn`, `defn`, `defn-`, `defmethod`, and
//! the inline methods of records, types, extensions and (through the shared `reify` expander) `reify` with vector or map binding
//! patterns are rewritten by [`clojure_expand::destructure`] (#1350); without patterns they
//! remain intact. Condition maps of `fn`/`defn`/`defn-` are rewritten first by
//! [`clojure_expand::macros::fn_conditions`]; after the patterns, the `^long`/`^double`
//! hints of their methods become explicit coercions ([`clojure_expand::prim_hints`], #1530). `proxy` of a ThreadLocal is rewritten by
//! [`clojure_expand::macros::proxy`] (#899), and `time`, `memfn`, `locking` and `with-redefs` by
//! [`clojure_expand::macros::host_macros`] (#999). Other special forms are kept, and quoted data
//! is never traversed.
//!
//! A head expands only when it still names the core macro: a local, a
//! parameter, a field or the namespace's exclusion, rename or definition
//! shadows it, as on the JVM ([`scoped`], ADR-0029, #1147).
//!
//! Core-macro expansion mirrors the bootstrap interpreter without creating a
//! dependency on it; destructuring is implemented only for the compiled pipeline.
//! Generated symbols use a deterministic per-call counter.

use clojure_expand::destructure;
use clojure_expand::{names_form, LexicalScope, NsEnv};
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, SForm};

mod scoped;

/// Recursively expands supported macros in all top-level forms.
///
/// Source spans are preserved or inherited from the enclosing macro call.
/// Malformed macro forms remain unexpanded so semantic analysis can issue the
/// appropriate source diagnostic.
pub fn expand_all(forms: &[SForm]) -> Vec<SForm> {
    let mut ex = Expander {
        g: 0,
        ns: NsEnv::default(),
        ns_name: String::from("user"),
    };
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
        .map(|form| ex.expand_top_level(form))
        .collect()
}

/// Desugars a top-level protocol extension without crossing expression boundaries.
///
/// Targets and method forms retain their original spans. A target is `nil`, a
/// type name or, in target position, a call that computes it (#1355). Validate every method
/// before returning any declarations so malformed tails cannot be discarded.
/// A method is `(name [params] body...)` or, with several arities (#364),
/// `(name ([params] body...) ...)`; parameters are symbols without `&` or
/// binding patterns, which each `extend-type` then rewrites (#1350).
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
    // As the JVM's `parse-impls`, the form after a target's methods is the
    // next target, which may be a call that computes it (`(class x)`, #1355).
    while let Some(target) = items.get(index) {
        if !matches!(
            target.node.strip_meta(),
            Form::Nil | Form::Symbol(_) | Form::List(_)
        ) {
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
            if !method_arities_ok(parts.get(1..)?) {
                return None;
            }
            declaration.push(unqualified_method(parts, method.span)?);
            index += 1;
        }
        output.push(Spanned::new(Form::List(declaration), form.span));
    }
    Some(output)
}

/// Method `(name tail...)` with `name` unqualified: the JVM keys a method by
/// its name alone, so a syntax-quoted macro may write `ns/m` (#1355). `None`
/// when the head is no symbol.
fn unqualified_method(parts: &[SForm], span: clojure_span::Span) -> Option<SForm> {
    let (head, tail) = parts.split_first()?;
    let Form::Symbol(name) = head.node.strip_meta() else {
        return None;
    };
    let head = Spanned::new(
        Form::Symbol(clojure_syntax::Name::simple(name.name.clone())),
        head.span,
    );
    let items = std::iter::once(head).chain(tail.iter().cloned()).collect();
    Some(Spanned::new(Form::List(items), span))
}

/// Whether `params` is a vector of unqualified non-`&` symbols or patterns.
fn method_params_ok(params: &SForm) -> bool {
    let Form::Vector(params) = params.node.strip_meta() else {
        return false;
    };
    params.iter().all(|p| match p.node.strip_meta() {
        Form::Symbol(n) => n.ns.is_none() && n.name != "&",
        Form::Vector(_) | Form::Map(_) => true,
        _ => false,
    })
}

/// Whether the forms after a protocol method name are `[params] body...` or one
/// or more `([params] body...)` arities, each with simple parameters.
fn method_arities_ok(forms: &[SForm]) -> bool {
    let Some(first) = forms.first() else {
        return false;
    };
    if matches!(first.node.strip_meta(), Form::Vector(_)) {
        return method_params_ok(first);
    }
    forms.iter().all(|arity| match arity.node.strip_meta() {
        Form::List(parts) => parts.first().is_some_and(method_params_ok),
        _ => false,
    })
}

/// Core-macro expander; `g` numbers its generated symbols.
struct Expander {
    g: u64,
    /// The core mappings of the namespace being expanded ([`scoped`]).
    ns: NsEnv,
    /// The name of that namespace.
    ns_name: String,
}

impl Expander {
    /// Fresh `__cljn_<prefix>_<n>` symbol name, without the trailing
    /// underscores of a JVM gensym prefix.
    fn gensym(&mut self, prefix: &str) -> String {
        self.g += 1;
        // A JVM gensym prefix such as `G__` ends in underscores (#1232).
        format!("__cljn_{}_{}", prefix.trim_end_matches('_'), self.g)
    }

    /// Expands `f` and its subforms until no supported macro remains; quoted forms
    /// are left intact.
    fn expand(&mut self, f: SForm, scope: &mut LexicalScope) -> SForm {
        match &f.node {
            Form::List(items) if !items.is_empty() => self.expand_list(f, scope),
            Form::Vector(items) => {
                let span = f.span;
                let v = items
                    .iter()
                    .cloned()
                    .map(|it| self.expand(it, scope))
                    .collect();
                Spanned::new(Form::Vector(v), span)
            }
            Form::Set(items) => {
                let span = f.span;
                let v = items
                    .iter()
                    .cloned()
                    .map(|it| self.expand(it, scope))
                    .collect();
                Spanned::new(Form::Set(v), span)
            }
            Form::Map(pairs) => {
                let span = f.span;
                let v = pairs
                    .iter()
                    .cloned()
                    .map(|(k, val)| (self.expand(k, scope), self.expand(val, scope)))
                    .collect();
                Spanned::new(Form::Map(v), span)
            }
            Form::Meta { meta, form } => {
                let span = f.span;
                let form = Box::new(self.expand((**form).clone(), scope));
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
        // Malformed patterns stay unexpanded; the analyzer reports them through
        // the same grammar in `destructure`, so the error is not lost here.
        let mut gensym = |prefix: &str| self.gensym(prefix);
        if let Some(steps) = crate::runtime_macroexpand::Steps::of(name) {
            return crate::runtime_macroexpand::fold(steps, args, span, &mut gensym);
        }
        if let Some(expanded) = clojure_expand::macros::expand(name, args, span, &mut gensym) {
            return Some(expanded);
        }
        if let Some(expanded) = crate::var_objects::expand(name, args, span) {
            return Some(expanded);
        }
        if name == "extend-type" {
            if let Some(expanded) = crate::computed_extend::expand_extend_type(args, span) {
                return Some(expanded);
            }
        }
        let destructured = match name {
            "let" => destructure::expand_let(args, span, &mut gensym),
            "loop" => destructure::expand_loop(args, span, &mut gensym),
            "fn" | "defn" | "defn-" => {
                clojure_expand::prim_hints::expand_methods(name, args, span, &mut gensym)
            }
            "defmethod" => destructure::expand_defmethod(args, span, &mut gensym),
            "defrecord" | "deftype" | "extend-type" | "extend-protocol" => {
                destructure::expand_inline_methods(name, args, span, &mut gensym)
            }
            _ => Ok(None),
        };
        destructured.ok().flatten()
    }
}

#[cfg(test)]
#[path = "../tests/unit/expand/mod.rs"]
mod tests;
