//! `reify` of program protocols in compiled code (#1365).
//!
//! The JVM compiles each `reify` to an anonymous class whose methods close
//! over the enclosing locals. Natively, protocol dispatch keys on the class of
//! a host object, so [`lower`] gives each `reify` whose every section names a
//! protocol the program defines a `deftype*` of its own ([`crate::deftypes`]),
//! declared before the top-level form that holds it. The type's only field is
//! the vector of the method functions, and each method arity calls its
//! function with the receiver and the arguments:
//!
//! ```text
//! (deftype* ns/reify__0 ns$reify__0 [__cljn-reify-methods] :implements [P]
//!   (m [p0 p1] ((clojure.core/nth __cljn-reify-methods 0) p0 p1)))
//! ...
//! (reify__0. [(fn* ([this a] body...))])
//! ```
//!
//! The functions stay where the `reify` was, so they capture its locals, and
//! the arities of a method written in several forms join one function. Each
//! `reify` site gets its own class, `munged.ns$reify__N`, as on the JVM.
//! A `reify` with a section that is not a program protocol, such as `Object`
//! or a `clojure.lang` interface, with a method its protocol does not declare
//! or with a destructured parameter stays unchanged, and the analyzer reports
//! it. Quoted data and `defmacro` bodies, which the bootstrap interpreter
//! evaluates, are not rewritten.

use crate::extend_maps::{protocol_arities, ProtocolArities};
use crate::top_level::form_ns;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// The field of a reified type: the vector of its method functions.
const METHODS_FIELD: &str = "__cljn-reify-methods";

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
/// every section names a program protocol that declares each of its methods
/// with that arity.
fn parse<'a>(args: &'a [SForm], protocols: &ProtocolArities) -> Option<Reified<'a>> {
    let mut reified = Reified {
        protocols: Vec::new(),
        methods: Vec::new(),
    };
    let mut current = None;
    for arg in args {
        match arg.node.strip_meta() {
            Form::Symbol(name) => {
                let short = name.name.rsplit('.').next()?;
                current = Some(protocols.get(short)?);
                reified.protocols.push(arg);
            }
            Form::List(method) => add_method(&mut reified.methods, method, current?)?,
            _ => return None,
        }
    }
    (!reified.protocols.is_empty()).then_some(reified)
}

/// Adds the method form `method` to `methods`, joining the arities of one
/// name, when `declared`, its protocol's methods, has that name and arity and
/// its parameters are symbols.
fn add_method<'a>(
    methods: &mut Vec<Method<'a>>,
    method: &'a [SForm],
    declared: &std::collections::HashMap<String, Vec<usize>>,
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
    let declared_arity = declared.get(&name.name)?.contains(&params.len());
    (name.ns.is_none() && simple && declared_arity).then_some(())?;
    let arity = (params.as_slice(), body);
    match methods.iter_mut().find(|m| m.name == name.name) {
        Some(known) => known.arities.push(arity),
        None => methods.push(Method {
            name: &name.name,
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
        node(Form::Vector(vec![node(Form::sym(METHODS_FIELD))])),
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
    node(Form::List(items))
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
    ]))
}

#[cfg(test)]
#[path = "../tests/unit/reify_protocols/mod.rs"]
mod tests;
