//! `definterface` in the compiled pipeline (#1273).
//!
//! [`rewrite`] runs on the macro-expanded program before `deftype` lowers. It
//! replaces each top-level `(definterface I sigs...)` with the protocol of
//! [`clojure_expand::definterfaces`], renames the methods of the `I` sections
//! of `deftype`, `defrecord`, `extend-type` and `reify` forms, and turns `(.m x args)` into the call
//! of `I`'s method function when `x` is hinted with `I`, or when `m` is no
//! registered host member of its arity and exactly one interface declares
//! it. Quoted data stays unchanged. A program without interfaces is returned
//! as is.
//!
//! A `reify` of an interface is then a `reify` of its protocol, which
//! [`crate::reify_protocols`] lowers (#1365). Limit: the `:implements`
//! methods of `deftype*` keep their names.

use crate::top_level::form_ns;
use crate::JdkEmulation;
use clojure_expand::definterfaces::{parse, Interface, Interfaces};
use clojure_expand::host_classes::has_instance_method;
use clojure_expand::names_form;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// `forms` with their interfaces lowered to protocols and their
/// implementations and method calls renamed, under JDK `emulation`.
pub(crate) fn rewrite(forms: &[SForm], emulation: JdkEmulation) -> Vec<SForm> {
    let interfaces = declared(forms);
    if interfaces.is_empty() {
        return forms.to_vec();
    }
    let mut program = Program {
        interfaces: &interfaces,
        emulation,
        ns: String::from("user"),
        imports: Vec::new(),
    };
    forms
        .iter()
        .map(|form| {
            if let Some(name) = form_ns(form) {
                program.ns = name;
                if let Form::List(items) = form.node.strip_meta() {
                    program.imports = clojure_expand::namespace_decl::ns_imports(&items[2..]);
                }
                return form.clone();
            }
            match parse(form, &program.ns) {
                Some(interface) => interface.protocol_form(form.span),
                None => program.rewrite(form),
            }
        })
        .collect()
}

/// The interfaces the top-level forms of `forms` declare.
fn declared(forms: &[SForm]) -> Interfaces {
    let mut interfaces = Interfaces::default();
    let mut ns = String::from("user");
    for form in forms {
        if let Some(name) = form_ns(form) {
            ns = name;
        } else if let Some(interface) = parse(form, &ns) {
            interfaces.insert(interface);
        }
    }
    interfaces
}

/// The rewrite of one program's forms.
struct Program<'a> {
    interfaces: &'a Interfaces,
    emulation: JdkEmulation,
    ns: String,
    imports: Vec<String>,
}

impl Program<'_> {
    /// `form` with its interface implementations and method calls renamed.
    fn rewrite(&self, form: &SForm) -> SForm {
        let span = form.span;
        let node = match &form.node {
            Form::Meta { meta, form: inner } => Form::Meta {
                meta: meta.clone(),
                form: Box::new(self.rewrite(inner)),
            },
            Form::List(items) if is_quote(items) => return form.clone(),
            Form::List(items) => {
                let items: Vec<SForm> = items.iter().map(|f| self.rewrite(f)).collect();
                return self.rename(items, span);
            }
            Form::Vector(items) => Form::Vector(items.iter().map(|f| self.rewrite(f)).collect()),
            Form::Set(items) => Form::Set(items.iter().map(|f| self.rewrite(f)).collect()),
            Form::Map(pairs) => Form::Map(
                pairs
                    .iter()
                    .map(|(k, v)| (self.rewrite(k), self.rewrite(v)))
                    .collect(),
            ),
            _ => return form.clone(),
        };
        Spanned::new(node, span)
    }

    /// The list `items`, already rewritten inside, with the interface
    /// sections of a type definition or the method of a `.m` call renamed.
    fn rename(&self, mut items: Vec<SForm>, span: Span) -> SForm {
        let Some(Form::Symbol(head)) = items.first().map(|f| f.node.strip_meta()) else {
            return Spanned::new(Form::List(items), span);
        };
        let sections = match () {
            () if names_form(head, "deftype") || names_form(head, "defrecord") => 3,
            () if names_form(head, "extend-type") => 2,
            () if names_form(head, "reify") => 1,
            () => 0,
        };
        if sections > 0 && items.len() > sections {
            let specs = self.interfaces.rename_sections(&items[sections..]);
            items.truncate(sections);
            items.extend(specs);
        } else if names_form(head, "instance?") && items.len() == 3 {
            if let Some(class) = self.interface_class(&items[1]) {
                items[1].node = Form::Symbol(Name::simple(class));
            }
        } else if let Some(function) = self.method_call(head, &items) {
            items[0] = Spanned::new(Form::Symbol(function), items[0].span);
        } else if let Some((method, interface)) = self.member_collision(head, &items) {
            return interface.collision_call(&method, items, span);
        }
        Spanned::new(Form::List(items), span)
    }

    /// Qualifies an interface name in its declaring namespace or via import.
    fn interface_class(&self, form: &SForm) -> Option<String> {
        let Form::Symbol(name) = form.node.strip_meta() else {
            return None;
        };
        let interface = self.interfaces.named(form)?;
        if name.ns.is_some() || name.name != interface.name {
            return None;
        }
        let class = format!("{}.{}", interface.ns.replace('-', "_"), interface.name);
        (interface.ns == self.ns || self.imports.contains(&class)).then_some(class)
    }

    /// The interface method function the call `items`, headed by `head`
    /// `.m`, calls.
    fn method_call(&self, head: &Name, items: &[SForm]) -> Option<Name> {
        let method = head.name.strip_prefix('.')?;
        if head.ns.is_some() || method.is_empty() || method.starts_with('-') {
            return None;
        }
        let (target, args) = items.get(1..)?.split_first()?;
        if let Some(function) = self.interfaces.hinted_call(method, target, args.len()) {
            return Some(function);
        }
        if has_instance_method(method, args.len(), self.emulation) {
            return None;
        }
        self.interfaces.method_call(method, args.len())
    }

    /// Finds a host member that shares its arity and name with one interface.
    fn member_collision(&self, head: &Name, items: &[SForm]) -> Option<(String, &Interface)> {
        let method = head.name.strip_prefix('.')?;
        if head.ns.is_some() || method.is_empty() || method.starts_with('-') {
            return None;
        }
        let (target, args) = items.get(1..)?.split_first()?;
        let interface = self.interfaces.host_collision(method, target, args.len())?;
        Some((method.to_owned(), interface))
    }
}

/// Whether list `items` is `(quote x)`.
fn is_quote(items: &[SForm]) -> bool {
    matches!(items.first().map(|f| f.node.strip_meta()), Some(Form::Symbol(n)) if names_form(n, "quote"))
}

#[cfg(test)]
#[path = "../tests/unit/definterfaces/mod.rs"]
mod tests;
