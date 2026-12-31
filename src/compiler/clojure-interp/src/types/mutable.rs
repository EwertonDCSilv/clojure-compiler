//! Mutable `deftype` fields in the build-time interpreter (#1306).
//!
//! A field marked `^:unsynchronized-mutable` or `^:volatile-mutable` is not
//! bound as a `let` local in the inline methods, as an immutable one is
//! ([`super::forms`]): [`rewrite_body`] reads it from the instance's slot at
//! each use and turns `(set! field v)` into a slot write, so a read after a
//! `set!` sees the new value, as on the JVM:
//!
//! ```text
//! pos           => (__type-field this {"ns.T" 1} :pos)
//! (set! pos v)  => (__type-field-set! this {"ns.T" 1} :pos v)
//! ```
//!
//! A parameter or a local that the core binding forms (`let`, `loop`, `fn`,
//! `letfn`, `catch`, ...) bind under the field's name shadows it. A `fn` or
//! `letfn` keeps the value each field had when it was made, as a JVM closure
//! does (#1387): it is wrapped in a `let` of the fields. The receiver is the
//! method's hidden first parameter ([`super::forms`]). Limits: a local that
//! another macro binds, such as `doseq`, does not shadow a field, and a
//! closure that a macro such as `lazy-seq` makes reads the field live.

use super::forms::field_read;
use clojure_expand::{binder, pattern_names, rewrite_operands, LexicalScope, LexicalView};
use clojure_expand::{names_form, ScopedRewrite};
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// Whether field form `field` carries `:unsynchronized-mutable` or
/// `:volatile-mutable` metadata.
pub(super) fn is_mutable(field: &SForm) -> bool {
    let Form::Meta { meta, form } = &field.node else {
        return false;
    };
    let marked = match &meta.node {
        Form::Map(pairs) => pairs.iter().any(|(key, value)| {
            matches!(&key.node, Form::Keyword(k) if k.ns.is_none()
                && matches!(k.name.as_str(), "unsynchronized-mutable" | "volatile-mutable"))
                && !matches!(value.node, Form::Bool(false) | Form::Nil)
        }),
        _ => false,
    };
    marked || is_mutable(form)
}

/// The mutable fields of one type, as one method body sees them.
pub(super) struct MutableFields<'m> {
    /// The receiver, the method's first parameter.
    pub(super) this: &'m SForm,
    /// The type's class.
    pub(super) class: &'m str,
    /// Each mutable field with its slot index.
    pub(super) fields: Vec<(&'m str, usize)>,
    /// The span of the type definition.
    pub(super) span: Span,
}

/// `body`, the forms of a method with parameter vector `params`, with the
/// mutable fields of `cells` read and written through the instance.
pub(super) fn rewrite_body(
    cells: &mut MutableFields<'_>,
    params: &SForm,
    body: &[SForm],
) -> Vec<SForm> {
    if cells.fields.is_empty() {
        return body.to_vec();
    }
    let mut scope = LexicalScope::default();
    if let Form::Vector(params) = params.node.strip_meta() {
        for name in params.iter().flat_map(pattern_names) {
            scope.bind(name);
        }
    }
    body.iter()
        .map(|form| cells.rewrite(form.clone(), &mut scope))
        .collect()
}

impl MutableFields<'_> {
    /// The slot index of mutable field `name` when no local shadows it.
    fn index(&self, name: &Name, scope: &LexicalScope) -> Option<usize> {
        if name.ns.is_some() || scope.is_local(&name.name) {
            return None;
        }
        self.fields
            .iter()
            .find(|(field, _)| *field == name.name)
            .map(|&(_, index)| index)
    }

    /// The read of the field at `index` named `field`.
    fn read(&self, field: &str, index: usize) -> SForm {
        let classes = [(self.class.to_owned(), index)];
        field_read(self.this.clone(), &classes, field, self.span)
    }

    /// `(set! field value)` as the slot write of the field at `index`.
    fn write(&self, field: &str, index: usize, value: SForm) -> SForm {
        let Form::List(mut items) = self.read(field, index).node else {
            return value;
        };
        items[0] = Spanned::new(Form::Symbol(Name::simple("__type-field-set!")), self.span);
        items.push(value);
        Spanned::new(Form::List(items), self.span)
    }

    /// The list `items` of `form` rewritten under `scope`.
    fn rewrite_list(&mut self, form: SForm, items: Vec<SForm>, scope: &mut LexicalScope) -> SForm {
        let span = form.span;
        let head = match items.first().map(|f| f.node.strip_meta()) {
            Some(Form::Symbol(name)) if !scope.is_local(&name.name) => Some(name.clone()),
            _ => None,
        };
        if head.as_ref().is_some_and(|h| names_form(h, "quote")) {
            return form;
        }
        if head
            .as_ref()
            .is_some_and(|h| CLOSURES.iter().any(|c| names_form(h, c)))
        {
            return self.snapshot(form, scope);
        }
        if let (
            Some(head),
            [_, Spanned {
                node: Form::Symbol(field),
                ..
            }, value],
        ) = (&head, items.as_slice())
        {
            if let Some(index) = names_form(head, "set!")
                .then(|| self.index(field, scope))
                .flatten()
            {
                let value = self.rewrite(value.clone(), scope);
                return self.write(&field.name, index, value);
            }
        }
        let binder = head.as_ref().and_then(|h| binder(&h.name));
        let mut items = items.into_iter();
        let first = items.next().map(|f| self.rewrite(f, scope));
        let operands = rewrite_operands(binder, items.collect(), scope, self);
        Spanned::new(
            Form::List(first.into_iter().chain(operands).collect()),
            span,
        )
    }
}

impl ScopedRewrite for MutableFields<'_> {
    fn rewrite(&mut self, form: SForm, scope: &mut LexicalScope) -> SForm {
        let span = form.span;
        let node = match form.node {
            Form::Symbol(ref name) => match self.index(name, scope) {
                Some(index) => return self.read(&name.name, index),
                None => return form,
            },
            Form::List(ref items) => {
                let items = items.clone();
                return self.rewrite_list(form, items, scope);
            }
            Form::Vector(items) => Form::Vector(self.each(items, scope)),
            Form::Set(items) => Form::Set(self.each(items, scope)),
            Form::Map(pairs) => Form::Map(
                pairs
                    .into_iter()
                    .map(|(k, v)| (self.rewrite(k, scope), self.rewrite(v, scope)))
                    .collect(),
            ),
            Form::Meta { meta, form } => Form::Meta {
                meta,
                form: Box::new(self.rewrite(*form, scope)),
            },
            other => other,
        };
        Spanned::new(node, span)
    }
}

/// The core forms that make a closure, which sees the fields' values.
const CLOSURES: [&str; 3] = ["fn", "fn*", "letfn"];

impl MutableFields<'_> {
    /// Closure form `form` under a `let` that binds each mutable field no
    /// local shadows to its current value, so the closure keeps that value;
    /// `form` itself is unchanged, its field names now naming the locals.
    fn snapshot(&self, form: SForm, scope: &LexicalScope) -> SForm {
        let bindings: Vec<SForm> = self
            .fields
            .iter()
            .filter(|(field, _)| !scope.is_local(field))
            .flat_map(|&(field, index)| {
                let name = Spanned::new(Form::Symbol(Name::simple(field)), self.span);
                [name, self.read(field, index)]
            })
            .collect();
        if bindings.is_empty() {
            return form;
        }
        let span = form.span;
        let binding_vector = Spanned::new(Form::Vector(bindings), span);
        let let_head = clojure_expand::core_symbol("let", span);
        Spanned::new(Form::List(vec![let_head, binding_vector, form]), span)
    }

    /// Each of `items` rewritten under `scope`.
    fn each(&mut self, items: Vec<SForm>, scope: &mut LexicalScope) -> Vec<SForm> {
        items.into_iter().map(|f| self.rewrite(f, scope)).collect()
    }
}
