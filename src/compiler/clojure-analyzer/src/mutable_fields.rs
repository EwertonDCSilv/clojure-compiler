//! Lexical bindings for mutable deftype fields.
//!
//! A method's hidden field binding holds a shared, GC-traced reference cell.
//! Reads dereference it at the use site. A nested closure captures the value
//! observed at creation, while compiler thunks keep access to the cell.

use crate::analysis::Analyzer;
use crate::ast::{Ast, Callee, Prim, RefOp};
use crate::primitives::unsupported;
use crate::top_level::mangle;
use clojure_diagnostics::Diagnostic;
use clojure_expand::interop_call::member_set;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

const FIELD_MARKER: &str = "mutable-field";
const LONG_FIELD_MARKER: &str = "mutable-long-field";
const INTERNAL_NS: &str = "cljn.internal";

/// ABI: volatile reference kind shared by the core's volatile! and vreset!.
pub(crate) const FIELD_REF_KIND: i64 = 1;

/// A lexical slot holding an ordinary value or a mutable field reference.
pub(crate) struct LocalBinding {
    /// The unqualified name used for lexical lookup.
    pub(crate) name: String,
    slot: u32,
    field: Option<FieldKind>,
}

/// Resolved storage for either an ordinary value or a shared field cell.
struct BindingValue {
    storage: Ast,
    field: Option<FieldKind>,
}

impl BindingValue {
    /// Reads the value represented by this lexical binding.
    fn read(self) -> Ast {
        if self.field.is_some() {
            Ast::call(
                Callee::Prim(Prim::Ref(RefOp::Get)),
                vec![self.storage],
                None,
            )
        } else {
            self.storage
        }
    }
}

/// Storage policy inferred from the supported field type hints.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FieldKind {
    /// An ordinary tagged value, including reference hints.
    Value,
    /// A signed integer in the Native fixnum range.
    Long,
}

impl FieldKind {
    /// The compiled core coercion used before storing a primitive field value.
    pub(crate) fn coercion(self) -> Option<&'static str> {
        match self {
            Self::Value => None,
            Self::Long => Some("__cljn-deftype-long"),
        }
    }
}

/// Mutability and storage policy for one accepted deftype field declaration.
pub(crate) struct FieldDeclaration {
    /// Whether method bodies can assign this field.
    pub(crate) mutable: bool,
    /// Value representation policy for construction and assignment.
    pub(crate) kind: FieldKind,
}

/// Validates the field symbol and recognizes the reader's normalized metadata.
pub(crate) fn declaration(field: &SForm) -> Option<FieldDeclaration> {
    if !matches!(field.node.strip_meta(), Form::Symbol(name) if name.ns.is_none()) {
        return None;
    }
    let mut policy = FieldDeclaration {
        mutable: false,
        kind: FieldKind::Value,
    };
    let Form::Meta { meta, .. } = &field.node else {
        return Some(policy);
    };
    let Form::Map(entries) = &meta.node else {
        return None;
    };
    for (key, value) in entries {
        let Form::Keyword(name) = &key.node else {
            return None;
        };
        match (name.ns.as_deref(), name.name.as_str(), &value.node) {
            (None, "unsynchronized-mutable", Form::Bool(true)) => policy.mutable = true,
            (None, "tag", Form::Symbol(tag)) if tag.ns.is_none() => {
                policy.kind = match tag.name.as_str() {
                    "long" => FieldKind::Long,
                    class if is_class_name(class) => FieldKind::Value,
                    _ => return None,
                };
            }
            (None, "tag", Form::Str(tag))
                if matches!(tag.as_str(), "[B" | "[Ljava.lang.Object;") =>
            {
                policy.kind = FieldKind::Value
            }
            _ => return None,
        }
    }
    Some(policy)
}

/// Whether field hint `tag` names a class, such as `String` or
/// `java.io.PushbackReader` (#1294): a capitalized or dotted name. A class hint
/// stores the field boxed, as an unhinted one; primitive hints such as `int`
/// and array aliases such as `longs`, which would change the field's value,
/// are not class names.
fn is_class_name(tag: &str) -> bool {
    tag.contains('.') || tag.starts_with(|c: char| c.is_ascii_uppercase())
}

/// Marks a generated writable binding with its policy without exposing its cell.
pub(crate) fn method_binding(field: &SForm) -> SForm {
    let plain = Spanned::new(field.node.strip_meta().clone(), field.span);
    let Some(policy) = declaration(field).filter(|policy| policy.mutable) else {
        return plain;
    };
    let marker = match policy.kind {
        FieldKind::Value => FIELD_MARKER,
        FieldKind::Long => LONG_FIELD_MARKER,
    };
    let key = Spanned::new(
        Form::Keyword(Name::qualified(INTERNAL_NS, marker)),
        field.span,
    );
    let enabled = Spanned::new(Form::Bool(true), field.span);
    Spanned::new(
        Form::Meta {
            meta: Box::new(Spanned::new(Form::Map(vec![(key, enabled)]), field.span)),
            form: Box::new(plain),
        },
        field.span,
    )
}

/// Retrieves the policy from the internal marker attached during lowering.
fn writable_kind(form: &SForm) -> Option<FieldKind> {
    let Form::Meta { meta, .. } = &form.node else {
        return None;
    };
    let Form::Map(entries) = &meta.node else {
        return None;
    };
    let [(key, value)] = entries.as_slice() else {
        return None;
    };
    let (Form::Keyword(name), Form::Bool(true)) = (&key.node, &value.node) else {
        return None;
    };
    match (name.ns.as_deref(), name.name.as_str()) {
        (Some(INTERNAL_NS), FIELD_MARKER) => Some(FieldKind::Value),
        (Some(INTERNAL_NS), LONG_FIELD_MARKER) => Some(FieldKind::Long),
        _ => None,
    }
}

impl Analyzer<'_> {
    /// Binds an ordinary local in the innermost frame.
    pub(crate) fn push_local(&mut self, name: String) -> u32 {
        self.push_binding(name, None)
    }

    /// Binds a let local, recognizing internal markers on lowered fields.
    pub(crate) fn push_let_binding(&mut self, name: String, binding: &SForm) -> u32 {
        self.push_binding(name, writable_kind(binding))
    }

    /// Allocates the next slot and records how the binding is read.
    fn push_binding(&mut self, name: String, field: Option<FieldKind>) -> u32 {
        let frame = self.top();
        let slot = frame.next_slot;
        frame.next_slot += 1;
        frame.max_slots = frame.max_slots.max(frame.next_slot);
        frame.locals.push(LocalBinding { name, slot, field });
        slot
    }

    /// Whether `name` is a visible lexical local, as [`Self::resolve`] would
    /// find it, without recording a capture.
    pub(crate) fn binds_local(&self, name: &str) -> bool {
        for frame in self.frames.iter().rev() {
            let bound = frame.locals.iter().any(|local| local.name == name)
                || frame
                    .capture_names
                    .iter()
                    .any(|(capture, _)| capture == name);
            if bound {
                return true;
            }
            if !frame.is_lambda {
                return false;
            }
        }
        false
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
        let field = parent.field.filter(|_| preserve_cells);
        let value = if field.is_some() {
            parent.storage
        } else {
            parent.read()
        };
        let frame = &mut self.frames[index];
        let slot = frame.captures.len() as u32;
        frame.captures.push(value);
        frame.capture_names.push((name.to_owned(), field));
        Some(BindingValue {
            storage: Ast::Capture(slot),
            field,
        })
    }

    /// Assigns a writable field or delegates global Var assignment.
    /// An ordinary lexical local cannot be assigned, even if it shadows a Var.
    /// A registered host member place is its one-argument member call (#1345).
    pub(crate) fn analyze_set_field(
        &mut self,
        args: &[SForm],
        span: Span,
    ) -> Result<Ast, Diagnostic> {
        let [target, value] = args else {
            return Err(unsupported(
                "set! requer campo mutável ou Var e um valor",
                span,
            ));
        };
        if let Some(call) = member_set(args, span, self.jdk_emulation) {
            return self.analyze(&call, false);
        }
        let Form::Symbol(name) = target.node.strip_meta() else {
            return Err(unsupported(
                "set! requer um campo mutável ou símbolo de Var",
                target.span,
            ));
        };
        let binding = name
            .ns
            .is_none()
            .then(|| self.resolve_binding(self.frames.len() - 1, &name.name))
            .flatten();
        let Some(binding) = binding else {
            return self.analyze_set_bound_var(target, value, span);
        };
        let kind = binding
            .field
            .ok_or_else(|| unsupported("set! requer campo mutável do método", target.span))?;
        let value = match kind.coercion().filter(|_| !self.proves_long(value)) {
            Some(name) => self.resolve_call(
                Some("clojure.core"),
                name,
                std::slice::from_ref(value),
                span,
            )?,
            None => self.analyze(value, false)?,
        };
        Ok(Ast::call(
            Callee::Prim(Prim::Ref(RefOp::Put)),
            vec![binding.storage, Ast::Int(FIELD_REF_KIND), value],
            Some(span),
        ))
    }
}

/// The core functions whose result is a Long when every argument is one: the
/// checked arithmetic promotes past the fixnum range to a boxed Long and
/// throws past the 64-bit one, so it never leaves the Long type.
const LONG_PRESERVING: &[&str] = &["inc", "dec", "+", "-", "*"];

/// The core coercion that returns a Long for any argument or throws, the
/// JVM's idiom for assigning a primitive `long` field from an `Object`.
const LONG_COERCION: &str = "long";

impl Analyzer<'_> {
    /// Whether `form` evaluates to a Long by construction, so that
    /// `__cljn-deftype-long` would return it unchanged (#1385): an integer
    /// literal, a `^long` mutable field, a core [`LONG_PRESERVING`] call of
    /// such forms, or a core `(long x)` of any `x`. A local or namespace name
    /// that shadows the core function is not proven. Conservative: `false`
    /// keeps the coercion.
    fn proves_long(&self, form: &SForm) -> bool {
        match form.node.strip_meta() {
            Form::Int(_) => true,
            Form::Symbol(name) if name.ns.is_none() => {
                self.local_field(&name.name) == Some(Some(FieldKind::Long))
            }
            Form::List(items) => match items.split_first() {
                Some((operator, [_])) if self.names_core_fn(operator, &[LONG_COERCION]) => true,
                Some((operator, args)) if !args.is_empty() => {
                    self.names_core_fn(operator, LONG_PRESERVING)
                        && args.iter().all(|arg| self.proves_long(arg))
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// Whether `operator` names one of the `clojure.core` functions `names`,
    /// unshadowed by a local or a namespace definition.
    fn names_core_fn(&self, operator: &SForm, names: &[&str]) -> bool {
        let Form::Symbol(name) = &operator.node else {
            return false;
        };
        let core = mangle("clojure.core", &name.name);
        match name.ns.as_deref() {
            Some("clojure.core") => {}
            None if !self.binds_local(&name.name) => {}
            _ => return false,
        }
        names.contains(&name.name.as_str())
            && self
                .resolve_top(name.ns.as_deref(), &name.name)
                .is_none_or(|symbol| symbol == core)
    }

    /// The field kind of the innermost visible lexical binding `name`, as
    /// [`Self::binds_local`] finds it without recording a capture: `None`
    /// when no local binds it, `Some(None)` for an ordinary local.
    fn local_field(&self, name: &str) -> Option<Option<FieldKind>> {
        for frame in self.frames.iter().rev() {
            if let Some(local) = frame.locals.iter().rev().find(|local| local.name == name) {
                return Some(local.field);
            }
            if let Some((_, field)) = frame.capture_names.iter().find(|(n, _)| n == name) {
                return Some(*field);
            }
            if !frame.is_lambda {
                return None;
            }
        }
        None
    }
}

#[cfg(test)]
#[path = "../tests/unit/mutable_fields/mod.rs"]
mod tests;
