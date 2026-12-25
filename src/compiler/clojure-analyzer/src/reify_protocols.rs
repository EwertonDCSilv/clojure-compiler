//! `reify` of program protocols in compiled code (#1365).
//!
//! The JVM compiles each `reify` to an anonymous class whose methods close
//! over the enclosing locals. Natively, protocol dispatch keys on the class of
//! a host object, so [`lower`] gives each `reify` whose every section names a
//! protocol the program defines, or a `clojure.lang` interface or `Object`
//! method of [`crate::core_interfaces`] (#1366), a `deftype*` of its own
//! ([`crate::deftypes`]), declared before the top-level form that holds it.
//! The type's fields are the vector of the method functions and the object's
//! metadata; each method arity calls its function with the receiver and the
//! arguments, an interface method under the name of its core capability:
//!
//! ```text
//! (deftype* ns/reify__0 ns$reify__0 [__cljn-reify-methods __cljn-reify-meta]
//!   :implements [P clojure.lang.Counted]
//!   (m [p0 p1] ((clojure.core/nth __cljn-reify-methods 0) p0 p1))
//!   (-count [p0] ((clojure.core/nth __cljn-reify-methods 1) p0))
//!   (-meta [p0] __cljn-reify-meta)
//!   (-with-meta [p0 p1] (clojure.core/__cljn-host-object (quote ns$reify__0) [[__cljn-reify-methods p1]])))
//! ...
//! (reify__0. [(fn* ([this a] body...)) (fn* ([this] body...))] nil)
//! ```
//!
//! As on the JVM, every reified object implements `IObj`: `with-meta` gives a
//! copy with other metadata. A new object has none, where the JVM gives it the
//! `reify` form's `:line` and `:column`.
//!
//! The functions stay where the `reify` was, so they capture its locals, and
//! the arities of a method written in several forms join one function. Each
//! `reify` site gets its own class, `munged.ns$reify__N`, as on the JVM.
//! A `reify` with another section, such as `java.lang.Runnable` or
//! `clojure.lang.IPersistentCollection` (#876), with a method its protocol or
//! interface does not declare or with a destructured parameter stays
//! unchanged, and the analyzer reports it. Quoted data and `defmacro` bodies, which the bootstrap interpreter
//! evaluates, are not rewritten.

use crate::core_interfaces::{self, META, WITH_META};
use crate::extend_maps::{protocol_arities, ProtocolArities};
use crate::top_level::form_ns;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use std::collections::HashMap;

/// The field of a reified type: the vector of its method functions.
const METHODS_FIELD: &str = "__cljn-reify-methods";

/// The field of a reified type that holds its metadata.
const META_FIELD: &str = "__cljn-reify-meta";

/// What the current section of a `reify` names.
#[derive(Clone, Copy)]
enum Section<'p> {
    /// A program protocol, with its methods' declared arities.
    Protocol(&'p HashMap<String, Vec<usize>>),
    /// A `clojure.lang` interface or `Object`, by its short name.
    Interface(&'static str),
}

/// One method of a `reify`: its name and the `[params] body...` tail of each
/// arity, in source order.
struct Method<'a> {
    /// The method name.
    name: &'a str,
    /// Each arity's parameter vector, receiver first, and body.
    arities: Vec<(&'a [SForm], &'a [SForm])>,
}

/// A supported `reify`: its protocol symbols and its methods.
struct Reified<'a> {
    /// The protocol symbols, as written.
    protocols: Vec<&'a SForm>,
    /// The methods, each name once.
    methods: Vec<Method<'a>>,
}

/// Rewrites every supported `reify` of `forms`, declaring its type before the
/// top-level form that holds it.
pub(crate) fn lower(forms: &[SForm]) -> Vec<SForm> {
    let mut lowering = Lowering {
        protocols: protocol_arities(forms),
        ns: String::from("user"),
        counter: 0,
        hoisted: Vec::new(),
    };
    let mut out = Vec::with_capacity(forms.len());
    for form in forms {
        if let Some(ns) = form_ns(form) {
            lowering.ns = ns;
        }
        let rewritten = lowering.rewrite(form);
        out.append(&mut lowering.hoisted);
        out.push(rewritten);
    }
    out
}

/// The state of [`lower`] across the top-level forms.
struct Lowering {
    /// The program's protocols, by short name.
    protocols: ProtocolArities,
    /// The namespace of the current top-level form.
    ns: String,
    /// The next `reify__N` number.
    counter: usize,
    /// The type declarations the current top-level form needs.
    hoisted: Vec<SForm>,
}

impl Lowering {
    /// `form` with each supported `reify` in it replaced, innermost first.
    fn rewrite(&mut self, form: &SForm) -> SForm {
        let node = match &form.node {
            Form::List(items) if is_opaque(items) => return form.clone(),
            Form::List(items) => {
                let items: Vec<SForm> = items.iter().map(|item| self.rewrite(item)).collect();
                match self.reify(&items, form.span) {
                    Some(constructed) => return constructed,
                    None => Form::List(items),
                }
            }
            Form::Vector(items) => Form::Vector(self.rewrite_all(items)),
            Form::Set(items) => Form::Set(self.rewrite_all(items)),
            Form::Map(entries) => Form::Map(
                entries
                    .iter()
                    .map(|(k, v)| (self.rewrite(k), self.rewrite(v)))
                    .collect(),
            ),
            Form::Meta { meta, form: inner } => Form::Meta {
                meta: meta.clone(),
                form: Box::new(self.rewrite(inner)),
            },
            _ => return form.clone(),
        };
        Spanned::new(node, form.span)
    }

    /// Each of `items`, rewritten.
    fn rewrite_all(&mut self, items: &[SForm]) -> Vec<SForm> {
        items.iter().map(|item| self.rewrite(item)).collect()
    }

    /// The constructor call that replaces the call `items`, when it is a
    /// supported `reify`, after declaring its type.
    fn reify(&mut self, items: &[SForm], span: Span) -> Option<SForm> {
        let (head, args) = items.split_first()?;
        let is_reify = matches!(head.node.strip_meta(), Form::Symbol(n)
            if n.name == "reify" && n.ns.as_deref().is_none_or(|ns| ns == "clojure.core"));
        if !is_reify {
            return None;
        }
        let reified = parse(args, &self.protocols)?;
        let name = format!("reify__{}", self.counter);
        self.counter += 1;
        let class = format!("{}${name}", self.ns.replace('-', "_"));
        let tag = Name::qualified(&self.ns, &name);
        self.hoisted.push(declaration(&reified, tag, &class, span));
        Some(construction(&reified, &name, span))
    }
}

/// Whether the call `items` is quoted data or a `defmacro`, which the
/// interpreter evaluates as written.
fn is_opaque(items: &[SForm]) -> bool {
    matches!(items.first().map(|head| head.node.strip_meta()), Some(Form::Symbol(n))
        if n.ns.is_none() && matches!(n.name.as_str(), "quote" | "defmacro"))
}

/// The protocols and methods of the `reify` operands `args`, or `None` unless
/// every section names a program protocol or a core interface that declares
/// each of its methods with that arity.
fn parse<'a>(args: &'a [SForm], protocols: &'a ProtocolArities) -> Option<Reified<'a>> {
    let mut reified = Reified {
        protocols: Vec::new(),
        methods: Vec::new(),
    };
    let mut current = None;
    for arg in args {
        match arg.node.strip_meta() {
            Form::Symbol(name) => {
                current = Some(section(&name.name, protocols)?);
                reified.protocols.push(arg);
            }
            Form::List(method) => add_method(&mut reified.methods, method, current?)?,
            _ => return None,
        }
    }
    (!reified.protocols.is_empty()).then_some(reified)
}

/// What the section head `name` names: a core interface written with its
/// `clojure.lang.` or `java.lang.` package, else a program protocol by its
/// short name, else a core interface by its short name.
fn section<'p>(name: &str, protocols: &'p ProtocolArities) -> Option<Section<'p>> {
    let packaged = name.starts_with("clojure.lang.") || name.starts_with("java.lang.");
    let short = name.rsplit('.').next()?;
    let protocol = (!packaged).then(|| protocols.get(short)).flatten();
    protocol
        .map(Section::Protocol)
        .or_else(|| core_interfaces::interface(name).map(Section::Interface))
}

/// The name of the method `name` with `params` parameters in `section`: the
/// protocol method itself when its protocol declares that arity, or the core
/// capability that implements the interface method.
fn method_name<'a>(section: Section<'_>, name: &'a str, params: usize) -> Option<&'a str> {
    match section {
        Section::Protocol(declared) => declared.get(name)?.contains(&params).then_some(name),
        Section::Interface(interface) => core_interfaces::capability(interface, name, params),
    }
}

/// Adds the method form `method` of `section` to `methods`, joining the
/// arities of one name, when [`method_name`] names it and its parameters are
/// symbols.
fn add_method<'a>(
    methods: &mut Vec<Method<'a>>,
    method: &'a [SForm],
    section: Section<'_>,
) -> Option<()> {
    let [name, params, body @ ..] = method else {
        return None;
    };
    let (Form::Symbol(name), Form::Vector(params)) =
        (name.node.strip_meta(), params.node.strip_meta())
    else {
        return None;
    };
    let simple = params
        .iter()
        .all(|p| matches!(p.node.strip_meta(), Form::Symbol(s) if s.ns.is_none() && s.name != "&"));
    (name.ns.is_none() && simple).then_some(())?;
    let name = method_name(section, &name.name, params.len())?;
    let arity = (params.as_slice(), body);
    match methods.iter_mut().find(|m| m.name == name) {
        Some(known) => known.arities.push(arity),
        None => methods.push(Method {
            name,
            arities: vec![arity],
        }),
    }
    Some(())
}

/// `(deftype* tag class [__cljn-reify-methods] :implements [P ...] stubs...)`,
/// with one stub per method arity that calls the method's function.
fn declaration(reified: &Reified<'_>, tag: Name, class: &str, span: Span) -> SForm {
    let node = |form: Form| Spanned::new(form, span);
    let mut items = vec![
        node(Form::sym("deftype*")),
        node(Form::Symbol(tag)),
        node(Form::sym(class)),
        node(Form::Vector(vec![
            node(Form::sym(METHODS_FIELD)),
            node(Form::sym(META_FIELD)),
        ])),
        node(Form::Keyword(Name::simple("implements"))),
        node(Form::Vector(
            reified.protocols.iter().map(|&p| p.clone()).collect(),
        )),
    ];
    for (index, method) in reified.methods.iter().enumerate() {
        for (params, _) in &method.arities {
            items.push(stub(method.name, index, params.len(), span));
        }
    }
    items.extend(metadata_methods(class, span));
    node(Form::List(items))
}

/// The metadata methods every reified object has, as the JVM's `reify`
/// implements `IObj`: `(-meta [p0] __cljn-reify-meta)` and a `-with-meta`
/// that copies the object of `class` with other metadata.
fn metadata_methods(class: &str, span: Span) -> [SForm; 2] {
    let node = |form: Form| Spanned::new(form, span);
    let sym = |text: &str| node(Form::sym(text));
    let copy = node(Form::List(vec![
        node(Form::Symbol(Name::qualified(
            "clojure.core",
            "__cljn-host-object",
        ))),
        node(Form::List(vec![sym("quote"), sym(class)])),
        node(Form::Vector(vec![node(Form::Vector(vec![
            sym(METHODS_FIELD),
            sym("p1"),
        ]))])),
    ]));
    [
        node(Form::List(vec![
            sym(META),
            node(Form::Vector(vec![sym("p0")])),
            sym(META_FIELD),
        ])),
        node(Form::List(vec![
            sym(WITH_META),
            node(Form::Vector(vec![sym("p0"), sym("p1")])),
            copy,
        ])),
    ]
}

/// `(m [p0 ... pn] ((clojure.core/nth __cljn-reify-methods index) p0 ... pn))`
/// for a method of `count` parameters, receiver included.
fn stub(name: &str, index: usize, count: usize, span: Span) -> SForm {
    let node = |form: Form| Spanned::new(form, span);
    let params: Vec<SForm> = (0..count)
        .map(|i| node(Form::sym(&format!("p{i}"))))
        .collect();
    let function = node(Form::List(vec![
        node(Form::Symbol(Name::qualified("clojure.core", "nth"))),
        node(Form::sym(METHODS_FIELD)),
        node(Form::Int(index as i64)),
    ]));
    let call = std::iter::once(function)
        .chain(params.iter().cloned())
        .collect();
    node(Form::List(vec![
        node(Form::sym(name)),
        node(Form::Vector(params)),
        node(Form::List(call)),
    ]))
}

/// `(reify__N. [(fn* ([params] body...) ...) ...])`: the type's constructor
/// called with one function per method, in declaration order.
fn construction(reified: &Reified<'_>, name: &str, span: Span) -> SForm {
    let node = |form: Form| Spanned::new(form, span);
    let functions = reified
        .methods
        .iter()
        .map(|method| {
            let arities = method.arities.iter().map(|(params, body)| {
                let mut arity = vec![node(Form::Vector(params.to_vec()))];
                arity.extend(body.iter().cloned());
                node(Form::List(arity))
            });
            node(Form::List(
                std::iter::once(node(Form::sym("fn*")))
                    .chain(arities)
                    .collect(),
            ))
        })
        .collect();
    node(Form::List(vec![
        node(Form::sym(&format!("{name}."))),
        node(Form::Vector(functions)),
        node(Form::Nil),
    ]))
}

#[cfg(test)]
#[path = "../tests/unit/reify_protocols/mod.rs"]
mod tests;
