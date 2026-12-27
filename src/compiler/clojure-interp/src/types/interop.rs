//! The interop of the declared types of the build-time interpreter
//! (#1267): `(T. args)` and `(new T args)` of a declared type build an
//! instance, `(.-f x)` and `(.f x)` read field `f` of any declared type
//! that has one, and `(.m x args)` calls the protocol method `m` that a
//! declared type implements inline, or the method of an interface that
//! `definterface` declared (#1273).

use super::forms::{constructor_call, field_read};
use crate::Interp;
use clojure_expand::interop_call::Unregistered;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// The interop of the declared types of an interpreter, which the
/// registry of host classes does not cover.
pub(crate) struct TypeInterop<'i>(pub(crate) &'i Interp);

impl TypeInterop<'_> {
    /// The field read `(.-f target)` or `(.f target)` lowers to when a
    /// declared type has field `f`, or `None`.
    fn field_call(
        &self,
        method: &str,
        target: &SForm,
        args: &[SForm],
        span: Span,
    ) -> Option<SForm> {
        let field = method.strip_prefix('-').unwrap_or(method);
        let classes = self.0.types.with_field(field);
        (args.is_empty() && !classes.is_empty())
            .then(|| field_read(target.clone(), &classes, field, span))
    }

    /// The call `(.m target args)` lowers to when one protocol method `m`
    /// is implemented inline by a declared type: the call of the protocol
    /// function, which dispatches on `target`, or `None`.
    fn method_call(
        &self,
        method: &str,
        target: &SForm,
        args: &[SForm],
        span: Span,
    ) -> Option<SForm> {
        let [(function, _)] = self.0.types.methods_named(method).try_into().ok()?;
        let mut call = vec![Spanned::new(Form::Symbol(function), span), target.clone()];
        call.extend(args.iter().cloned());
        Some(Spanned::new(Form::List(call), span))
    }

    /// `(if (instance? Interface target) (m target args) native)` when the
    /// registered host member `native` shares its name and arity with one
    /// protocol method `m` that a declared type implements inline, and
    /// `target` is a symbol, which may be evaluated twice; else `native`.
    fn method_or_native(
        &self,
        method: &str,
        native: SForm,
        target: &SForm,
        args: &[SForm],
        span: Span,
    ) -> SForm {
        let Ok([(_, interface)]) = <[_; 1]>::try_from(self.0.types.methods_named(method)) else {
            return native;
        };
        let Some(call) = self.method_call(method, target, args, span) else {
            return native;
        };
        if !matches!(target.node.strip_meta(), Form::Symbol(_)) {
            return native;
        }
        let node = |form: Form| Spanned::new(form, span);
        let test = node(Form::List(vec![
            node(Form::Symbol(Name::simple("instance?"))),
            node(Form::Symbol(Name::simple(interface))),
            target.clone(),
        ]));
        node(Form::List(vec![
            node(Form::Symbol(Name::simple("if"))),
            test,
            call,
            native,
        ]))
    }
}

impl Unregistered for TypeInterop<'_> {
    fn constructor(&self, class: &str, args: &[SForm], span: Span) -> Option<SForm> {
        let full = self.0.imported_class(class).unwrap_or(class);
        let shape = self.0.types.0.get(full)?;
        (shape.fields.len() == args.len())
            .then(|| constructor_call(full, shape, args.to_vec(), span))
    }

    fn instance_call(
        &self,
        method: &str,
        target: &SForm,
        args: &[SForm],
        span: Span,
    ) -> Option<SForm> {
        self.field_call(method, target, args, span)
            .or_else(|| self.method_call(method, target, args, span))
            .or_else(|| self.0.interface_call(method, (target, args), span))
    }

    fn registered_instance(
        &self,
        method: &str,
        native: SForm,
        (target, args): (&SForm, &[SForm]),
        span: Span,
    ) -> SForm {
        if let Some(read) = self.field_call(method, target, args, span) {
            return read;
        }
        if let Some(interface) = self.0.types.1.host_collision(method, target, args.len()) {
            if let Form::List(items) = native.node {
                return interface.collision_call(method, items, span);
            }
        }
        match self.0.hinted_interface_call(method, (target, args), span) {
            Some(call) => call,
            None => self.method_or_native(method, native, target, args, span),
        }
    }
}
