//! Constructor and field shorthand rewriting for compiled deftypes.
//!
//! Qualified names use the declared class. Short names use a namespace's
//! imports or local types. A host import stays available for interop lowering.
//! Hinted field access uses the selected class layout (#836, #842).

use super::{fields, lexical, Located};
use clojure_syntax::{Name, SForm};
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
    pub(super) fn resolve(&self, head: &Name) -> Option<&Name> {
        if head.ns.is_some() {
            return None;
        }
        self.resolve_class(head.name.strip_suffix('.')?)
    }

    /// Resolves the class operand of `(new Class args)` (#975) to the type's
    /// constructor, as [`Self::resolve`] resolves `(Class. args)`.
    pub(super) fn resolve_new(&self, class: &Name) -> Option<&Name> {
        if class.ns.is_some() {
            return None;
        }
        self.resolve_class(&class.name)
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

    /// Returns the layout selected by the receiver's explicit or lexical tag.
    pub(super) fn layout(&self, tag: &str) -> Option<&fields::FieldLayout> {
        self.table.fields.get(self.resolve_class(tag)?)
    }

    /// Rewrites deftype interop with a fresh set of locals for this form.
    pub(super) fn rewrite(&self, form: &SForm) -> SForm {
        lexical::rewrite(self, form)
    }
}
