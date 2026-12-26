//! The Java interop call forms and their lowering through the host-class
//! registry (ADR-0021, #323), shared by the analyzer and the bootstrap
//! interpreter (#1235).
//!
//! The recognized operators are `(.method target args)`, `(. target method
//! args)`, `(. target (method args))`, `(.. target steps)`, `(Class. args)`,
//! `(new Class args)` and `(Class/member args)`, plus `Class/FIELD` in value
//! position. [`lower`] rewrites a registered member into a call of its
//! compiled-core function (see [`crate::host_classes::member_function`]); an
//! unregistered class is E0140 and an unregistered member E0141, in Portuguese
//! with the call's span. Both engines lower with [`lower`], so a program's
//! interop names the same compiled-core function at build time and in the
//! executable. What the registry does not cover goes to the caller's
//! [`Unregistered`] hooks: the analyzer's JVM bridge (`--jvm-interop`)
//! implements them, [`RegistryOnly`] reports the diagnostics.
//!
//! The class-table arguments of `Class/forName`, the `Reflector` invocations
//! and `.getConstructors` (#907, #933) are calls of synthesized functions,
//! `clojure.core/__cljn-class-names` and `__cljn-constructor-table`, which
//! only the analyzer's reflection pass defines.

use crate::host_classes::{
    admits_constructor, constructor_function, has_instance_method, member_function,
    static_field_function, static_function, HostClass, JdkEmulation,
};
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// Resolves a class name as written to its registered class: by fully
/// qualified name, implicit `java.lang` short name, or the namespace's
/// `:import`.
pub type ClassLookup<'r> = &'r dyn Fn(&str) -> Option<&'static HostClass>;

/// The interop shape of a call operator.
#[derive(Debug, PartialEq, Eq)]
pub enum Operator<'a> {
    /// `(.method target args)`.
    Instance(&'a str),
    /// `(. target method args)` or `(. target (method args))`.
    Dot,
    /// `(.. target steps)`.
    DotDot,
    /// `(Class. args)`.
    Constructor(&'a str),
    /// `(new Class args)`.
    New,
    /// `(Class/member args)`.
    Static(&'a str, &'a str),
}

/// What a lowering does with interop the registry does not cover. Every hook
/// defaults to the registry's answer: `None`, the caller's E0140 or E0141, or
/// the registered call unchanged.
pub trait Unregistered {
    /// The replacement of constructor call `(class. args)` of a class the
    /// registry lacks, or `None` for E0140.
    fn constructor(&self, _class: &str, _args: &[SForm], _span: Span) -> Option<SForm> {
        None
    }

    /// The replacement of static call `(class/member args)` of a class the
    /// registry lacks, or `None` for E0140.
    fn static_call(&self, _call: (&str, &str), _args: &[SForm], _span: Span) -> Option<SForm> {
        None
    }

    /// The replacement of `(.method target args)` when no registered class
    /// has `method` with that arity, or `None` for E0141.
    fn instance_call(
        &self,
        _method: &str,
        _target: &SForm,
        _args: &[SForm],
        _span: Span,
    ) -> Option<SForm> {
        None
    }

    /// The form that runs registered instance call `native`, the lowering of
    /// `(.method target args)`.
    fn registered_instance(
        &self,
        _method: &str,
        native: SForm,
        _target_and_args: (&SForm, &[SForm]),
        _span: Span,
    ) -> SForm {
        native
    }
}

/// The registry alone: unregistered interop is a diagnostic.
pub struct RegistryOnly;

impl Unregistered for RegistryOnly {}

/// The class resolution and fallbacks one lowering uses.
pub struct Lowering<'r> {
    /// Registered classes (ADR-0021), with the namespace's imports.
    pub host: ClassLookup<'r>,
    /// Whether the emulated JDK classes and their members resolve (#893).
    pub emulation: JdkEmulation,
    /// The treatment of unregistered classes and members.
    pub unregistered: &'r dyn Unregistered,
}

/// Whether `name` looks like a Java class: its last dotted segment starts with
/// an ASCII uppercase letter, unlike Clojure namespaces and aliases.
pub fn looks_like_class(name: &str) -> bool {
    let last = name.rsplit('.').next().unwrap_or(name);
    last.chars().next().is_some_and(|c| c.is_ascii_uppercase())
}

/// The class symbol of the type hint on `form`, `^Name x` or
/// `^{:tag Name} x`, or `None` without a symbol hint.
pub fn type_hint(form: &SForm) -> Option<&Name> {
    let Form::Meta { meta, .. } = &form.node else {
        return None;
    };
    match &meta.node {
        Form::Symbol(name) => Some(name),
        Form::Map(pairs) => pairs
            .iter()
            .find_map(|(key, value)| match (&key.node, &value.node) {
                (Form::Keyword(k), Form::Symbol(name)) if k.ns.is_none() && k.name == "tag" => {
                    Some(name)
                }
                _ => None,
            }),
        _ => None,
    }
}

/// Classifies operator `ns/name` as an interop form, or `None`.
pub fn classify<'a>(ns: Option<&'a str>, name: &'a str) -> Option<Operator<'a>> {
    if let Some(class) = ns {
        return looks_like_class(class).then_some(Operator::Static(class, name));
    }
    match name {
        "." => Some(Operator::Dot),
        ".." => Some(Operator::DotDot),
        "new" => Some(Operator::New),
        _ if name.len() > 1 && name.starts_with('.') => Some(Operator::Instance(&name[1..])),
        _ if name.len() > 1 && name.ends_with('.') && looks_like_class(&name[..name.len() - 1]) => {
            Some(Operator::Constructor(&name[..name.len() - 1]))
        }
        _ => None,
    }
}

/// E0140: `class` is not in the registry.
pub fn unsupported_class(class: &str, span: Span) -> Diagnostic {
    Diagnostic::error("E0140", format!("classe do host não suportada: {class}"))
        .with_span(span)
        .with_help("ver as classes registradas em specs/adr/0021-native-host-class-registry.md")
}

/// E0141: `member` with `arity` arguments is not in the registry.
pub fn unsupported_member(member: &str, arity: usize, span: Span) -> Diagnostic {
    Diagnostic::error(
        "E0141",
        format!("membro do host não suportado: {member} com {arity} argumento(s)"),
    )
    .with_span(span)
    .with_help("ver os membros registrados em specs/adr/0021-native-host-class-registry.md")
}

/// `(clojure.core/<function> args...)` at `span`.
pub fn core_call(function: String, args: Vec<SForm>, span: Span) -> SForm {
    let head = Spanned::new(
        Form::Symbol(Name::qualified("clojure.core", function)),
        span,
    );
    Spanned::new(Form::List([vec![head], args].concat()), span)
}

/// The class and arguments of constructor `operator` applied to `args`:
/// `(Class. args)` or `(new Class args)`; `None` for any other operator.
pub fn constructed_class<'a>(
    operator: &Operator<'a>,
    args: &'a [SForm],
) -> Option<(&'a str, &'a [SForm])> {
    match operator {
        Operator::Constructor(class) => Some((class, args)),
        Operator::New => Some((class_operand(args.first())?, &args[1..])),
        _ => None,
    }
}

/// The class `new` names: its first operand as an unqualified symbol.
fn class_operand(form: Option<&SForm>) -> Option<&str> {
    match form?.node.strip_meta() {
        Form::Symbol(n) if n.ns.is_none() => Some(n.name.as_str()),
        _ => None,
    }
}

/// The method name and arguments of a `.`/`..` step: `m` or `(m args)`.
fn method_step(step: &SForm) -> Option<(&str, &[SForm])> {
    match step.node.strip_meta() {
        Form::Symbol(n) if n.ns.is_none() => Some((n.name.as_str(), &[])),
        Form::List(items) => match items.split_first()?.0.node.strip_meta() {
            Form::Symbol(n) if n.ns.is_none() => Some((n.name.as_str(), &items[1..])),
            _ => None,
        },
        _ => None,
    }
}

/// The call `(clojure.core/<table>)` of synthesized table function `table`.
fn table_call(table: &str, span: Span) -> Vec<SForm> {
    vec![core_call(table.to_owned(), Vec::new(), span)]
}

/// The arguments appended to the compiled-core call of static `member` of
/// `host`: the class table for `Class/forName`, the constructor table for the
/// `Reflector` invocations, none otherwise.
pub fn static_extra_args(host: &HostClass, member: &str, span: Span) -> Vec<SForm> {
    match (host.name, member) {
        ("java.lang.Class", "forName") => table_call("__cljn-class-names", span),
        ("clojure.lang.Reflector", _) => table_call("__cljn-constructor-table", span),
        _ => Vec::new(),
    }
}

/// The arguments appended to the compiled-core call of instance method
/// `method` with `argc` arguments: the constructor table for
/// `.getConstructors`, none otherwise.
pub fn instance_extra_args(method: &str, argc: usize, span: Span) -> Vec<SForm> {
    if method == "getConstructors" && argc == 0 {
        table_call("__cljn-constructor-table", span)
    } else {
        Vec::new()
    }
}

/// The class `target` names when it is a class-like symbol whose registered
/// class has static `method` with `arity` arguments or a zero-argument field
/// read. Clojure resolves a class target before an instance call (#367).
fn static_target<'a>(
    target: &'a SForm,
    (method, arity): (&str, usize),
    lowering: &Lowering<'_>,
) -> Option<&'a str> {
    let Form::Symbol(Name { ns: None, name }) = target.node.strip_meta() else {
        return None;
    };
    let host = (lowering.host)(name).filter(|_| looks_like_class(name))?;
    (host.statics.contains(&(method, arity)) || (arity == 0 && host.fields.contains(&method)))
        .then_some(name.as_str())
}

/// Lowers `(.method target args)`: a static call when `target` names a class
/// with that static, else an instance call.
fn lower_instance(
    method: &str,
    (target, args): (&SForm, &[SForm]),
    span: Span,
    lowering: &Lowering<'_>,
) -> Result<SForm, Diagnostic> {
    if let Some(class) = static_target(target, (method, args.len()), lowering) {
        return lower_static((class, method), args, span, lowering);
    }
    if !has_instance_method(method, args.len(), lowering.emulation) {
        return lowering
            .unregistered
            .instance_call(method, target, args, span)
            .ok_or_else(|| unsupported_member(&format!(".{method}"), args.len(), span));
    }
    let mut call_args = vec![target.clone()];
    call_args.extend(args.iter().cloned());
    call_args.extend(instance_extra_args(method, args.len(), span));
    let native = core_call(member_function(method, args.len()), call_args, span);
    Ok(lowering
        .unregistered
        .registered_instance(method, native, (target, args), span))
}

/// Lowers `(. target step...)`, where the method may be wrapped in a list.
fn lower_dot(args: &[SForm], span: Span, lowering: &Lowering<'_>) -> Result<SForm, Diagnostic> {
    let malformed = || unsupported_member(".", args.len(), span);
    let (target, rest) = args.split_first().ok_or_else(malformed)?;
    let (step, extra) = rest.split_first().ok_or_else(malformed)?;
    let (method, inner) = method_step(step).ok_or_else(malformed)?;
    let method_args = if inner.is_empty() { extra } else { inner };
    lower_instance(method, (target, method_args), span, lowering)
}

/// Lowers `(.. target step...)` as nested `.` calls, left to right.
fn lower_dot_dot(args: &[SForm], span: Span, lowering: &Lowering<'_>) -> Result<SForm, Diagnostic> {
    let malformed = || unsupported_member("..", args.len(), span);
    let (target, steps) = args
        .split_first()
        .filter(|(_, steps)| !steps.is_empty())
        .ok_or_else(malformed)?;
    steps.iter().try_fold(target.clone(), |current, step| {
        let (method, method_args) = method_step(step).ok_or_else(malformed)?;
        lower_instance(method, (&current, method_args), span, lowering)
    })
}

/// `(quote <name>)` at `span`: the class name symbol of a family constructor.
fn quoted_class(name: &str, span: Span) -> SForm {
    let symbol = |n: &str| Spanned::new(Form::Symbol(Name::simple(n)), span);
    Spanned::new(Form::List(vec![symbol("quote"), symbol(name)]), span)
}

/// Lowers a constructor call of `class` with `args`: to the class's own
/// `__cljn-host-new-<Class>-<n>`, or for a constructor family to
/// `__cljn-host-new-<family>-<n>` with the quoted class name first.
fn lower_constructor(
    class: &str,
    args: &[SForm],
    span: Span,
    lowering: &Lowering<'_>,
) -> Result<SForm, Diagnostic> {
    let Some(host) = (lowering.host)(class) else {
        return lowering
            .unregistered
            .constructor(class, args, span)
            .ok_or_else(|| unsupported_class(class, span));
    };
    if !host.constructors.contains(&args.len())
        || !admits_constructor(host, args.len(), lowering.emulation)
    {
        return Err(unsupported_member(&format!("{class}."), args.len(), span));
    }
    let (function, family) = constructor_function(host, args.len());
    if !family {
        return Ok(core_call(function, args.to_vec(), span));
    }
    let mut call_args = vec![quoted_class(host.name, span)];
    call_args.extend(args.iter().cloned());
    Ok(core_call(function, call_args, span))
}

/// Lowers a static method call or a zero-argument static field read.
fn lower_static(
    (class, member): (&str, &str),
    args: &[SForm],
    span: Span,
    lowering: &Lowering<'_>,
) -> Result<SForm, Diagnostic> {
    let Some(host) = (lowering.host)(class) else {
        return lowering
            .unregistered
            .static_call((class, member), args, span)
            .ok_or_else(|| unsupported_class(class, span));
    };
    if !host.statics.contains(&(member, args.len())) {
        if args.is_empty() && host.fields.contains(&member) {
            return Ok(core_call(
                static_field_function(host, member),
                Vec::new(),
                span,
            ));
        }
        return Err(unsupported_member(
            &format!("{class}/{member}"),
            args.len(),
            span,
        ));
    }
    let mut call_args = args.to_vec();
    call_args.extend(static_extra_args(host, member, span));
    Ok(core_call(
        static_function(host, member, args.len()),
        call_args,
        span,
    ))
}

/// Rewrites the interop call `operator args` into a compiled-core call,
/// resolving class names and unregistered interop with `lowering`.
///
/// # Errors
///
/// E0140 for an unregistered class, E0141 for an unregistered member or a
/// malformed `.`/`..`/`new` form, unless a [`Unregistered`] hook replaces it.
pub fn lower(
    operator: Operator<'_>,
    args: &[SForm],
    span: Span,
    lowering: &Lowering<'_>,
) -> Result<SForm, Diagnostic> {
    match operator {
        Operator::Instance(method) => match args.split_first() {
            Some((target, rest)) => lower_instance(method, (target, rest), span, lowering),
            None => Err(unsupported_member(&format!(".{method}"), 0, span)),
        },
        Operator::Dot => lower_dot(args, span, lowering),
        Operator::DotDot => lower_dot_dot(args, span, lowering),
        Operator::Constructor(class) => lower_constructor(class, args, span, lowering),
        Operator::New => {
            let class =
                class_operand(args.first()).ok_or_else(|| unsupported_class("new", span))?;
            lower_constructor(class, &args[1..], span, lowering)
        }
        Operator::Static(class, member) => lower_static((class, member), args, span, lowering),
    }
}

/// The read of static field `class/field` in value position: the call of its
/// compiled-core function, or `None` when `class` does not look like a class
/// or its registered class lacks that field (the caller's diagnostic).
pub fn static_field_read(
    (class, field): (&str, &str),
    span: Span,
    host: ClassLookup<'_>,
) -> Option<SForm> {
    if !looks_like_class(class) {
        return None;
    }
    let host = host(class)?;
    host.fields
        .contains(&field)
        .then(|| core_call(static_field_function(host, field), Vec::new(), span))
}

/// `(set! place value)` of a registered host member, as a call the caller
/// lowers like any other: `(set! (.member target) value)` is the one-argument
/// member call `(.member target value)` (#1345), the native counterpart of the
/// JVM bridge's field write, and `(set! Class/F value)` or `(set! (. Class F)
/// value)` of a static field is the one-argument static call `(Class/F value)`
/// (#1353). `None` unless the registry has that one-argument member, so the
/// caller keeps its own `set!` diagnostic for every other target.
pub fn member_set(args: &[SForm], span: Span, emulation: JdkEmulation) -> Option<SForm> {
    let [place, value] = args else {
        return None;
    };
    let call = |items: Vec<SForm>| Spanned::new(Form::List(items), span);
    match place.node.strip_meta() {
        Form::List(items) => match items.as_slice() {
            [head, target] => instance_member_set(head, emulation)
                .then(|| call(vec![head.clone(), target.clone(), value.clone()])),
            [dot, class, field] if is_symbol(dot, ".") => {
                let (Form::Symbol(class), Form::Symbol(field)) =
                    (class.node.strip_meta(), field.node.strip_meta())
                else {
                    return None;
                };
                static_field_set(&class.to_string(), &field.name, emulation)
                    .map(|head| call(vec![Spanned::new(head, place.span), value.clone()]))
            }
            _ => None,
        },
        Form::Symbol(Name {
            ns: Some(class),
            name,
        }) => static_field_set(class, name, emulation)
            .map(|head| call(vec![Spanned::new(head, place.span), value.clone()])),
        _ => None,
    }
}

/// Whether `head` is `.member` for a member the registry has with one argument.
fn instance_member_set(head: &SForm, emulation: JdkEmulation) -> bool {
    let Form::Symbol(Name { ns: None, name }) = head.node.strip_meta() else {
        return false;
    };
    matches!(classify(None, name), Some(Operator::Instance(member))
        if has_instance_method(member, 1, emulation))
}

/// The `Class/F` head of the static call that writes static field `field` of
/// registered class `class`, when that class has both the field and a
/// one-argument static `field` (#1353).
fn static_field_set(class: &str, field: &str, emulation: JdkEmulation) -> Option<Form> {
    let host = crate::host_classes::find_class(class, emulation)?;
    (host.fields.contains(&field) && host.statics.contains(&(field, 1)))
        .then(|| Form::Symbol(Name::qualified(class, field)))
}

/// Whether `form` is the unqualified symbol `name`.
fn is_symbol(form: &SForm, name: &str) -> bool {
    matches!(form.node.strip_meta(), Form::Symbol(Name { ns: None, name: n }) if n == name)
}

#[cfg(test)]
#[path = "../tests/unit/interop_call/mod.rs"]
mod tests;
