//! `deftype` with inline protocol implementations (issue #433).
//!
//! A `deftype` instance is a host object whose class is the JVM class name of
//! the type, `munged.ns.Name`, and whose slot `i` holds field `i` (#1387). A
//! mutable field binds the instance itself under a marker that names its
//! slot, so a method reads and writes the slot in place
//! ([`crate::mutable_fields`]). Host objects compare by identity and are not maps, as JVM deftype
//! instances are, and protocol dispatch keys on the class symbol. [`lower`]
//! rewrites each top-level
//! `(deftype Name [fields] Proto (method [this args] body) ...)` as:
//!
//! ```text
//! (defn __cljn-new-Name [fields] (clojure.core/__cljn-host-object (quote ns.Name) [fields]))
//! (defn ->Name [fields] (__cljn-new-Name fields))
//! (extend-type ns.Name Proto (method [p0 p1] (let [field (slot p0 i) ... this p0 args p1] body)))
//! ```
//!
//! Local, imported, and qualified deftype dot constructors call the internal
//! constructor outside quoted data, including after
//! `(ns-unmap *ns* '->Name)`. That top-level call, as Ring writes it, is a
//! build-time operation: the factory is not generated and the call is dropped.
//!
//! The special form the JVM `deftype` macro emits,
//! `(deftype* ns/Name class [fields] :implements [interfaces] methods...)`, shares
//! this lowering (issue #731): its class is the one written, it gets no `->Name`
//! factory, as on the JVM, and its interfaces are not checked, so a method that
//! no protocol declares is reported by `extend-type`.
//!
//! Explicit receiver hints also allow external reads of immutable fields (#836).
//! Reference hints for String, InputStream, byte[] and Object[] leave fields boxed.
//! Long hints use the compiled core
//! coercion before field initialization or assignment (#798).
//! A `deftype` or `deftype*` with other options, unsupported field
//! metadata or a malformed method stays unexpanded and the analyzer reports it.

mod closeable;
mod fields;
mod interop;
mod lexical;

use crate::records::method_with_fields;
use crate::refers::{form_refers, NamespaceRefers};
use crate::top_level::form_ns;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use interop::DeftypeTable;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

/// One supported `deftype`.
struct TypeDecl<'a> {
    /// Namespace of the declaration.
    ns: String,
    /// Short type name.
    name: String,
    /// The JVM class name, `munged.ns.Name` unless `deftype*` names another.
    class: String,
    /// Whether the `->Name` factory is generated (`deftype`, not `deftype*`).
    factory: bool,
    /// The field symbols.
    fields: &'a [SForm],
    /// Protocol names and method forms after the fields.
    specs: Cow<'a, [SForm]>,
    /// The whole form's span.
    span: Span,
}

impl TypeDecl<'_> {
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
    let table = DeftypeTable::new(&decls);
    let mut out = Vec::with_capacity(forms.len() + 2 * decls.len());
    let mut pending = decls.iter().peekable();
    let mut ns = String::from("user");
    let mut refs = NamespaceRefers::default();
    for form in forms {
        if let Some(name) = form_ns(form) {
            ns = name;
            refs = form_refers(form);
        } else if is_factory_unmap(form, &ns, &unmapped) {
            continue;
        }
        let scope = table.scope(&ns, &refs.imports);
        if let Some(located) = pending.next_if(|d| std::ptr::eq(d.span_form, form)) {
            let decl = &located.decl;
            let key = (decl.ns.clone(), decl.name.clone());
            let lowered = lower_one(decl, decl.factory && !unmapped.contains(&key));
            out.extend(lowered.iter().map(|f| scope.rewrite(f)));
            continue;
        }
        out.push(scope.rewrite(form));
    }
    let types = decls
        .iter()
        .flat_map(|d| {
            [
                (d.decl.name.clone(), d.decl.class.clone()),
                (d.decl.class.clone(), d.decl.class.clone()),
            ]
        })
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
    let mut closeable_imported = false;
    for form in forms {
        if let Some(name) = form_ns(form) {
            ns = name;
            closeable_imported = closeable::imported(form);
        } else if let Some(decl) = parse(form, &ns, closeable_imported) {
            out.push(Located {
                span_form: form,
                decl,
            });
        }
    }
    out
}

/// Parses a supported `(deftype Name [fields] specs...)` or
/// `(deftype* ns/Name class [fields] :implements [interfaces] methods...)`.
fn parse<'a>(form: &'a SForm, ns: &str, closeable_imported: bool) -> Option<TypeDecl<'a>> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    let (head, rest) = items.split_first()?;
    match head.node.strip_meta() {
        Form::Symbol(n) if n.ns.is_none() && n.name == "deftype" => {
            parse_deftype(rest, ns, form.span, closeable_imported)
        }
        Form::Symbol(n) if n.ns.is_none() && n.name == "deftype*" => parse_star(rest, form.span),
        _ => None,
    }
}

/// The operands of `(deftype Name [fields] specs...)`.
fn parse_deftype<'a>(
    rest: &'a [SForm],
    ns: &str,
    span: Span,
    closeable_imported: bool,
) -> Option<TypeDecl<'a>> {
    let [name, fields, specs @ ..] = rest else {
        return None;
    };
    let Form::Symbol(name) = name.node.strip_meta() else {
        return None;
    };
    let plain_specs = specs.iter().all(|s| match s.node.strip_meta() {
        Form::Symbol(_) => true,
        Form::List(method) => method.len() >= 2,
        _ => false,
    });
    (name.ns.is_none() && plain_specs).then_some(())?;
    Some(TypeDecl {
        ns: ns.to_string(),
        name: name.name.clone(),
        class: format!("{}.{}", ns.replace('-', "_"), name.name),
        factory: true,
        fields: supported_fields(fields)?,
        specs: closeable::normalize(specs, closeable_imported)?,
        span,
    })
}

/// The operands of `(deftype* ns/Name class [fields] :implements [interfaces]
/// methods...)`.
fn parse_star(rest: &[SForm], span: Span) -> Option<TypeDecl<'_>> {
    let [tag, class, fields, implements, interfaces, methods @ ..] = rest else {
        return None;
    };
    let (Form::Symbol(tag), Form::Symbol(class)) = (tag.node.strip_meta(), class.node.strip_meta())
    else {
        return None;
    };
    let is_implements = matches!(implements.node.strip_meta(), Form::Keyword(k) if k.ns.is_none() && k.name == "implements");
    let interfaces_ok = matches!(interfaces.node.strip_meta(), Form::Vector(items) if items.iter().all(|i| matches!(i.node.strip_meta(), Form::Symbol(_))));
    let methods_ok = methods
        .iter()
        .all(|m| matches!(m.node.strip_meta(), Form::List(items) if items.len() >= 2));
    (is_implements && interfaces_ok && methods_ok && class.ns.is_none()).then_some(())?;
    Some(TypeDecl {
        ns: tag.ns.clone()?,
        name: tag.name.clone(),
        class: class.name.clone(),
        factory: false,
        fields: supported_fields(fields)?,
        specs: Cow::Borrowed(methods),
        span,
    })
}

/// Field symbols with the supported type and mutability metadata.
fn supported_fields(fields: &SForm) -> Option<&[SForm]> {
    let Form::Vector(fields) = &fields.node else {
        return None;
    };
    fields
        .iter()
        .all(|field| crate::mutable_fields::declaration(field).is_some())
        .then_some(fields.as_slice())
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

/// The constructor, the factory when `with_factory`, and the protocol
/// implementations of `decl`.
fn lower_one(decl: &TypeDecl<'_>, with_factory: bool) -> Vec<SForm> {
    let b = Builder { span: decl.span };
    let fields: Vec<_> = decl
        .fields
        .iter()
        .map(|field| Spanned::new(field.node.strip_meta().clone(), field.span))
        .collect();
    let values = decl
        .fields
        .iter()
        .zip(&fields)
        .map(|(field, plain)| field_value(field, plain, &b))
        .collect();
    let object = b.list(vec![
        b.core("__cljn-host-object"),
        b.list(vec![b.sym("quote"), b.sym(&decl.class)]),
        b.vector(values),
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

/// Coerces a constructor operand before storing it in its slot.
fn field_value(field: &SForm, plain: &SForm, b: &Builder) -> SForm {
    // INVARIANT: only declarations accepted by supported_fields reach lowering.
    let policy = crate::mutable_fields::declaration(field).expect("validated deftype field");
    match policy.kind.coercion() {
        Some(name) => b.list(vec![b.core(name), plain.clone()]),
        None => plain.clone(),
    }
}

/// `(extend-type class specs...)`, each method binding the fields by name:
/// an immutable field to its slot's value, a mutable one to the instance
/// itself, whose marked binding reads and writes the slot (#1387).
fn implementations(decl: &TypeDecl<'_>, b: &Builder) -> SForm {
    let mutable: Vec<bool> = decl
        .fields
        .iter()
        .map(|field| crate::mutable_fields::declaration(field).is_some_and(|p| p.mutable))
        .collect();
    let read = move |index: usize, _name: &Name, this: &SForm, span: Span| {
        if mutable[index] {
            return this.clone();
        }
        let b = Builder { span };
        b.list(vec![
            b.core("__cljn-host-object-slot"),
            this.clone(),
            b.int(index as i64),
        ])
    };
    let mut items = vec![b.sym("extend-type"), b.sym(&decl.class)];
    let fields: Vec<_> = decl
        .fields
        .iter()
        .enumerate()
        .map(|(index, field)| crate::mutable_fields::method_binding(field, index))
        .collect();
    for spec in decl.specs.iter() {
        match spec.node.strip_meta() {
            Form::List(method) => items.push(
                method_with_fields(method, &fields, decl.span, &read)
                    .unwrap_or_else(|| spec.clone()),
            ),
            _ => items.push(spec.clone()),
        }
    }
    b.list(items)
}

/// E0100 for a `deftype` or `deftype*` (`head`) that [`lower`] left unexpanded.
pub(crate) fn unsupported(head: &str, span: Span) -> clojure_diagnostics::Diagnostic {
    crate::primitives::unsupported(
        format!("{head} não suportado: esperava campos com metadados suportados e métodos de protocolo inline"),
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
