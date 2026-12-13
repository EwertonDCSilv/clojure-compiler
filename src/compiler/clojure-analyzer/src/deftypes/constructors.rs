//! Dot-constructor rewriting for compiled deftypes (issues #433 and #823).
//!
//! Qualified names use the declared class. Short names use a namespace's
//! imports or local types. A host import stays available for interop lowering.

use super::Located;
use clojure_span::Spanned;
use clojure_syntax::{Form, Name, SForm};
use std::collections::HashMap;

/// Internal constructors indexed by declared classes and namespace-local names.
#[derive(Default)]
pub(super) struct ConstructorTable {
    classes: HashMap<String, Name>,
    local: HashMap<String, HashMap<String, Name>>,
}

impl ConstructorTable {
    /// Indexes each unqualified and fully qualified deftype constructor.
    pub(super) fn new(decls: &[Located<'_>]) -> Self {
        let mut table = Self::default();
        for Located { decl, .. } in decls {
            let target = Name::qualified(decl.ns.clone(), decl.constructor());
            table.classes.insert(decl.class.clone(), target.clone());
            table
                .local
                .entry(decl.ns.clone())
                .or_default()
                .insert(decl.name.clone(), target);
        }
        table
    }

    /// Binds constructor lookup to the imports and local types of a namespace.
    pub(super) fn scope<'a>(
        &'a self,
        namespace: &str,
        imports: &'a HashMap<String, String>,
    ) -> ConstructorScope<'a> {
        ConstructorScope {
            table: self,
            local: self.local.get(namespace),
            imports,
        }
    }
}

/// Rewrites constructor calls without crossing namespace resolution boundaries.
pub(super) struct ConstructorScope<'a> {
    table: &'a ConstructorTable,
    local: Option<&'a HashMap<String, Name>>,
    imports: &'a HashMap<String, String>,
}

impl ConstructorScope<'_> {
    /// Resolves a dot constructor while leaving unrelated host classes alone.
    fn resolve(&self, head: &Name) -> Option<&Name> {
        if head.ns.is_some() {
            return None;
        }
        let name = head.name.strip_suffix('.')?;
        if let Some(import) = self.imports.get(name) {
            return self.table.classes.get(import);
        }
        self.table
            .classes
            .get(name)
            .or_else(|| self.local?.get(name))
    }

    /// Rewrites source constructors in form, leaving quoted data intact.
    pub(super) fn rewrite(&self, form: &SForm) -> SForm {
        let node = match &form.node {
            Form::List(items) if is_quote(items) => return form.clone(),
            Form::List(items) => Form::List(self.rewrite_call(items)),
            Form::Vector(items) => Form::Vector(self.rewrite_all(items)),
            Form::Set(items) => Form::Set(self.rewrite_all(items)),
            Form::Map(pairs) => Form::Map(
                pairs
                    .iter()
                    .map(|(k, v)| (self.rewrite(k), self.rewrite(v)))
                    .collect(),
            ),
            Form::Meta { meta, form } => Form::Meta {
                meta: meta.clone(),
                form: Box::new(self.rewrite(form)),
            },
            other => other.clone(),
        };
        Spanned::new(node, form.span)
    }

    /// Rewrites operands and replaces the operator when it names a deftype.
    fn rewrite_call(&self, items: &[SForm]) -> Vec<SForm> {
        let mut out = self.rewrite_all(items);
        let Some(head) = items.first() else {
            return out;
        };
        if let Form::Symbol(name) = &head.node {
            if let Some(target) = self.resolve(name) {
                out[0] = Spanned::new(Form::Symbol(target.clone()), head.span);
            }
        }
        out
    }

    /// Rewrites the forms in a sequence.
    fn rewrite_all(&self, items: &[SForm]) -> Vec<SForm> {
        items.iter().map(|item| self.rewrite(item)).collect()
    }
}

/// Whether items are the contents of a quote form.
fn is_quote(items: &[SForm]) -> bool {
    matches!(items.first().map(|h| &h.node), Some(Form::Symbol(n))
        if crate::core_names::names_form(n, "quote"))
}
