//! The `extend` function with literal method maps (#905).
//!
//! Protocol dispatch tables are fixed at build time, so a top-level
//! `(extend Type Proto {:method f ...} Proto2 {...})` whose protocols the program
//! defines is rewritten into declarations that the analyzer already compiles:
//!
//! ```clojure
//! (def __cljn-extend-method-0 f)
//! (extend-type Type Proto (method ([a0] (__cljn-extend-method-0 a0)) ...))
//! ```
//!
//! Each map value becomes a private top-level `def`, evaluated once in source
//! order as on the JVM, and each arity that `defprotocol` declares for the method
//! calls it. A value is therefore any expression, such as `(constantly nil)`.
//! Forms with a non-literal map, an unknown protocol or method, or a target other
//! than a symbol or `nil` stay unchanged, so the analyzer still reports `extend`
//! as unresolved.

use crate::core_names::names_form;
use crate::top_level::match_defprotocol;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use std::collections::HashMap;

/// Each program protocol's short name to its methods' declared arities.
pub(crate) type ProtocolArities = HashMap<String, HashMap<String, Vec<usize>>>;

/// The declared method arities of every `defprotocol` in `forms`.
pub(crate) fn protocol_arities(forms: &[SForm]) -> ProtocolArities {
    forms
        .iter()
        .filter_map(match_defprotocol)
        .map(|(name, methods)| (name, methods.into_iter().collect()))
        .collect()
}

/// The last dotted segment of a symbol, ignoring its namespace.
fn short_name(form: &SForm) -> Option<&str> {
    match form.node.strip_meta() {
        Form::Symbol(name) => name.name.rsplit('.').next(),
        _ => None,
    }
}

/// Builds the rewritten forms of one `extend`, numbering generated names.
struct Rewrite<'a> {
    /// The protocols the program defines.
    arities: &'a ProtocolArities,
    /// The next generated `def` number.
    counter: &'a mut usize,
    /// The span of the `extend` form.
    span: Span,
}

impl Rewrite<'_> {
    /// A form with node `node` at the `extend` form's span.
    fn form(&self, node: Form) -> SForm {
        Spanned::new(node, self.span)
    }

    /// `(name ([a0 ...] (function a0 ...)) ...)`: one delegating body per
    /// declared arity of protocol method `name`.
    fn method(&self, name: &str, arities: &[usize], function: &str) -> SForm {
        let mut items = vec![self.form(Form::sym(name))];
        for &arity in arities {
            let params: Vec<SForm> = (0..arity)
                .map(|i| self.form(Form::sym(&format!("a{i}"))))
                .collect();
            let mut call = vec![self.form(Form::sym(function))];
            call.extend(params.iter().cloned());
            let body = vec![self.form(Form::Vector(params)), self.form(Form::List(call))];
            items.push(self.form(Form::List(body)));
        }
        self.form(Form::List(items))
    }

    /// `(def ^:private function value)`.
    fn definition(&self, function: &str, value: &SForm) -> SForm {
        let private = Form::Meta {
            meta: Box::new(self.form(Form::Keyword(Name::simple("private")))),
            form: Box::new(self.form(Form::sym(function))),
        };
        let items = vec![
            self.form(Form::sym("def")),
            self.form(private),
            value.clone(),
        ];
        self.form(Form::List(items))
    }

    /// The definitions and `extend-type` of `target` for protocol `protocol` and
    /// literal method map `map`, or `None` when any part is not rewritable.
    fn section(&mut self, target: &SForm, protocol: &SForm, map: &SForm) -> Option<Vec<SForm>> {
        let methods = self.arities.get(short_name(protocol)?)?;
        let Form::Map(pairs) = map.node.strip_meta() else {
            return None;
        };
        let mut output = Vec::new();
        let mut declaration = vec![
            self.form(Form::sym("extend-type")),
            target.clone(),
            protocol.clone(),
        ];
        for (key, value) in pairs {
            let Form::Keyword(key) = key.node.strip_meta() else {
                return None;
            };
            let arities = methods.get(&key.name)?;
            let function = format!("__cljn-extend-{}-{}", key.name, self.counter);
            *self.counter += 1;
            output.push(self.definition(&function, value));
            declaration.push(self.method(&key.name, arities, &function));
        }
        output.push(self.form(Form::List(declaration)));
        Some(output)
    }
}

/// The declarations replacing top-level `(extend Type Proto map ...)` `form`, or
/// `None` when `form` is no rewritable `extend`. `counter` numbers the generated
/// definitions of one program.
pub(crate) fn expand(
    form: &SForm,
    arities: &ProtocolArities,
    counter: &mut usize,
) -> Option<Vec<SForm>> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    let [head, target, pairs @ ..] = items.as_slice() else {
        return None;
    };
    let is_extend = matches!(head.node.strip_meta(), Form::Symbol(n) if names_form(n, "extend"));
    let target_ok = matches!(target.node.strip_meta(), Form::Symbol(_) | Form::Nil);
    if !is_extend || !target_ok || pairs.is_empty() || pairs.len() % 2 != 0 {
        return None;
    }
    let mut rewrite = Rewrite {
        arities,
        counter,
        span: form.span,
    };
    let mut output = Vec::new();
    for pair in pairs.chunks_exact(2) {
        output.extend(rewrite.section(target, &pair[0], &pair[1])?);
    }
    Some(output)
}

#[cfg(test)]
#[path = "../tests/unit/extend_maps/mod.rs"]
mod tests;
