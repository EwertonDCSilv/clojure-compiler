//! Protocol methods called through their generated interface (issue #393).
//!
//! On the JVM, `defprotocol` also generates a Java interface, and code such as
//! Pedestal's `component->interceptor` calls a method through it with a type hint:
//! `(.enter ^io.pedestal.interceptor.OnEnter component context)`. Native protocols
//! have no interface, so [`Analyzer::analyze_interop`] first asks this module
//! whether the target of `(.method target args)` is hinted with a protocol of the
//! program that declares `method`. If so, the form becomes the protocol method call
//! `(method target args)`, bound directly to the protocol method so a local or
//! `defn` with the same name cannot capture it. The hint may be qualified (only its
//! last dotted segment is compared, as protocol names are project-global) or short.
//!
//! Without a hint, or with a hint that is not a protocol declaring the method, the
//! host-class registry lowering applies unchanged. Unlike the JVM, a value that
//! satisfies the protocol through `extend-type` instead of an inline implementation
//! is accepted rather than raising ClassCastException.

use crate::analysis::{arity_accepts, Analyzer};
use crate::ast::{Ast, Callee};
use clojure_diagnostics::Diagnostic;
use clojure_span::Span;
use clojure_syntax::{Form, Name, SForm};
use std::collections::HashMap;

/// The simple class name of the type hint on `form`: `^Name x` or
/// `^{:tag Name} x`, reduced to its last dotted segment; `None` without a hint.
fn hint_name(form: &SForm) -> Option<&str> {
    let Form::Meta { meta, .. } = &form.node else {
        return None;
    };
    let tag = match &meta.node {
        Form::Symbol(name) => name,
        Form::Map(pairs) => tag_symbol(pairs)?,
        _ => return None,
    };
    tag.name.rsplit('.').next()
}

/// The symbol under `:tag` in a metadata map, if any.
fn tag_symbol(pairs: &[(SForm, SForm)]) -> Option<&Name> {
    pairs
        .iter()
        .find_map(|(key, value)| match (&key.node, &value.node) {
            (Form::Keyword(k), Form::Symbol(name)) if k.ns.is_none() && k.name == "tag" => {
                Some(name)
            }
            _ => None,
        })
}

/// Whether the protocol whose first method id is `first` declares method id `mid`.
///
/// INVARIANT: pass 1 of top-level analysis gives each protocol's methods
/// consecutive ids in declaration order, so a method belongs to the protocol with
/// the greatest first id not above its own.
fn declares_method(protocols: &HashMap<String, i64>, first: i64, mid: i64) -> bool {
    protocols.values().filter(|&&start| start <= mid).max() == Some(&first)
}

impl Analyzer<'_> {
    /// Analyzes `(.method target args)` as a protocol method call when `target`
    /// is hinted with a program protocol that declares `method`, or returns `None`
    /// to leave the form to the host-class registry. `args` includes the target.
    ///
    /// # Errors
    ///
    /// E0103 when the protocol method has no arity for `args`, and analysis errors
    /// of the arguments.
    pub(crate) fn analyze_protocol_interface_call(
        &mut self,
        method: &str,
        args: &[SForm],
        span: Span,
    ) -> Option<Result<Ast, Diagnostic>> {
        let protocol = hint_name(args.first()?)?;
        let &first = self.protocols.get(protocol)?;
        let &(mid, _) = self.protos.get(method)?;
        if !declares_method(self.protocols, first, mid) {
            return None;
        }
        let arities = self.sigs.get(method)?;
        if !arity_accepts(arities, args.len()) {
            let message = format!("aridade errada ao chamar {method}: recebeu {}", args.len());
            return Some(Err(Diagnostic::error("E0103", message).with_span(span)));
        }
        Some(self.analyze_seq(args).map(|args| Ast::Call {
            callee: Callee::Fn(method.to_string()),
            args,
        }))
    }
}

#[cfg(test)]
#[path = "../tests/unit/protocol_interop/mod.rs"]
mod tests;
