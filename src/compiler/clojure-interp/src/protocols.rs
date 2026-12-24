//! Protocols in the build-time interpreter (#1224).
//!
//! A macro helper may dispatch through a protocol its namespace defines, as
//! camel-snake-kebab's `StringSeparator` does. The macros expand to calls of
//! the bootstrap helpers in `core.clj`, which keep each protocol's
//! implementations in an atom:
//!
//! - `(defprotocol P doc? options... (m [this ...] doc?) ...)` becomes
//!   `(do (def P (__protocol "P")) (def m (__protocol-method P "m")) ...)`;
//! - `(extend-type T P (m [this] ...) ...)`, `(extend-protocol P T (m ...)
//!   ...)` and `(extend T P {:m f} ...)` become `(__extend! P 'T {"m" f})`
//!   calls, `nil` standing for the nil type; `extend` is a macro here, so its
//!   type must be written as a symbol or nil;
//! - `(reify P (m [this] ...) ...)` becomes `(__reify [P {"m" (fn ...)}] ...)`,
//!   a map from `:clojure.core/reify` to its methods, since natives drop the
//!   metadata of the values they return; a section for `Object` is ignored.
//!
//! A method chooses the reified implementation of its receiver, then the
//! implementation of the type extended last among the receiver's types other
//! than `Object`, then the `Object` one. Types are tested by name with the
//! classes build-time `instance?` knows. A reified value is a map, so `map?`
//! is true of it, unlike on the JVM.

use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// The macros this module owns.
pub(crate) const MACROS: [&str; 5] = [
    "defprotocol",
    "extend-type",
    "extend-protocol",
    "extend",
    "reify",
];

/// Expands the protocol macro `name` with arguments `args`, or `None` for
/// another name or a malformed form.
pub(crate) fn expand(name: &str, args: &[SForm], span: Span) -> Option<SForm> {
    let build = Builder(span);
    match name {
        "defprotocol" => build.defprotocol(args),
        "extend-type" => build.extend_type(args),
        "extend-protocol" => build.extend_protocol(args),
        "extend" => build.extend(args),
        "reify" => build.reify(args),
        _ => None,
    }
}

/// Builds expansion forms at the span of the macro call.
struct Builder(Span);

impl Builder {
    fn node(&self, form: Form) -> SForm {
        Spanned::new(form, self.0)
    }

    fn list(&self, items: Vec<SForm>) -> SForm {
        self.node(Form::List(items))
    }

    fn call(&self, head: &str, mut args: Vec<SForm>) -> SForm {
        args.insert(0, self.node(Form::sym(head)));
        self.list(args)
    }

    fn text(&self, text: &str) -> SForm {
        self.node(Form::Str(text.to_owned()))
    }

    /// `(do (def P (__protocol "P")) (def m (__protocol-method P "m")) ...)`.
    fn defprotocol(&self, args: &[SForm]) -> Option<SForm> {
        let (target, rest) = args.split_first()?;
        let Form::Symbol(name) = target.node.strip_meta() else {
            return None;
        };
        let protocol = self.node(Form::Symbol(Name::simple(name.name.clone())));
        let mut forms = vec![self.call(
            "def",
            vec![
                target.clone(),
                self.call("__protocol", vec![self.text(&name.name)]),
            ],
        )];
        for method in method_names(rest) {
            let create = self.call(
                "__protocol-method",
                vec![protocol.clone(), self.text(&method)],
            );
            let var = self.node(Form::sym(&method));
            forms.push(self.call("def", vec![var, create]));
        }
        forms.push(protocol);
        Some(self.call("do", forms))
    }

    /// `(extend-type T P (m ...) ...)`: each protocol section extends `T`.
    fn extend_type(&self, args: &[SForm]) -> Option<SForm> {
        let (class, rest) = args.split_first()?;
        let calls = sections(rest)
            .into_iter()
            .map(|(protocol, methods)| self.extension(protocol, class, self.method_map(methods)))
            .collect();
        Some(self.call("do", calls))
    }

    /// `(extend-protocol P T (m ...) ...)`: each type section extends `P`.
    fn extend_protocol(&self, args: &[SForm]) -> Option<SForm> {
        let (protocol, rest) = args.split_first()?;
        let calls = sections(rest)
            .into_iter()
            .map(|(class, methods)| self.extension(protocol, class, self.method_map(methods)))
            .collect();
        Some(self.call("do", calls))
    }

    /// `(extend T P {:m f} ...)`: each protocol and map pair extends `T`.
    fn extend(&self, args: &[SForm]) -> Option<SForm> {
        let (class, pairs) = args.split_first()?;
        let calls = pairs
            .chunks_exact(2)
            .map(|pair| self.extension(&pair[0], class, pair[1].clone()))
            .collect();
        Some(self.call("do", calls))
    }

    /// `(__reify [P {"m" (fn ...)}] ...)`, skipping non-protocol sections.
    fn reify(&self, args: &[SForm]) -> Option<SForm> {
        let pairs = sections(args)
            .into_iter()
            .filter(|(protocol, _)| !names_class(protocol))
            .map(|(protocol, methods)| {
                self.node(Form::Vector(vec![
                    protocol.clone(),
                    self.method_map(methods),
                ]))
            })
            .collect();
        Some(self.call("__reify", pairs))
    }

    /// `(__extend! P 'T methods)`.
    fn extension(&self, protocol: &SForm, class: &SForm, methods: SForm) -> SForm {
        let quoted = self.call("quote", vec![class.clone()]);
        self.call("__extend!", vec![protocol.clone(), quoted, methods])
    }

    /// `{"m" (fn [this] ...) ...}` for method forms `(m [this] ...)`.
    fn method_map(&self, methods: &[SForm]) -> SForm {
        let entries = methods
            .iter()
            .filter_map(|method| {
                let Form::List(items) = method.node.strip_meta() else {
                    return None;
                };
                let (name, tail) = items.split_first()?;
                let Form::Symbol(name) = name.node.strip_meta() else {
                    return None;
                };
                let mut function = vec![self.node(Form::sym("fn"))];
                function.extend(tail.iter().cloned());
                Some((self.text(&name.name), self.list(function)))
            })
            .collect();
        self.node(Form::Map(entries))
    }
}

/// The method names declared after a protocol's name: list forms, skipping
/// a docstring and `:key value` options.
fn method_names(rest: &[SForm]) -> Vec<String> {
    rest.iter()
        .filter_map(|form| match form.node.strip_meta() {
            Form::List(items) => match items.first().map(|head| head.node.strip_meta()) {
                Some(Form::Symbol(name)) => Some(name.name.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// Splits `forms` into sections: each non-list form, a type or a protocol,
/// followed by the method lists up to the next one.
fn sections(forms: &[SForm]) -> Vec<(&SForm, &[SForm])> {
    let mut sections = Vec::new();
    let mut start = 0;
    // INVARIANT: `start < forms.len()`, so `start + 1 + methods <= forms.len()`.
    while start < forms.len() {
        let methods = forms[start + 1..]
            .iter()
            .take_while(|form| matches!(form.node.strip_meta(), Form::List(_)))
            .count();
        sections.push((&forms[start], &forms[start + 1..start + 1 + methods]));
        start += 1 + methods;
    }
    sections
}

/// Whether a `reify` section head is `Object`, whose methods (`toString`,
/// `equals`) build-time values never dispatch to, rather than a protocol.
fn names_class(head: &SForm) -> bool {
    matches!(head.node.strip_meta(), Form::Symbol(name)
        if name.ns.is_none() && matches!(name.name.as_str(), "Object" | "java.lang.Object"))
}

#[cfg(test)]
#[path = "../tests/unit/protocols/mod.rs"]
mod tests;
