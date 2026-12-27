//! `definterface` as a protocol of hidden method functions (#1273).
//!
//! On the JVM, `(definterface I (m [a b]) ...)` generates a Java interface
//! and defines no Var: `deftype` and `reify` implement it, and `(.m x a b)`
//! calls the method of `x`'s class. Neither engine generates classes, so
//! both treat the interface as a protocol whose method functions have names
//! no code writes, [`method_fn`], so a method named `update` or `range`
//! does not shadow a namesake function of the namespace:
//!
//! ```text
//! (definterface I (^long m [^long a b]))
//! => (defprotocol I (__cljn-iface-I-m [this a b]))
//! (deftype T [x] I (m [this a b] body))
//! => (deftype T [x] I (__cljn-iface-I-m [this a b] body))
//! (.m x 1 2)
//! => (ns/__cljn-iface-I-m x 1 2)
//! ```
//!
//! [`Interfaces`] holds the interfaces a program declares; the analyzer
//! rewrites a whole program with it before lowering `deftype`, and the
//! bootstrap interpreter consults it while it evaluates. The type hints of
//! the method signatures are dropped. A `.m` call becomes the protocol call
//! when its receiver is hinted with the interface ([`Interfaces::hinted_call`])
//! or when exactly one interface declares `m` with its arity
//! ([`Interfaces::method_call`]). Limits: an interface cannot extend
//! another, and two interfaces of one short name in different namespaces
//! are one interface.

use crate::interop_call::type_hint;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use std::collections::HashMap;

/// One declared interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interface {
    /// The namespace that declares it.
    pub ns: String,
    /// Its short name.
    pub name: String,
    /// Each method's name and parameter count, without the receiver.
    pub methods: Vec<(String, usize)>,
}

impl Interface {
    /// Dispatches an unhinted collision on the actual receiver, keeping the
    /// host method available. The lambda evaluates each original argument once
    /// before introducing any synthetic bindings.
    pub fn collision_call(&self, method: &str, items: Vec<SForm>, span: Span) -> SForm {
        let make = |form| Spanned::new(form, span);
        let symbol = |name: &str| make(Form::sym(name));
        let args: Vec<_> = (1..items.len())
            .map(|index| symbol(&format!("__cljn_iface_call_{index}")))
            .collect();
        let class = format!("{}.{}", self.ns.replace('-', "_"), self.name);
        let test = make(Form::List(vec![
            crate::core_symbol("instance?", span),
            symbol(&class),
            args[0].clone(),
        ]));
        let mut program = vec![make(Form::Symbol(self.method_name(method)))];
        program.extend(args.iter().cloned());
        let mut host = vec![items[0].clone()];
        host.extend(args.iter().cloned());
        let body = make(Form::List(vec![
            symbol("if"),
            test,
            make(Form::List(program)),
            make(Form::List(host)),
        ]));
        let function = make(Form::List(vec![
            symbol("fn*"),
            make(Form::Vector(args)),
            body,
        ]));
        let mut call = vec![function];
        call.extend(items.into_iter().skip(1));
        make(Form::List(call))
    }

    /// The protocol method function of method `method`, qualified by the
    /// declaring namespace.
    pub fn method_name(&self, method: &str) -> Name {
        Name::qualified(self.ns.clone(), method_fn(&self.name, method))
    }

    /// Whether the interface declares `method`.
    fn declares(&self, method: &str) -> bool {
        self.methods.iter().any(|(name, _)| name == method)
    }

    /// Whether the interface declares `method` with `arity` parameters.
    fn declares_arity(&self, method: &str, arity: usize) -> bool {
        self.methods
            .iter()
            .any(|(name, n)| name == method && *n == arity)
    }

    /// The `defprotocol` form the interface stands for, at `span`.
    pub fn protocol_form(&self, span: Span) -> SForm {
        let node = |form: Form| Spanned::new(form, span);
        let symbol = |name: &str| node(Form::Symbol(Name::simple(name)));
        let mut items = vec![symbol("defprotocol"), symbol(&self.name)];
        for (method, arity) in &self.methods {
            let params = std::iter::once(symbol("this"))
                .chain((0..*arity).map(|i| symbol(&format!("p{i}"))))
                .collect();
            items.push(node(Form::List(vec![
                symbol(&method_fn(&self.name, method)),
                node(Form::Vector(params)),
            ])));
        }
        node(Form::List(items))
    }
}

/// The name of the protocol method function of method `method` of
/// interface `interface`.
pub fn method_fn(interface: &str, method: &str) -> String {
    format!("__cljn-iface-{interface}-{method}")
}

/// The interface `(definterface Name sigs...)` in namespace `ns` declares,
/// or `None` for another form or a malformed signature.
pub fn parse(form: &SForm, ns: &str) -> Option<Interface> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    let (head, rest) = items.split_first()?;
    is_definterface(head).then(|| parse_args(rest, ns))?
}

/// The interface the arguments `args` of `definterface`, the name and the
/// signatures, declare in namespace `ns`, or `None` when malformed.
pub fn parse_args(args: &[SForm], ns: &str) -> Option<Interface> {
    let (name, sigs) = args.split_first()?;
    let Form::Symbol(name) = name.node.strip_meta() else {
        return None;
    };
    let methods = sigs.iter().map(signature).collect::<Option<_>>()?;
    Some(Interface {
        ns: ns.to_string(),
        name: name.name.clone(),
        methods,
    })
}

/// Whether `head` names `definterface`, unqualified or in `clojure.core`.
fn is_definterface(head: &SForm) -> bool {
    matches!(head.node.strip_meta(), Form::Symbol(n)
        if n.name == "definterface" && n.ns.as_deref().is_none_or(|ns| ns == "clojure.core"))
}

/// The name and parameter count of signature `(name [params])`.
fn signature(sig: &SForm) -> Option<(String, usize)> {
    let Form::List(items) = sig.node.strip_meta() else {
        return None;
    };
    let [name, params] = items.as_slice() else {
        return None;
    };
    match (name.node.strip_meta(), params.node.strip_meta()) {
        (Form::Symbol(n), Form::Vector(ps)) if n.ns.is_none() => Some((n.name.clone(), ps.len())),
        _ => None,
    }
}

/// The interfaces of a program, by short name.
#[derive(Debug, Clone, Default)]
pub struct Interfaces(HashMap<String, Interface>);

impl Interfaces {
    /// Records `interface`, replacing an earlier one of its name.
    pub fn insert(&mut self, interface: Interface) {
        self.0.insert(interface.name.clone(), interface);
    }

    /// Whether no interface is declared.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The interface a section head `head` names, by its last dotted
    /// segment, as protocol names are compared.
    pub fn named(&self, head: &SForm) -> Option<&Interface> {
        let Form::Symbol(name) = head.node.strip_meta() else {
            return None;
        };
        self.0.get(name.name.rsplit('.').next()?)
    }

    /// The protocol method function `(.method target args)` calls, with
    /// `argc` arguments after the target: the one of the only interface
    /// that declares `method` with that arity.
    pub fn method_call(&self, method: &str, argc: usize) -> Option<Name> {
        self.unique_method(method, argc)
            .map(|interface| interface.method_name(method))
    }

    /// Finds the program interface that shares a newly registered ArrayList
    /// member, if the call does not already carry a receiver type hint.
    pub fn host_collision(&self, method: &str, target: &SForm, arity: usize) -> Option<&Interface> {
        if type_hint(target).is_some()
            || !matches!(
                (method, arity),
                ("size" | "isEmpty" | "toArray", 0) | ("add", 2)
            )
        {
            return None;
        }
        self.unique_method(method, arity)
    }

    /// The sole program interface that declares `method` at this arity.
    pub fn unique_method(&self, method: &str, argc: usize) -> Option<&Interface> {
        let mut found = self
            .0
            .values()
            .filter(|interface| interface.declares_arity(method, argc));
        let interface = found.next()?;
        found.next().is_none().then_some(interface)
    }

    /// The protocol method function `(.method target args)` calls when the
    /// type hint of `target` names an interface that declares `method` with
    /// `argc` parameters, whatever other interfaces or host classes declare.
    pub fn hinted_call(&self, method: &str, target: &SForm, argc: usize) -> Option<Name> {
        let hint = type_hint(target)?;
        let interface = self.0.get(hint.name.rsplit('.').next()?)?;
        interface
            .declares_arity(method, argc)
            .then(|| interface.method_name(method))
    }

    /// `specs`, the sections after the fields of a `deftype` or the
    /// interfaces of a `reify`, with the methods of each interface section
    /// renamed to their protocol method functions.
    pub fn rename_sections(&self, specs: &[SForm]) -> Vec<SForm> {
        let mut current: Option<&Interface> = None;
        specs
            .iter()
            .map(|spec| match spec.node.strip_meta() {
                Form::Symbol(_) => {
                    current = self.named(spec);
                    spec.clone()
                }
                Form::List(_) => current.map_or_else(|| spec.clone(), |i| rename_method(i, spec)),
                _ => spec.clone(),
            })
            .collect()
    }
}

/// Method implementation `(m [params] body...)` named by its protocol
/// method function of `interface`, when the interface declares `m`.
fn rename_method(interface: &Interface, method: &SForm) -> SForm {
    let Form::List(items) = &method.node else {
        return method.clone();
    };
    let Some((head, rest)) = items.split_first() else {
        return method.clone();
    };
    let Form::Symbol(name) = head.node.strip_meta() else {
        return method.clone();
    };
    if name.ns.is_some() || !interface.declares(&name.name) {
        return method.clone();
    }
    let renamed = Spanned::new(
        Form::Symbol(Name::simple(method_fn(&interface.name, &name.name))),
        head.span,
    );
    let items = std::iter::once(renamed)
        .chain(rest.iter().cloned())
        .collect();
    Spanned::new(Form::List(items), method.span)
}

#[cfg(test)]
#[path = "../tests/unit/definterfaces/mod.rs"]
mod tests;
