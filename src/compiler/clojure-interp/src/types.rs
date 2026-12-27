//! `deftype` and `defrecord` in the build-time interpreter (#1267).
//!
//! A macro may build and read instances of a type its project defines, as
//! specter's `path` and schema's checkers do. Both forms are special forms
//! here, which:
//!
//! - declare the class `<ns>.<Name>`, the namespace's hyphens munged, so
//!   the short name evaluates to it and `resolve`, `class?` and `instance?`
//!   see it, as [`Interp::declare_type_class`] does;
//! - define `->Name` and, for a record, `map->Name`;
//! - extend each protocol section with its inline methods, whose bodies see
//!   the fields as locals; a method parameter shadows a field of its name.
//!
//! A type instance is a [`clojure_value::HostObject`] of the class, its
//! slots the fields in order; a record is a map annotated with its
//! [`clojure_value::RecordType`], so the map functions work on it.
//! `(T. args)`, `(new T args)`, `(.-f x)` and `(.f x)` of a declared type
//! lower to the natives of the `natives` submodule through [`TypeInterop`].
//! A section of an interface `definterface` declared implements its
//! protocol, and `(.m x args)` calls its method ([`interfaces`], #1273). A
//! `deftype` field marked mutable is read and `set!` in place ([`mutable`],
//! #1306). Limits: sections of other interfaces and `Object` are ignored;
//! the record constructors take the declared fields only; and instances do
//! not leave the interpreter, the generated code sees no such value.

use crate::{EvalError, Interp, E};
use clojure_expand::definterfaces::Interfaces;
use clojure_span::Span;
use clojure_syntax::{Form, Name, SForm};
use clojure_value::{Scope, Value};
use std::collections::HashMap;
use std::rc::Rc;

mod forms;
mod interfaces;
mod interop;
mod mutable;
mod natives;
use forms::{method_names, Builder};
pub(crate) use interop::TypeInterop;
pub(crate) use natives::install;

/// The special forms this module evaluates: the definitions, and
/// `(__implements? interface x)`, the protocol dispatch test of core.clj.
pub(crate) const FORMS: [&str; 4] = ["deftype", "defrecord", "definterface", "__implements?"];

/// The declared types of an interpreter, by fully qualified class name, and
/// the interfaces `definterface` declared (#1273).
#[derive(Default)]
pub(crate) struct Types(HashMap<String, Shape>, Interfaces);

/// The fields of a declared type, and whether it is a record.
#[derive(Clone)]
struct Shape {
    fields: Vec<String>,
    /// The fields marked mutable, which methods read and `set!` in place
    /// (#1306).
    mutable: Vec<String>,
    record: bool,
    /// The protocols the definition implements inline.
    protocols: Vec<Implemented>,
    /// Inline Java Object method closures, selected by name.
    object_methods: HashMap<String, Value>,
}

/// A protocol a type implements inline: the interface the JVM generates for
/// it, `<ns>.<P>` with the namespace munged, and its method functions.
#[derive(Clone)]
struct Implemented {
    interface: String,
    methods: Vec<Name>,
}

impl Types {
    /// Whether the instances of `class` implement the protocol interface
    /// `interface` inline.
    fn implements(&self, class: &str, interface: &str) -> bool {
        self.0
            .get(class)
            .is_some_and(|shape| shape.protocols.iter().any(|p| p.interface == interface))
    }

    /// The protocol method functions named `method` that declared types
    /// implement inline, each with the interface of its protocol.
    fn methods_named(&self, method: &str) -> Vec<(Name, String)> {
        let mut found: Vec<(Name, String)> = Vec::new();
        let protocols = self.0.values().flat_map(|shape| &shape.protocols);
        for protocol in protocols {
            for name in protocol.methods.iter().filter(|name| name.name == method) {
                if !found.iter().any(|(known, _)| known == name) {
                    found.push((name.clone(), protocol.interface.clone()));
                }
            }
        }
        found
    }

    /// Whether `class`, a fully qualified name, is a declared type.
    pub(crate) fn declares(&self, class: &str) -> bool {
        self.0.contains_key(class)
    }

    /// The class and field index of each declared type with field `field`.
    fn with_field(&self, field: &str) -> Vec<(String, usize)> {
        self.0
            .iter()
            .filter_map(|(class, shape)| {
                let index = shape.fields.iter().position(|f| f == field)?;
                Some((class.clone(), index))
            })
            .collect()
    }
}

/// A parsed `(deftype Name [fields] specs...)` or `defrecord`.
struct TypeDef<'f> {
    name: String,
    shape: Shape,
    specs: &'f [SForm],
}

/// The definition `args` of special form `head`, or `None` when it lacks
/// a name symbol and a vector of field symbols.
fn parse<'f>(head: &str, args: &'f [SForm]) -> Option<TypeDef<'f>> {
    let [name, fields, specs @ ..] = args else {
        return None;
    };
    let Form::Symbol(name) = name.node.strip_meta() else {
        return None;
    };
    let Form::Vector(fields) = fields.node.strip_meta() else {
        return None;
    };
    let names = fields
        .iter()
        .map(|field| match field.node.strip_meta() {
            Form::Symbol(field) if field.ns.is_none() => Some(field.name.clone()),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    let record = head == "defrecord";
    let mutable = names
        .iter()
        .zip(fields)
        .filter(|(_, field)| !record && mutable::is_mutable(field))
        .map(|(name, _)| name.clone())
        .collect();
    Some(TypeDef {
        name: name.name.clone(),
        shape: Shape {
            fields: names,
            mutable,
            record,
            protocols: Vec::new(),
            object_methods: HashMap::new(),
        },
        specs,
    })
}

/// Recognizes both spellings of the inline Java Object section.
fn object_section(form: &SForm) -> bool {
    matches!(form.node.strip_meta(), Form::Symbol(name)
        if name.ns.is_none() && matches!(name.name.as_str(), "Object" | "java.lang.Object"))
}

impl Interp {
    /// The nominal method defined for this instance's class.
    pub(crate) fn deftype_object_method(&self, value: &Value, name: &str) -> Option<Value> {
        let Value::Host(object) = value.unmeta() else {
            return None;
        };
        self.types
            .0
            .get(&object.class)?
            .object_methods
            .get(name)
            .cloned()
    }

    /// Evaluates special form `head` of [`FORMS`] with its unevaluated
    /// `args`.
    ///
    /// # Errors
    ///
    /// See [`Interp::sf_deftype`], [`Interp::sf_implements`] and
    /// [`Interp::sf_definterface`].
    pub(crate) fn type_form(
        &mut self,
        head: &str,
        args: &[SForm],
        env: &Option<Rc<Scope>>,
        span: Span,
    ) -> E {
        match head {
            "__implements?" => self.sf_implements(args, env, span),
            "definterface" => self.sf_definterface(args, env, span),
            _ => self.sf_deftype(head, args, env, span),
        }
    }

    /// `(__implements? interface x)`: whether the type of `x` implements the
    /// protocol interface named by the string `interface` inline, so a
    /// protocol extended to that interface applies to it, as `Expand`
    /// extended to `Fragment` applies to a record implementing `Fragment`.
    ///
    /// # Errors
    ///
    /// An arity error, a non-string `interface`, or the failure of an
    /// argument.
    fn sf_implements(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let [interface, value] = args else {
            return Err(EvalError::at("__implements? requer a interface e um valor", span).into());
        };
        let interface = self.eval(interface, env)?;
        let value = self.eval(value, env)?;
        let Value::Str(interface) = interface.unmeta() else {
            return Err(EvalError::at("__implements? requer o nome da interface", span).into());
        };
        let class = crate::expansion_state::class_name(&value);
        Ok(Value::Bool(self.types.implements(&class, interface)))
    }

    /// Evaluates `(deftype ...)` or `(defrecord ...)`, special form `head`
    /// with `args`, and returns the class value of the type.
    ///
    /// # Errors
    ///
    /// A malformed definition, or the failure of evaluating a constructor
    /// or a protocol extension.
    fn sf_deftype(&mut self, head: &str, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let def = parse(head, args).ok_or_else(|| {
            EvalError::at(format!("{head} requer um nome e um vetor de campos"), span)
        })?;
        let class = self.type_class_name(&def.name);
        self.declare_type_class(&def.name);
        let mut shape = def.shape.clone();
        let build = Builder {
            span,
            class: &class,
            shape: &def.shape,
        };
        for form in build.constructors(&def.name) {
            self.eval(&form, env)?;
        }
        for (protocol, methods) in crate::protocols::sections(def.specs) {
            if !shape.record && object_section(protocol) {
                for (name, form) in methods
                    .iter()
                    .filter_map(|method| build.object_method(method))
                {
                    shape.object_methods.insert(name, self.eval(&form, env)?);
                }
                continue;
            }
            let Some(implemented) = self.implemented(protocol, methods) else {
                continue;
            };
            self.eval(&build.extension(protocol, methods), env)?;
            shape.protocols.push(implemented);
        }
        self.types.0.insert(class.clone(), shape);
        Ok(Value::symbol(Name::simple(class)))
    }

    /// Whether a value of class `class` is an instance of `interface` when
    /// that names the interface of a protocol, `<ns>.<P>`: true when its
    /// type implements the protocol inline, as on the JVM, where `extend`
    /// makes no instances; `None` when `interface` names no protocol.
    pub(crate) fn protocol_instance(&self, class: &str, interface: &str) -> Option<bool> {
        let (munged, protocol) = interface.rsplit_once('.')?;
        let named = |key: &String| {
            key.rsplit_once('/')
                .is_some_and(|(ns, name)| name == protocol && ns.replace('-', "_") == munged)
        };
        let defines = self
            .globals
            .iter()
            .any(|(key, value)| named(key) && is_protocol(value));
        defines.then(|| self.types.implements(class, interface))
    }

    /// The protocol section head `head` names, with the method functions of
    /// the method lists `methods`, or `None` when `head` names no protocol,
    /// the map `defprotocol` defines, but an interface or `Object`.
    fn implemented(&self, head: &SForm, methods: &[SForm]) -> Option<Implemented> {
        let Form::Symbol(name) = head.node.strip_meta() else {
            return None;
        };
        let qualified = match self.global(name).map(Value::unmeta) {
            Some(Value::Map(protocol)) => {
                protocol.get(&Value::keyword(Name::simple("name"))).cloned()
            }
            _ => None,
        };
        let Some(Value::Str(qualified)) = qualified else {
            return None;
        };
        let (ns, protocol) = qualified.split_once('/')?;
        let interface = self.types.1.named(head);
        let methods = method_names(methods)
            .into_iter()
            .map(|method| match interface {
                Some(interface) => interface.method_name(&method),
                None => Name::qualified(ns, &method),
            })
            .collect();
        Some(Implemented {
            interface: format!("{}.{protocol}", ns.replace('-', "_")),
            methods,
        })
    }
}

/// Whether `value` is a protocol, the map with the `:__impls` key that
/// `defprotocol` defines (#1357).
pub(crate) fn is_protocol(value: &Value) -> bool {
    matches!(value.unmeta(), Value::Map(map) if map.contains_key(&Value::keyword(Name::simple("__impls"))))
}

#[cfg(test)]
#[path = "../tests/unit/types/mod.rs"]
mod tests;
