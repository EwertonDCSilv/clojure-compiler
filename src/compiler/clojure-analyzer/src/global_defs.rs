//! Top-level data Var declarations and source-order root initialization.
//!
//! An initializer-free def interns one unbound Var. Further declarations
//! preserve an existing value, and one later initializer may install a root.

use crate::analysis::Analyzer;
use crate::ast::Ast;
use crate::top_level::mangle;
use clojure_diagnostics::Diagnostic;
use clojure_expand::names_form;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use std::collections::{HashMap, HashSet};

/// A simple top-level def, optionally with an initializer expression.
pub(crate) struct Declaration<'a> {
    /// Unqualified name in the current namespace.
    pub(crate) name: &'a str,
    /// The initial root value, absent for a declaration without a root.
    pub(crate) initializer: Option<&'a SForm>,
}

/// Recognizes a def with no initializer or with one, ignoring a docstring
/// between the name and initializer.
pub(crate) fn match_def(form: &SForm) -> Option<Declaration<'_>> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    let [head, name, tail @ ..] = items.as_slice() else {
        return None;
    };
    let (Form::Symbol(head), Form::Symbol(name)) = (head.node.strip_meta(), name.node.strip_meta())
    else {
        return None;
    };
    if !names_form(head, "def") || name.ns.is_some() {
        return None;
    }
    let docstring = tail.len() > 1 && matches!(tail[0].node.strip_meta(), Form::Str(_));
    Some(Declaration {
        name: &name.name,
        initializer: tail.get(usize::from(docstring)),
    })
}

/// Whether `form` is the forward declaration `(def ^{:declared true} name)`
/// that `declare` writes (#1232). The analyzer resolves top-level names
/// defined later in the namespace, and primitives before Vars, so the
/// declaration interns nothing: a Var only exists once a `def` gives it a
/// root, and a declared primitive name stays the primitive.
pub(crate) fn is_forward_declaration(form: &SForm) -> bool {
    let Form::List(items) = form.node.strip_meta() else {
        return false;
    };
    let [head, name] = items.as_slice() else {
        return false;
    };
    matches!(head.node.strip_meta(), Form::Symbol(head) if names_form(head, "def"))
        && is_declared(&name.node)
}

/// Whether the metadata of `form` holds `:declared true`.
fn is_declared(form: &Form) -> bool {
    let Form::Meta { meta, form } = form else {
        return false;
    };
    let declared = |(key, value): &(SForm, SForm)| {
        matches!(&key.node, Form::Keyword(k) if k.ns.is_none() && k.name == "declared")
            && matches!(value.node, Form::Bool(true))
    };
    matches!(&meta.node, Form::Map(entries) if entries.iter().any(declared))
        || is_declared(&form.node)
}

/// First-pass collection of Var indices and declarations that install a root.
#[derive(Default)]
pub(crate) struct GlobalDefs {
    indices: HashMap<String, u32>,
    initialized: HashSet<String>,
}

impl GlobalDefs {
    /// Registers a single slot irrespective of the number of bare declarations.
    /// E0113 still rejects a second initialized def.
    pub(crate) fn register(
        &mut self,
        namespace: &str,
        decl: Declaration<'_>,
        span: Span,
    ) -> Result<(), Diagnostic> {
        let sym = mangle(namespace, decl.name);
        if decl.initializer.is_some() && !self.initialized.insert(sym.clone()) {
            return Err(Diagnostic::error(
                "E0113",
                format!("redefinição de def não suportada: {}", decl.name),
            )
            .with_span(span));
        }
        let next = self.indices.len() as u32;
        self.indices.entry(sym).or_insert(next);
        Ok(())
    }

    /// The permanent-root indices keyed by mangled namespace and name.
    pub(crate) fn indices(&self) -> &HashMap<String, u32> {
        &self.indices
    }
}

/// Emits the initial unbound value or the root from an initializer. A
/// redeclaration with no initializer leaves the already emitted value intact.
pub(crate) fn emit(
    an: &mut Analyzer<'_>,
    emitted: &mut HashSet<u32>,
    decl: Declaration<'_>,
    span: Span,
) -> Result<Option<Ast>, Diagnostic> {
    let index = an.globals[&mangle(&an.cur_ns, decl.name)];
    let first = emitted.insert(index);
    let value = match decl.initializer {
        Some(value) => an.analyze(value, false)?,
        None if first => unbound_value(an, decl.name, span)?,
        None => return Ok(None),
    };
    Ok(Some(Ast::DefGlobal {
        index,
        value: Box::new(value),
    }))
}

/// Builds the unbound marker with the same qualified name the Var will expose.
fn unbound_value(an: &mut Analyzer<'_>, name: &str, span: Span) -> Result<Ast, Diagnostic> {
    let form = |node| Spanned::new(node, span);
    let name = Name::qualified(&an.cur_ns, name);
    let symbol = form(Form::List(vec![
        form(Form::sym("quote")),
        form(Form::Symbol(name)),
    ]));
    an.resolve_call(Some("clojure.core"), "__cljn-unbound-var", &[symbol], span)
}
