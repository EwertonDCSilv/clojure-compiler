//! `definterface` in the build-time interpreter (#1273).
//!
//! `(definterface I (m [a]) ...)` defines the protocol `I` whose method `m`
//! is the Var `__cljn-iface-I-m` of [`clojure_expand::definterfaces`], so no
//! Var named `m` shadows a namesake of the namespace:
//!
//! ```text
//! (do (def I) (def I (__protocol "I" (var I)))
//!     (def __cljn-iface-I-m (__protocol-method I "m")) I)
//! ```
//!
//! Its implementations are keyed by `"m"`, as a `defprotocol` method's are,
//! so the `I` sections of `deftype`, `defrecord`, `reify` and `extend-type`
//! need no renaming. The interface is recorded in [`super::Types`], so
//! `(.m x args)` calls `__cljn-iface-I-m` ([`Interp::interface_call`]).
//! Tested through the `types` unit tests.

use crate::{EvalError, Interp, E};
use clojure_expand::definterfaces::{parse_args, Interface};
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use clojure_value::Scope;
use std::rc::Rc;

/// The `(do (def I ...) (def method-fn ...) ... I)` form that defines the
/// protocol of `interface`, at `span`.
fn definition(interface: &Interface, span: Span) -> SForm {
    let node = |form: Form| Spanned::new(form, span);
    let call = |head: &str, args: Vec<SForm>| {
        node(Form::List(
            std::iter::once(node(Form::sym(head))).chain(args).collect(),
        ))
    };
    let protocol = node(Form::sym(&interface.name));
    let name = node(Form::Str(interface.name.clone()));
    let create = call(
        "__protocol",
        vec![name, call("var", vec![protocol.clone()])],
    );
    let mut forms = vec![
        call("def", vec![protocol.clone()]),
        call("def", vec![protocol.clone(), create]),
    ];
    for (method, _) in &interface.methods {
        let var = node(Form::Symbol(Name::simple(
            interface.method_name(method).name,
        )));
        let method = call(
            "__protocol-method",
            vec![protocol.clone(), node(Form::Str(method.clone()))],
        );
        forms.push(call("def", vec![var, method]));
    }
    forms.push(protocol);
    call("do", forms)
}

impl Interp {
    /// Evaluates `(definterface Name sigs...)` with its unevaluated `args`:
    /// records the interface and defines its protocol, which it returns.
    ///
    /// # Errors
    ///
    /// A malformed definition, or the failure of defining the protocol.
    pub(super) fn sf_definterface(
        &mut self,
        args: &[SForm],
        env: &Option<Rc<Scope>>,
        span: Span,
    ) -> E {
        let interface = parse_args(args, self.code_ns()).ok_or_else(|| {
            EvalError::at("definterface requer um nome e assinaturas (m [args])", span)
        })?;
        let form = definition(&interface, span);
        self.types.1.insert(interface);
        self.eval(&form, env)
    }

    /// Qualifies a short interface name in the current code namespace.
    pub(crate) fn local_interface_class(&self, name: &str, span: Span) -> Option<String> {
        let form = Spanned::new(Form::sym(name), span);
        let interface = self.types.1.named(&form)?;
        (name == interface.name && interface.ns == self.code_ns())
            .then(|| format!("{}.{}", interface.ns.replace('-', "_"), name))
    }

    /// The call `(.method target args)` lowers to when an interface
    /// declares `method` with the arity of `args`: the call of its method
    /// function, chosen by the hint of `target`, else the only such one.
    pub(crate) fn interface_call(
        &self,
        method: &str,
        (target, args): (&SForm, &[SForm]),
        span: Span,
    ) -> Option<SForm> {
        self.hinted_interface_call(method, (target, args), span)
            .or_else(|| {
                let function = self.types.1.method_call(method, args.len())?;
                Some(call_form(function, target, args, span))
            })
    }

    /// The call `(.method target args)` lowers to when the hint of `target`
    /// names an interface that declares `method`, which a registered host
    /// member of that name otherwise keeps.
    pub(crate) fn hinted_interface_call(
        &self,
        method: &str,
        (target, args): (&SForm, &[SForm]),
        span: Span,
    ) -> Option<SForm> {
        let function = self.types.1.hinted_call(method, target, args.len())?;
        Some(call_form(function, target, args, span))
    }
}

/// `(function target args...)` at `span`.
fn call_form(function: Name, target: &SForm, args: &[SForm], span: Span) -> SForm {
    let mut call = vec![Spanned::new(Form::Symbol(function), span), target.clone()];
    call.extend(args.iter().cloned());
    Spanned::new(Form::List(call), span)
}
