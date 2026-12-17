//! Rewrite deftype shorthand with hints from the surrounding lexical bindings.
//!
//! This pass runs after macro expansion and sees simple binding names in valid
//! let, loop, and function forms. A binding without a tag hides any outer tag.

use super::{fields, interop::DeftypeScope};
use crate::core_names::names_form;
use clojure_span::Spanned;
use clojure_syntax::{Form, Name, SForm};

/// Rewrites constructors and tagged field accesses in a single expanded form.
pub(super) fn rewrite(scope: &DeftypeScope<'_>, form: &SForm) -> SForm {
    Rewriter {
        scope,
        locals: Vec::new(),
    }
    .form(form)
}

/// Traversal state for a namespace, with the last entry winning on shadowing.
struct Rewriter<'scope, 'form> {
    scope: &'scope DeftypeScope<'scope>,
    locals: Vec<(&'form Name, Option<&'form str>)>,
}

impl<'form> Rewriter<'_, 'form> {
    /// Records the symbol and tag of a simple binder in expanded input.
    fn bind(&mut self, binding: &'form SForm) {
        if let Form::Symbol(name) = binding.node.strip_meta() {
            self.locals.push((name, fields::tag(binding)));
        }
    }

    /// Prefer a tag at the use site, then inspect the nearest lexical binder.
    fn receiver_tag(&self, receiver: &'form SForm) -> Option<&'form str> {
        if let Some(tag) = fields::tag(receiver) {
            return Some(tag);
        }
        let Form::Symbol(name) = receiver.node.strip_meta() else {
            return None;
        };
        self.locals
            .iter()
            .rev()
            .find(|(local, _)| *local == name)
            .and_then(|(_, tag)| *tag)
    }

    /// Rewrites executable forms and metadata wrappers, excluding quoted data.
    fn form(&mut self, form: &'form SForm) -> SForm {
        let node = match &form.node {
            Form::List(items) => Form::List(self.call(form, items)),
            Form::Vector(items) => Form::Vector(self.forms(items)),
            Form::Set(items) => Form::Set(self.forms(items)),
            Form::Map(pairs) => Form::Map(
                pairs
                    .iter()
                    .map(|(k, v)| (self.form(k), self.form(v)))
                    .collect(),
            ),
            Form::Meta { meta, form } => Form::Meta {
                meta: meta.clone(),
                form: Box::new(self.form(form)),
            },
            other => other.clone(),
        };
        Spanned::new(node, form.span)
    }

    /// Rewrites a sequence of operands from left to right.
    fn forms(&mut self, items: &'form [SForm]) -> Vec<SForm> {
        items.iter().map(|form| self.form(form)).collect()
    }

    /// Handles lexical forms before rewriting shorthand in ordinary calls.
    fn call(&mut self, form: &'form SForm, items: &'form [SForm]) -> Vec<SForm> {
        let Some(Form::Symbol(name)) = items.first().map(|head| head.node.strip_meta()) else {
            return self.forms(items);
        };
        if names_form(name, "quote") {
            return items.to_vec();
        }
        if let Some(out) = self.lexical_call(form, name, items) {
            return out;
        }
        if let Some(out) = self.field_call(items) {
            return out;
        }
        let mut out = self.forms(items);
        if let Form::Symbol(head) = &items[0].node {
            if let Some(target) = self.scope.resolve(head) {
                out[0] = Spanned::new(Form::Symbol(target.clone()), items[0].span);
            } else if let Some(target) = self.new_target(head, items) {
                out.remove(0);
                out[0] = Spanned::new(Form::Symbol(target.clone()), items[1].span);
            }
        }
        out
    }

    /// The constructor of `(new Type args)`, `items`, when `head` is the
    /// special form `new` (not a local) and `Type` names a deftype (#975).
    fn new_target(&self, head: &Name, items: &[SForm]) -> Option<&Name> {
        let is_local = |name: &Name| self.locals.iter().any(|(local, _)| *local == name);
        if head.ns.is_some() || head.name != "new" || is_local(head) {
            return None;
        }
        match items.get(1)?.node.strip_meta() {
            Form::Symbol(class) => self.scope.resolve_new(class),
            _ => None,
        }
    }

    /// Selects the field layout through an explicit or lexical receiver hint.
    fn field_call(&mut self, items: &'form [SForm]) -> Option<Vec<SForm>> {
        let access = fields::projection(items)?;
        let tag = self.receiver_tag(access.receiver)?;
        let layout = self.scope.layout(tag)?;
        layout.project(access.field, || self.form(access.receiver), access.span)
    }

    /// Visits forms that introduce or shadow locals in the expanded program.
    fn lexical_call(
        &mut self,
        form: &'form SForm,
        name: &Name,
        items: &'form [SForm],
    ) -> Option<Vec<SForm>> {
        if let Some((_, _, methods)) = crate::lexical_defn::defn_parts(form) {
            let first = methods.first()?;
            let start = items.iter().position(|item| std::ptr::eq(item, first))?;
            return self.function(items, start, start + methods.len());
        }
        if names_form(name, "fn") || names_form(name, "fn*") {
            let named = matches!(items.get(1)?.node.strip_meta(), Form::Symbol(_));
            let depth = self.locals.len();
            if named {
                self.bind(&items[1]);
            }
            let out = self.function(items, if named { 2 } else { 1 }, items.len());
            self.locals.truncate(depth);
            return out;
        }
        if ["let", "let*", "loop", "loop*"]
            .iter()
            .any(|op| names_form(name, op))
        {
            return self.binding_body(items);
        }
        if names_form(name, "catch") {
            return self.catch_body(items);
        }
        None
    }

    /// Rewrites each function arity independently, preserving declaration data.
    fn function(&mut self, items: &'form [SForm], start: usize, end: usize) -> Option<Vec<SForm>> {
        let methods = items.get(start..end)?;
        let mut out = items[..start].to_vec();
        if let Some(method) = self.method(methods) {
            out.extend(method);
        } else {
            for clause in methods {
                let Form::List(parts) = clause.node.strip_meta() else {
                    return None;
                };
                out.push(Spanned::new(Form::List(self.method(parts)?), clause.span));
            }
        }
        out.extend_from_slice(&items[end..]);
        Some(out)
    }

    /// Adds one method's parameters only while visiting its body.
    fn method(&mut self, items: &'form [SForm]) -> Option<Vec<SForm>> {
        let [params, body @ ..] = items else {
            return None;
        };
        let Form::Vector(binders) = params.node.strip_meta() else {
            return None;
        };
        let depth = self.locals.len();
        for binder in binders {
            self.bind(binder);
        }
        let mut out = vec![params.clone()];
        out.extend(self.forms(body));
        self.locals.truncate(depth);
        Some(out)
    }

    /// Rewrites each binding value before its name is in scope.
    fn binding_body(&mut self, items: &'form [SForm]) -> Option<Vec<SForm>> {
        let [head, bindings, body @ ..] = items else {
            return None;
        };
        let Form::Vector(pairs) = bindings.node.strip_meta() else {
            return None;
        };
        if pairs.len() % 2 != 0 {
            return None;
        }
        let depth = self.locals.len();
        let mut values = Vec::with_capacity(pairs.len());
        for pair in pairs.chunks_exact(2) {
            values.extend([pair[0].clone(), self.form(&pair[1])]);
            self.bind(&pair[0]);
        }
        let mut out = vec![
            head.clone(),
            Spanned::new(Form::Vector(values), bindings.span),
        ];
        out.extend(self.forms(body));
        self.locals.truncate(depth);
        Some(out)
    }

    /// Clears an outer tag for the catch binding while rewriting its body.
    fn catch_body(&mut self, items: &'form [SForm]) -> Option<Vec<SForm>> {
        let [head, class, binding, body @ ..] = items else {
            return None;
        };
        let depth = self.locals.len();
        self.bind(binding);
        let mut out = vec![head.clone(), class.clone(), binding.clone()];
        out.extend(self.forms(body));
        self.locals.truncate(depth);
        Some(out)
    }
}
