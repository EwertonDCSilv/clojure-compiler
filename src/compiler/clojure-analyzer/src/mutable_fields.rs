//! Lexical bindings for mutable deftype fields.
//!
//! A method's hidden field binding holds a shared, GC-traced reference cell.
//! Reads dereference it at the use site. A nested closure captures the value
//! observed at creation, while compiler thunks keep access to the cell.

use crate::analysis::Analyzer;
use crate::ast::{Ast, Callee, Prim, RefOp};
use crate::primitives::unsupported;
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

const FIELD_MARKER: &str = "mutable-field";
const INTERNAL_NS: &str = "cljn.internal";

/// ABI: volatile reference kind shared by the core's volatile! and vreset!.
pub(crate) const FIELD_REF_KIND: i64 = 1;

/// A lexical slot holding an ordinary value or a mutable field reference.
pub(crate) struct LocalBinding {
    /// The unqualified name used for lexical lookup.
    pub(crate) name: String,
    slot: u32,
    field: bool,
}

/// Resolved storage for either an ordinary value or a shared field cell.
struct BindingValue {
    storage: Ast,
    field: bool,
}

impl BindingValue {
    /// Reads the value represented by this lexical binding.
    fn read(self) -> Ast {
        if self.field {
            Ast::Call {
                callee: Callee::Prim(Prim::Ref(RefOp::Get)),
                args: vec![self.storage],
            }
        } else {
            self.storage
        }
    }
}

/// Whether `field` carries the supported Clojure mutability marker.
pub(crate) fn is_mutable(field: &SForm) -> bool {
    has_marker(field, None, "unsynchronized-mutable")
}

/// Marks the generated field binding for analysis without exposing its cell.
pub(crate) fn method_binding(field: &SForm) -> SForm {
    let plain = Spanned::new(field.node.strip_meta().clone(), field.span);
    if !is_mutable(field) {
        return plain;
    }
    let marker = Spanned::new(
        Form::Keyword(Name::qualified(INTERNAL_NS, FIELD_MARKER)),
        field.span,
    );
    let enabled = Spanned::new(Form::Bool(true), field.span);
    Spanned::new(
        Form::Meta {
            meta: Box::new(Spanned::new(Form::Map(vec![(marker, enabled)]), field.span)),
            form: Box::new(plain),
        },
        field.span,
    )
}

fn has_marker(form: &SForm, namespace: Option<&str>, keyword: &str) -> bool {
    let Form::Meta { meta, .. } = &form.node else {
        return false;
    };
    let Form::Map(entries) = &meta.node else {
        return false;
    };
    let [(key, value)] = entries.as_slice() else {
        return false;
    };
    matches!(&key.node, Form::Keyword(name) if name.ns.as_deref() == namespace && name.name == keyword)
        && matches!(value.node, Form::Bool(true))
}

impl Analyzer<'_> {
    /// Binds an ordinary local in the innermost frame.
    pub(crate) fn push_local(&mut self, name: String) -> u32 {
        self.push_binding(name, false)
    }

    /// Binds a let local, recognizing internal markers on lowered fields.
    pub(crate) fn push_let_binding(&mut self, name: String, binding: &SForm) -> u32 {
        self.push_binding(name, has_marker(binding, Some(INTERNAL_NS), FIELD_MARKER))
    }

    /// Allocates the next slot and records how the binding is read.
    fn push_binding(&mut self, name: String, field: bool) -> u32 {
        let frame = self.top();
        let slot = frame.next_slot;
        frame.next_slot += 1;
        frame.max_slots = frame.max_slots.max(frame.next_slot);
        frame.locals.push(LocalBinding { name, slot, field });
        slot
    }

    /// Resolves a lexical value, adding transitive captures as needed.
    pub(crate) fn resolve(&mut self, name: &str) -> Option<Ast> {
        self.resolve_binding(self.frames.len() - 1, name)
            .map(BindingValue::read)
    }

    /// Finds the innermost binding. Only compiler thunks capture a field cell
    /// as storage. User functions capture a snapshot of its current value.
    fn resolve_binding(&mut self, index: usize, name: &str) -> Option<BindingValue> {
        let frame = &self.frames[index];
        if let Some(binding) = frame.locals.iter().rev().find(|local| local.name == name) {
            return Some(BindingValue {
                storage: Ast::Local(binding.slot),
                field: binding.field,
            });
        }
        if !frame.is_lambda || index == 0 {
            return None;
        }
        if let Some((slot, (_, field))) = frame
            .capture_names
            .iter()
            .enumerate()
            .find(|(_, (n, _))| n == name)
        {
            return Some(BindingValue {
                storage: Ast::Capture(slot as u32),
                field: *field,
            });
        }
        let preserve_cells = frame.capture_field_cells;
        let parent = self.resolve_binding(index - 1, name)?;
        let field = parent.field && preserve_cells;
        let value = if field { parent.storage } else { parent.read() };
        let frame = &mut self.frames[index];
        let slot = frame.captures.len() as u32;
        frame.captures.push(value);
        frame.capture_names.push((name.to_owned(), field));
        Some(BindingValue {
            storage: Ast::Capture(slot),
            field,
        })
    }

    /// Stores the evaluated value into the nearest writable field binding.
    /// A shadowing ordinary local or a closure capture cannot be assigned.
    pub(crate) fn analyze_set_field(
        &mut self,
        args: &[SForm],
        span: Span,
    ) -> Result<Ast, Diagnostic> {
        let [target, value] = args else {
            return Err(unsupported("set! requer campo mutável e valor", span));
        };
        let Form::Symbol(name) = target.node.strip_meta() else {
            return Err(unsupported(
                "set! requer campo mutável e valor",
                target.span,
            ));
        };
        let binding = name
            .ns
            .is_none()
            .then(|| self.resolve_binding(self.frames.len() - 1, &name.name))
            .flatten();
        let Some(binding) = binding else {
            return self.resolve_call(None, "set!", args, span);
        };
        if !binding.field {
            return Err(unsupported(
                "set! requer campo mutável do método",
                target.span,
            ));
        }
        let value = self.analyze(value, false)?;
        Ok(Ast::Call {
            callee: Callee::Prim(Prim::Ref(RefOp::Put)),
            args: vec![binding.storage, Ast::Int(FIELD_REF_KIND), value],
        })
    }
}

#[cfg(test)]
#[path = "../tests/unit/mutable_fields/mod.rs"]
mod tests;
