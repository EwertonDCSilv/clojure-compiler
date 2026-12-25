//! The classes a namespace's own forms name, for the macros of other
//! namespaces that it calls (#1259).
//!
//! A macro runs in the interpreter of the namespace that defines it, while
//! its body resolves names in the calling namespace, `*ns*`, as on the JVM.
//! slingshot's `try+` tells a class selector from a predicate with
//! `(class? (resolve selector))`, so a record the caller defines or a class
//! it imports must resolve there too, also in a helper function of a third
//! namespace that the macro calls. The expander records them, in source
//! order, as the caller's top-level forms go by, and publishes them in the
//! build's [`SharedCaller`] before each macro call; the macro's interpreter
//! and every forwarding native declare them before they run.
//!
//! An interpreter keeps the classes of an earlier caller, so a later caller
//! that names an undeclared class of the same short name resolves the
//! earlier one's.

use super::definition::head_is;
use clojure_expand::namespace_decl::ns_imports;
use clojure_interp::Interp;
use clojure_syntax::{Form, SForm};
use std::cell::RefCell;
use std::rc::Rc;

/// The namespace whose macro call is expanding and the classes it declares.
#[derive(Clone, Debug, Default)]
pub(crate) struct CallerContext {
    /// The calling namespace, empty before the first macro call.
    pub(crate) namespace: String,
    /// Its records and imports so far, in source order.
    pub(crate) classes: Vec<CallerClass>,
}

/// The build's caller context, shared by every interpreter of the build.
pub(crate) type SharedCaller = Rc<RefCell<CallerContext>>;

impl CallerContext {
    /// Enters the calling namespace in `interp` and declares its classes
    /// there; nothing when the caller declares no class.
    pub(crate) fn declare_in(&self, interp: &mut Interp) {
        if self.classes.is_empty() {
            return;
        }
        interp.set_namespace(&self.namespace);
        for class in &self.classes {
            match class {
                CallerClass::Type(name) => interp.declare_type_class(name),
                CallerClass::Import(full) => interp.declare_import(full),
            }
        }
    }
}

/// One class the calling namespace declares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CallerClass {
    /// A `defrecord` or `deftype` of the namespace, by its simple name.
    Type(String),
    /// A fully qualified class of its `ns` form's `:import`s.
    Import(String),
}

/// The classes the top-level `form` of a namespace declares: the `:import`s
/// of an `ns` form, or the type of a `defrecord` or `deftype`; none for any
/// other form.
pub(super) fn declared_classes(form: &SForm) -> Vec<CallerClass> {
    let Form::List(items) = form.node.strip_meta() else {
        return Vec::new();
    };
    if head_is(form, &["ns"]) {
        let clauses = items.get(2..).unwrap_or_default();
        return ns_imports(clauses)
            .into_iter()
            .map(CallerClass::Import)
            .collect();
    }
    if !head_is(form, &["defrecord", "deftype"]) {
        return Vec::new();
    }
    match items.get(1).map(|name| name.node.strip_meta()) {
        Some(Form::Symbol(name)) => vec![CallerClass::Type(name.name.clone())],
        _ => Vec::new(),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/macroexpand/caller_classes/mod.rs"]
mod tests;
