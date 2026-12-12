//! `deftype` with inline protocol implementations (issue #433).
//!
//! A `deftype` instance is a host object whose class is the JVM class name of
//! the type, `munged.ns.Name`, and whose slot 0 holds the vector of field
//! values. Host objects compare by identity and are not maps, as JVM deftype
//! instances are, and protocol dispatch keys on the class symbol. [`lower`]
//! rewrites each top-level
//! `(deftype Name [fields] Proto (method [this args] body) ...)` as:
//!
//! ```text
//! (defn __cljn-new-Name [fields] (clojure.core/__cljn-host-object (quote ns.Name) [[fields]]))
//! (defn ->Name [fields] (__cljn-new-Name fields))
//! (extend-type ns.Name Proto (method [p0 p1] (let [field (nth (slot p0 0) i) ... this p0 args p1] body)))
//! ```
//!
//! Every `(Name. args)` and `(ns.Name. args)` outside quoted data calls the
//! internal constructor, so it keeps working after
//! `(ns-unmap *ns* '->Name)`. That top-level call, as Ring writes it, is a
//! build-time operation: the factory is not generated and the call is dropped.
//!
//! A `deftype` with options, mutable fields (any field metadata) or a malformed
//! method stays unexpanded and the analyzer reports it.

use crate::records::method_with_fields;
use crate::top_level::form_ns;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use std::collections::{HashMap, HashSet};

/// One supported `deftype`.
struct TypeDecl<'a> {
    /// Namespace of the declaration.
    ns: String,
    /// Short type name.
    name: String,
    /// The field symbols.
    fields: &'a [SForm],
    /// Protocol names and method forms after the fields.
    specs: &'a [SForm],
    /// The whole form's span.
    span: Span,
}

impl TypeDecl<'_> {
    /// The JVM class name, `munged.ns.Name`.
    fn class(&self) -> String {
        format!("{}.{}", self.ns.replace('-', "_"), self.name)
    }

    /// The internal constructor name, unqualified.
    fn constructor(&self) -> String {
        format!("__cljn-new-{}", self.name)
    }
}

/// `forms` with every supported `deftype` lowered, its dot constructors
/// rewritten and its factory unmaps applied, and the table from each type's
/// short name to its class name.
pub(crate) fn lower(forms: &[SForm]) -> (Vec<SForm>, HashMap<String, String>) {
    let decls = declarations(forms);
    if decls.is_empty() {
        return (forms.to_vec(), HashMap::new());
    }
    let unmapped = unmapped_factories(forms, &decls);
    let constructors = constructor_table(&decls);
    let mut out = Vec::with_capacity(forms.len() + 2 * decls.len());
    let mut pending = decls.iter().peekable();
    let mut ns = String::from("user");
    for form in forms {
        if let Some(name) = form_ns(form) {
            ns = name;
        } else if is_factory_unmap(form, &ns, &unmapped) {
            continue;
        }
        if let Some(located) = pending.next_if(|d| std::ptr::eq(d.span_form, form)) {
            let decl = &located.decl;
            let key = (decl.ns.clone(), decl.name.clone());
            let lowered = lower_one(decl, !unmapped.contains(&key));
            out.extend(
                lowered
                    .iter()
                    .map(|f| rewrite_constructors(f, &constructors)),
            );
            continue;
        }
        out.push(rewrite_constructors(form, &constructors));
    }
    let types = decls
        .iter()
        .map(|d| (d.decl.name.clone(), d.decl.class()))
        .collect();
    (out, types)
}

/// A supported declaration and the top-level form it came from.
struct Located<'a> {
    span_form: &'a SForm,
    decl: TypeDecl<'a>,
}

/// The supported `deftype` forms of `forms`, in order, with their namespaces.
fn declarations(forms: &[SForm]) -> Vec<Located<'_>> {
    let mut ns = String::from("user");
    let mut out = Vec::new();
    for form in forms {
        if let Some(name) = form_ns(form) {
            ns = name;
        } else if let Some(decl) = parse(form, &ns) {
            out.push(Located {
                span_form: form,
                decl,
            });
        }
    }
    out
}

/// Parses `(deftype Name [fields] specs...)` without options or field metadata.
fn parse<'a>(form: &'a SForm, ns: &str) -> Option<TypeDecl<'a>> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    let [head, name, fields, specs @ ..] = items.as_slice() else {
        return None;
    };
    let is_deftype =
        matches!(head.node.strip_meta(), Form::Symbol(n) if n.ns.is_none() && n.name == "deftype");
    let Form::Symbol(name) = name.node.strip_meta() else {
        return None;
    };
    let Form::Vector(fields) = &fields.node else {
        return None;
    };
    let plain_fields = fields
        .iter()
        .all(|f| matches!(&f.node, Form::Symbol(n) if n.ns.is_none()));
    let plain_specs = specs.iter().all(|s| match s.node.strip_meta() {
        Form::Symbol(_) => true,
        Form::List(method) => method.len() >= 2,
        _ => false,
    });
    (is_deftype && name.ns.is_none() && plain_fields && plain_specs).then(|| TypeDecl {
        ns: ns.to_string(),
        name: name.name.clone(),
        fields,
        specs,
        span: form.span,
    })
}

/// The `(ns, Name)` of each declared type whose `->Name` factory a top-level
/// `(ns-unmap *ns* '->Name)` in the same namespace removes.
fn unmapped_factories(forms: &[SForm], decls: &[Located<'_>]) -> HashSet<(String, String)> {
    let declared: HashSet<(String, String)> = decls
        .iter()
        .map(|d| (d.decl.ns.clone(), d.decl.name.clone()))
        .collect();
    let mut ns = String::from("user");
    let mut out = HashSet::new();
    for form in forms {
        if let Some(name) = form_ns(form) {
            ns = name;
        } else if let Some(name) = unmapped_name(form).and_then(|n| n.strip_prefix("->")) {
            let key = (ns.clone(), name.to_string());
            if declared.contains(&key) {
                out.insert(key);
            }
        }
    }
    out
}

/// The symbol name `sym` of a top-level `(ns-unmap *ns* 'sym)`, or `None`.
fn unmapped_name(form: &SForm) -> Option<&str> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    let [head, target, quoted] = items.as_slice() else {
        return None;
    };
    let is_unmap = matches!(head.node.strip_meta(), Form::Symbol(n) if n.name == "ns-unmap");
    let is_current =
        matches!(target.node.strip_meta(), Form::Symbol(n) if n.ns.is_none() && n.name == "*ns*");
    let Form::List(quote) = quoted.node.strip_meta() else {
        return None;
    };
    match quote.as_slice() {
        [q, sym]
            if is_unmap
                && is_current
                && matches!(&q.node, Form::Symbol(n) if n.name == "quote") =>
        {
            match sym.node.strip_meta() {
                Form::Symbol(n) if n.ns.is_none() => Some(&n.name),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Whether `form`, in namespace `ns`, is an unmap that [`unmapped_factories`]
/// applied.
fn is_factory_unmap(form: &SForm, ns: &str, unmapped: &HashSet<(String, String)>) -> bool {
    unmapped_name(form)
        .and_then(|n| n.strip_prefix("->"))
        .is_some_and(|name| unmapped.contains(&(ns.to_string(), name.to_string())))
}

/// Each `Name.` and `class.` constructor symbol, mapped to the qualified
/// internal constructor.
fn constructor_table(decls: &[Located<'_>]) -> HashMap<String, Name> {
    let mut table = HashMap::new();
    for Located { decl, .. } in decls {
        let target = Name::qualified(decl.ns.clone(), decl.constructor());
        table.insert(format!("{}.", decl.name), target.clone());
        table.insert(format!("{}.", decl.class()), target);
    }
    table
}

/// `form` with every constructor call in `table` rewritten, quoted data aside.
fn rewrite_constructors(form: &SForm, table: &HashMap<String, Name>) -> SForm {
    let span = form.span;
    let node = match &form.node {
        Form::List(items) if is_quote(items) => return form.clone(),
        Form::List(items) => Form::List(rewrite_call(items, table)),
        Form::Vector(items) => Form::Vector(rewrite_all(items, table)),
        Form::Set(items) => Form::Set(rewrite_all(items, table)),
        Form::Map(pairs) => Form::Map(
            pairs
                .iter()
                .map(|(k, v)| {
                    (
                        rewrite_constructors(k, table),
                        rewrite_constructors(v, table),
                    )
                })
                .collect(),
        ),
        Form::Meta { meta, form: inner } => Form::Meta {
            meta: meta.clone(),
            form: Box::new(rewrite_constructors(inner, table)),
        },
        other => other.clone(),
    };
    Spanned::new(node, span)
}

/// The items of a call, its head replaced when it is a known constructor.
fn rewrite_call(items: &[SForm], table: &HashMap<String, Name>) -> Vec<SForm> {
    let mut out = rewrite_all(items, table);
    if let Some(Form::Symbol(head)) = items.first().map(|h| &h.node) {
        if let Some(target) = head.ns.is_none().then(|| table.get(&head.name)).flatten() {
            out[0] = Spanned::new(Form::Symbol(target.clone()), items[0].span);
        }
    }
    out
}

/// Every item of `items`, rewritten.
fn rewrite_all(items: &[SForm], table: &HashMap<String, Name>) -> Vec<SForm> {
    items
        .iter()
        .map(|item| rewrite_constructors(item, table))
        .collect()
}

/// Whether `items` is a `(quote form)` call.
fn is_quote(items: &[SForm]) -> bool {
    matches!(items.first().map(|h| &h.node), Some(Form::Symbol(n)) if n.ns.is_none() && n.name == "quote")
}

/// The constructor, the factory when `with_factory`, and the protocol
/// implementations of `decl`.
fn lower_one(decl: &TypeDecl<'_>, with_factory: bool) -> Vec<SForm> {
    let b = Builder { span: decl.span };
    let fields = decl.fields.to_vec();
    let object = b.list(vec![
        b.core("__cljn-host-object"),
        b.list(vec![b.sym("quote"), b.sym(&decl.class())]),
        b.vector(vec![b.vector(fields.clone())]),
    ]);
    let mut out = vec![b.defn(&decl.constructor(), fields.clone(), object)];
    if with_factory {
        let mut call = vec![b.sym(&decl.constructor())];
        call.extend(fields.iter().cloned());
        out.push(b.defn(&format!("->{}", decl.name), fields.clone(), b.list(call)));
    }
    if !decl.specs.is_empty() {
        out.push(implementations(decl, &b));
    }
    out
}

/// `(extend-type class specs...)`, each method binding the fields by name.
fn implementations(decl: &TypeDecl<'_>, b: &Builder) -> SForm {
    let read = |index: usize, _name: &Name, this: &SForm, span: Span| {
        let b = Builder { span };
        let fields = b.list(vec![
            b.core("__cljn-host-object-slot"),
            this.clone(),
            b.int(0),
        ]);
        b.list(vec![b.core("nth"), fields, b.int(index as i64)])
    };
    let mut items = vec![b.sym("extend-type"), b.sym(&decl.class())];
    for spec in decl.specs {
        match spec.node.strip_meta() {
            Form::List(method) => items.push(
                method_with_fields(method, decl.fields, decl.span, &read)
                    .unwrap_or_else(|| spec.clone()),
            ),
            _ => items.push(spec.clone()),
        }
    }
    b.list(items)
}

/// E0100 for a `deftype` that [`lower`] left unexpanded.
pub(crate) fn unsupported(span: Span) -> clojure_diagnostics::Diagnostic {
    crate::primitives::unsupported(
        "deftype não suportado: só campos sem metadata e protocolos com métodos inline",
        span,
    )
}

/// Form builders at one span.
struct Builder {
    span: Span,
}

impl Builder {
    /// Unqualified symbol.
    fn sym(&self, text: &str) -> SForm {
        Spanned::new(Form::sym(text), self.span)
    }

    /// `clojure.core`-qualified symbol.
    fn core(&self, text: &str) -> SForm {
        Spanned::new(
            Form::Symbol(Name::qualified("clojure.core", text)),
            self.span,
        )
    }

    /// Integer literal.
    fn int(&self, value: i64) -> SForm {
        Spanned::new(Form::Int(value), self.span)
    }

    /// List form.
    fn list(&self, items: Vec<SForm>) -> SForm {
        Spanned::new(Form::List(items), self.span)
    }

    /// Vector form.
    fn vector(&self, items: Vec<SForm>) -> SForm {
        Spanned::new(Form::Vector(items), self.span)
    }

    /// `(defn name [params] body)`.
    fn defn(&self, name: &str, params: Vec<SForm>, body: SForm) -> SForm {
        self.list(vec![
            self.sym("defn"),
            self.sym(name),
            self.vector(params),
            body,
        ])
    }
}

#[cfg(test)]
#[path = "../tests/unit/deftypes/mod.rs"]
mod tests;
