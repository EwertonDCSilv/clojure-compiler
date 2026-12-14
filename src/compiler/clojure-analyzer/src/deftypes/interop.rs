//! Constructor and field shorthand rewriting for compiled deftypes.
//!
//! Qualified names use the declared class. Short names use a namespace's
//! imports or local types. A host import stays available for interop lowering.
//! Hinted field access uses the selected class layout (#836).

use super::{fields, Located};
use clojure_span::Spanned;
use clojure_syntax::{Form, Name, SForm};
use std::collections::HashMap;

/// Constructors and public fields indexed by class and namespace-local names.
#[derive(Default)]
pub(super) struct DeftypeTable {
    classes: HashMap<String, Name>,
    local: HashMap<String, HashMap<String, Name>>,
    fields: HashMap<Name, fields::FieldLayout>,
}

impl DeftypeTable {
    /// Indexes each unqualified and fully qualified deftype constructor.
    pub(super) fn new(decls: &[Located<'_>]) -> Self {
        let mut table = Self::default();
        for Located { decl, .. } in decls {
            let target = Name::qualified(decl.ns.clone(), decl.constructor());
            table.classes.insert(decl.class.clone(), target.clone());
            table
                .fields
                .insert(target.clone(), fields::FieldLayout::new(decl));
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
    ) -> DeftypeScope<'a> {
        DeftypeScope {
            table: self,
            local: self.local.get(namespace),
            imports,
        }
    }
}

/// Resolves deftype interop using the current namespace and its imports.
pub(super) struct DeftypeScope<'a> {
    table: &'a DeftypeTable,
    local: Option<&'a HashMap<String, Name>>,
    imports: &'a HashMap<String, String>,
}

impl DeftypeScope<'_> {
    /// Resolves a dot constructor while leaving unrelated host classes alone.
    fn resolve(&self, head: &Name) -> Option<&Name> {
        if head.ns.is_some() {
            return None;
        }
        self.resolve_class(head.name.strip_suffix('.')?)
    }

    /// Looks up a type by class name, local declaration or explicit import.
    fn resolve_class(&self, name: &str) -> Option<&Name> {
        if let Some(import) = self.imports.get(name) {
            return self.table.classes.get(import);
        }
        self.table
            .classes
            .get(name)
            .or_else(|| self.local?.get(name))
    }

    /// Projects a field only when the receiver's explicit tag selects a layout.
    fn rewrite_field(&self, items: &[SForm]) -> Option<Vec<SForm>> {
        let access = fields::projection(items)?;
        let layout = self.table.fields.get(self.resolve_class(access.tag)?)?;
        layout.project(access.field, || self.rewrite(access.receiver), access.span)
    }

    /// Rewrites deftype constructors and fields while leaving quoted data intact.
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
        if let Some(projection) = self.rewrite_field(items) {
            return projection;
        }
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
