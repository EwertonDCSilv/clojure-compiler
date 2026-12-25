//! Protocols in the build-time interpreter (#1224).
//!
//! A macro helper may dispatch through a protocol its namespace defines, as
//! camel-snake-kebab's `StringSeparator` does. The macros expand to calls of
//! the bootstrap helpers in `core.clj`, which keep each protocol's
//! implementations in the protocol map its Var holds:
//!
//! - `(defprotocol P doc? options... (m [this ...] doc?) ...)` becomes
//!   `(do (def P) (def P (__protocol "P" (var P))) (def m (__protocol-method
//!   P "m")) ...)`, a map held by its Var, as on the JVM (#1357);
//! - `(extend-type T P (m [this] ...) ...)`, `(extend-protocol P T (m ...)
//!   ...)` and `(extend T P {:m f} ...)` become `(__extend! P 'T {"m" f})`
//!   calls, `nil` standing for the nil type; `extend` is a macro here, so its
//!   type must be written as a symbol, nil, or a call that computes it, which
//!   becomes `(__extend-computed! P (class x) {"m" f})` (#1355);
//! - `(reify P (m [this] ...) ...)` becomes `(__reify [P {"m" (fn ...)}] ...)`,
//!   a map from `:clojure.core/reify` to its methods, since natives drop the
//!   metadata of the values they return; a section for `Object` is ignored;
//! - `(reify clojure.lang.IReduceInit (reduce [this f init] ...))` takes the
//!   compiled program's expansion (`clojure_expand::macros::reify`), a host
//!   object the compiled core's `reduce` folds through its method (#1364).
//!
//! A method chooses the reified implementation of its receiver, then the
//! implementation of the type extended last among the receiver's types other
//! than `Object`, then the `Object` one. Types are tested by name with the
//! classes build-time `instance?` knows. A reified value is a map, so `map?`
//! is true of it, unlike on the JVM.

use crate::{Control, EvalError, Interp};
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

/// The fully qualified class a short type name stands for in the code
/// namespace, such as a record it declares or a class it imports, or `None`.
pub(crate) type ClassResolver<'r> = &'r dyn Fn(&str) -> Option<String>;

/// Expands the protocol macro `name` with arguments `args`, or `None` for
/// another name or a malformed form. A short type name that `resolve`
/// knows is extended by its full class name (#1267).
pub(crate) fn expand(
    name: &str,
    args: &[SForm],
    span: Span,
    resolve: ClassResolver<'_>,
) -> Option<SForm> {
    let build = Builder { span, resolve };
    match name {
        "defprotocol" => build.defprotocol(args),
        "extend-type" => build.extend_type(args),
        "extend-protocol" => build.extend_protocol(args),
        "extend" => build.extend(args),
        "reify" => build.reify(args),
        _ => None,
    }
}

impl Interp {
    /// Expands the protocol macro `name` with operands `args`: a `reify` the
    /// shared expander rewrites, `IReduceInit` or destructured parameters,
    /// takes its expansion, with locals from this interpreter's gensym
    /// counter, and any other call this module's [`expand`].
    ///
    /// # Errors
    ///
    /// A malformed form.
    pub(crate) fn expand_protocol_macro(
        &mut self,
        name: &str,
        args: &[SForm],
        span: Span,
    ) -> Result<SForm, Control> {
        if name == "reify" {
            let counter = self.gensym.clone();
            let mut gensym = |prefix: &str| format!("{prefix}{}", counter.next());
            if let Some(form) = clojure_expand::macros::reify::expand(name, args, span, &mut gensym)
            {
                return Ok(form);
            }
        }
        let resolve = |short: &str| self.imported_class(short).map(str::to_owned);
        expand(name, args, span, &resolve)
            .ok_or_else(|| Control::Err(EvalError::at(format!("forma malformada: {name}"), span)))
    }
}

/// Builds expansion forms at the span of the macro call.
struct Builder<'r> {
    span: Span,
    resolve: ClassResolver<'r>,
}

impl Builder<'_> {
    fn node(&self, form: Form) -> SForm {
        Spanned::new(form, self.span)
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

    /// `(do (def P) (def P (__protocol "P" (var P))) (def m (__protocol-method
    /// P "m")) ... P)`: the protocol is declared first, so its map can hold
    /// its Var (#1357).
    fn defprotocol(&self, args: &[SForm]) -> Option<SForm> {
        let (target, rest) = args.split_first()?;
        let Form::Symbol(name) = target.node.strip_meta() else {
            return None;
        };
        let protocol = self.node(Form::Symbol(Name::simple(name.name.clone())));
        let var = self.call("var", vec![protocol.clone()]);
        let mut forms = vec![
            self.call("def", vec![protocol.clone()]),
            self.call(
                "def",
                vec![
                    target.clone(),
                    self.call("__protocol", vec![self.text(&name.name), var]),
                ],
            ),
        ];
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

    /// `(__reify [P {"m" (fn ...)}] ...)`, with the class name string, such
    /// as `"clojure.lang.Counted"`, in place of `P` for a section of a core
    /// interface or of `Object` (#1366), which [`crate::reified`] dispatches.
    fn reify(&self, args: &[SForm]) -> Option<SForm> {
        let pairs = sections(args)
            .into_iter()
            .map(|(head, methods)| {
                let section = match core_interface(head) {
                    Some(class) => self.text(class),
                    None => head.clone(),
                };
                self.node(Form::Vector(vec![section, self.method_map(methods)]))
            })
            .collect();
        Some(self.call("__reify", pairs))
    }

    /// `(__extend! P 'T methods)`, with `T` resolved to its full class, or
    /// `(__extend-computed! P T methods)` for a type computed by a call (#1355).
    fn extension(&self, protocol: &SForm, class: &SForm, methods: SForm) -> SForm {
        if matches!(class.node.strip_meta(), Form::List(items) if !items.is_empty()) {
            let args = vec![protocol.clone(), class.clone(), methods];
            return self.call("__extend-computed!", args);
        }
        let resolved = match class.node.strip_meta() {
            Form::Symbol(name) if name.ns.is_none() => (self.resolve)(&name.name),
            _ => None,
        };
        let class = resolved.map_or_else(|| class.clone(), |full| self.node(Form::sym(&full)));
        let quoted = self.call("quote", vec![class]);
        self.call("__extend!", vec![protocol.clone(), quoted, methods])
    }

    /// `{"m" (fn ...) ...}` for method forms `(m [this] ...)` or
    /// `(m ([this] ...) ...)`. The arities of a method written in several
    /// forms, as `reify` and `deftype` write them, join one `fn` (#1365).
    fn method_map(&self, methods: &[SForm]) -> SForm {
        let mut grouped: Vec<(&str, Vec<SForm>)> = Vec::new();
        for (name, arities) in methods.iter().filter_map(method_arities) {
            match grouped.iter_mut().find(|(known, _)| *known == name) {
                Some((_, all)) => all.extend(arities),
                None => grouped.push((name, arities)),
            }
        }
        let entries = grouped
            .into_iter()
            .map(|(name, arities)| {
                // Core-qualified: a namespace may exclude `fn` (#1296).
                let mut function =
                    vec![self.node(Form::Symbol(Name::qualified("clojure.core", "fn")))];
                function.extend(arities);
                (self.text(name), self.list(function))
            })
            .collect();
        self.node(Form::Map(entries))
    }
}

/// The name and the `([params] body...)` arities of the method form
/// `(m [params] body...)` or `(m ([params] body...) ...)`, or `None` for
/// another shape.
fn method_arities(method: &SForm) -> Option<(&str, Vec<SForm>)> {
    let Form::List(items) = method.node.strip_meta() else {
        return None;
    };
    let (name, tail) = items.split_first()?;
    let Form::Symbol(name) = name.node.strip_meta() else {
        return None;
    };
    let arities = match tail.first().map(|first| first.node.strip_meta()) {
        Some(Form::Vector(_)) => vec![Spanned::new(Form::List(tail.to_vec()), method.span)],
        _ => tail.to_vec(),
    };
    Some((name.name.as_str(), arities))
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
pub(crate) fn sections(forms: &[SForm]) -> Vec<(&SForm, &[SForm])> {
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

/// The `clojure.lang` interfaces whose `reify` methods the interpreter
/// dispatches ([`crate::reified`]).
const CORE_INTERFACES: [&str; 8] = [
    "clojure.lang.Fn",
    "clojure.lang.Counted",
    "clojure.lang.ILookup",
    "clojure.lang.Indexed",
    "clojure.lang.Seqable",
    "clojure.lang.IFn",
    "clojure.lang.IDeref",
    "clojure.lang.IHashEq",
];

/// The class name of the core interface or `Object` that a `reify` section
/// head names, with or without its package, or `None` for a protocol.
fn core_interface(head: &SForm) -> Option<&'static str> {
    let Form::Symbol(name) = head.node.strip_meta() else {
        return None;
    };
    if name.ns.is_some() {
        return None;
    }
    if matches!(name.name.as_str(), "Object" | "java.lang.Object") {
        return Some("java.lang.Object");
    }
    let short = name
        .name
        .strip_prefix("clojure.lang.")
        .unwrap_or(&name.name);
    CORE_INTERFACES
        .iter()
        .copied()
        .find(|full| full.strip_prefix("clojure.lang.") == Some(short))
}

#[cfg(test)]
#[path = "../tests/unit/protocols/mod.rs"]
mod tests;
