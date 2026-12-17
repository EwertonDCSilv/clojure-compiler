//! Java interop forms lowered through the host-class registry (ADR-0021, #323).
//!
//! `resolve_call` tries this module only after primitives, locals and top-level
//! definitions, so a user function named `new` or `.` keeps its meaning. The
//! recognized operators are `(.method target args)`, `(. target method args)`,
//! `(. target (method args))`, `(.. target steps)`, `(Class. args)`,
//! `(new Class args)` and `(Class/member args)`. A registered member becomes a
//! call of its compiled-core function (see `host_classes::member_function`); an
//! unregistered class reports E0140 and an unregistered member E0141, in
//! Portuguese with the call's span. Operators that are not interop (a lowercase
//! qualifier such as an unknown namespace alias) are left to the caller's E0101.
//! `(.method ^Protocol target args)` naming a program protocol is a protocol
//! method call instead (see [`crate::protocol_interop`], #393), and `(.field r)`
//! naming a program record field reads it (see [`crate::record_fields`], #391).

use crate::analysis::Analyzer;
use crate::ast::Ast;
use crate::host_classes::{
    admits_constructor, find_class, has_instance_method, member_function, HostClass,
};
use crate::jvm_interop::{self, JvmOp};

/// Resolves a class name as written to its registered class: by fully qualified
/// name, implicit `java.lang` short name, or the namespace's `:import`.
pub(crate) type ClassResolver<'r> = &'r dyn Fn(&str) -> Option<&'static HostClass>;

/// Maps a class name as written to its fully qualified Java name, for the JVM
/// bridge (#459).
pub(crate) type JavaNamer<'r> = &'r dyn Fn(&str) -> String;

/// Class resolution for interop lowering: the registry, and the Java namer when
/// the build lowers unregistered interop through the JVM bridge.
pub(crate) struct Resolvers<'r> {
    /// Registered classes (ADR-0021).
    pub(crate) host: ClassResolver<'r>,
    /// Present only under `build --jvm-interop` (see [`crate::jvm_interop`]).
    pub(crate) java: Option<JavaNamer<'r>>,
    /// Whether the emulated JDK classes and their members resolve (#893).
    pub(crate) emulation: crate::JdkEmulation,
}
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// The interop shape of a call operator.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Operator<'a> {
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

/// Whether `name` looks like a Java class: its last dotted segment starts with an
/// ASCII uppercase letter, unlike Clojure namespaces and aliases.
pub(crate) fn looks_like_class(name: &str) -> bool {
    let last = name.rsplit('.').next().unwrap_or(name);
    last.chars().next().is_some_and(|c| c.is_ascii_uppercase())
}

/// Classifies operator `ns/name` as an interop form, or `None`.
pub(crate) fn classify<'a>(ns: Option<&'a str>, name: &'a str) -> Option<Operator<'a>> {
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
pub(crate) fn unsupported_class(class: &str, span: Span) -> Diagnostic {
    Diagnostic::error("E0140", format!("classe do host não suportada: {class}"))
        .with_span(span)
        .with_help("ver as classes registradas em specs/adr/0021-native-host-class-registry.md")
}

/// E0141: `member` with `arity` arguments is not in the registry.
fn unsupported_member(member: &str, arity: usize, span: Span) -> Diagnostic {
    Diagnostic::error(
        "E0141",
        format!("membro do host não suportado: {member} com {arity} argumento(s)"),
    )
    .with_span(span)
    .with_help("ver os membros registrados em specs/adr/0021-native-host-class-registry.md")
}

/// `(clojure.core/<function> args...)` at `span`.
fn core_call(function: String, args: Vec<SForm>, span: Span) -> SForm {
    let head = Spanned::new(
        Form::Symbol(Name::qualified("clojure.core", function)),
        span,
    );
    Spanned::new(Form::List([vec![head], args].concat()), span)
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

/// The class named by symbol form `form`, for `new`.
/// The class and arguments of constructor `operator` applied to `args`:
/// `(Class. args)` or `(new Class args)`; `None` for any other operator.
fn constructed_class<'a>(
    operator: &Operator<'a>,
    args: &'a [SForm],
) -> Option<(&'a str, &'a [SForm])> {
    match operator {
        Operator::Constructor(class) => Some((class, args)),
        Operator::New => Some((class_operand(args.first())?, &args[1..])),
        _ => None,
    }
}

fn class_operand(form: Option<&SForm>) -> Option<&str> {
    match form?.node.strip_meta() {
        Form::Symbol(n) if n.ns.is_none() => Some(n.name.as_str()),
        _ => None,
    }
}

/// The class `target` names when it is a class-like symbol whose registered
/// class has static `method` with `arity` arguments: `(. Thread currentThread)`
/// and `(.. Thread currentThread ...)` are static calls, as Clojure resolves a
/// class target before an instance call (#367).
fn static_target<'a>(
    target: &'a SForm,
    (method, arity): (&str, usize),
    resolve: &Resolvers<'_>,
) -> Option<&'a str> {
    let Form::Symbol(Name { ns: None, name }) = target.node.strip_meta() else {
        return None;
    };
    let host = (resolve.host)(name).filter(|_| looks_like_class(name))?;
    host.statics
        .contains(&(method, arity))
        .then_some(name.as_str())
}

/// Lowers `(.method target args)` given as `target` and `args`: a static call
/// when `target` names a class with that static, else an instance call.
fn lower_instance(
    method: &str,
    target: &SForm,
    args: &[SForm],
    span: Span,
    resolve: &Resolvers<'_>,
) -> Result<SForm, Diagnostic> {
    if let Some(class) = static_target(target, (method, args.len()), resolve) {
        return lower_static((class, method), args, span, resolve);
    }
    let registered = has_instance_method(method, args.len(), resolve.emulation);
    if resolve.java.is_some() && !registered {
        let payload = jvm_interop::member_payload(method, args, span);
        return Ok(jvm_interop::bridge_call(
            JvmOp::Call,
            target.clone(),
            payload,
            span,
        ));
    }
    if !registered {
        return Err(unsupported_member(&format!(".{method}"), args.len(), span));
    }
    let mut call_args = vec![target.clone()];
    call_args.extend(args.iter().cloned());
    call_args.extend(crate::class_names::instance_extra_args(
        method,
        args.len(),
        span,
    ));
    let native = core_call(member_function(method, args.len()), call_args, span);
    if resolve.java.is_some() {
        return Ok(jvm_interop::guarded_call(
            (method, native),
            target,
            args,
            span,
        ));
    }
    Ok(native)
}

/// Lowers `(. target step...)`, where the method may be wrapped in a list.
fn lower_dot(args: &[SForm], span: Span, resolve: &Resolvers<'_>) -> Result<SForm, Diagnostic> {
    let malformed = || unsupported_member(".", args.len(), span);
    let (target, rest) = args.split_first().ok_or_else(malformed)?;
    let (step, extra) = rest.split_first().ok_or_else(malformed)?;
    let (method, inner) = method_step(step).ok_or_else(malformed)?;
    let method_args = if inner.is_empty() { extra } else { inner };
    lower_instance(method, target, method_args, span, resolve)
}

/// Lowers `(.. target step...)` as nested `.` calls, left to right.
fn lower_dot_dot(args: &[SForm], span: Span, resolve: &Resolvers<'_>) -> Result<SForm, Diagnostic> {
    let (target, steps) = args
        .split_first()
        .filter(|(_, steps)| !steps.is_empty())
        .ok_or_else(|| unsupported_member("..", args.len(), span))?;
    steps.iter().try_fold(target.clone(), |current, step| {
        let (method, method_args) =
            method_step(step).ok_or_else(|| unsupported_member("..", args.len(), span))?;
        lower_instance(method, &current, method_args, span, resolve)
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
    resolve: &Resolvers<'_>,
) -> Result<SForm, Diagnostic> {
    let Some(host) = (resolve.host)(class) else {
        let java = resolve.java.ok_or_else(|| unsupported_class(class, span))?;
        let name = jvm_interop::string(&java(class), span);
        return Ok(jvm_interop::bridge_call(
            JvmOp::New,
            name,
            args.to_vec(),
            span,
        ));
    };
    if !host.constructors.contains(&args.len())
        || !admits_constructor(host, args.len(), resolve.emulation)
    {
        return Err(unsupported_member(&format!("{class}."), args.len(), span));
    }
    let Some(family) = host.constructor_family else {
        let function = format!("__cljn-host-new-{}-{}", host.short_name(), args.len());
        return Ok(core_call(function, args.to_vec(), span));
    };
    let function = format!("__cljn-host-new-{family}-{}", args.len());
    let mut call_args = vec![quoted_class(host.name, span)];
    call_args.extend(args.iter().cloned());
    Ok(core_call(function, call_args, span))
}

/// Lowers a static call `class/member` with `args`.
fn lower_static(
    (class, member): (&str, &str),
    args: &[SForm],
    span: Span,
    resolve: &Resolvers<'_>,
) -> Result<SForm, Diagnostic> {
    let Some(host) = (resolve.host)(class) else {
        let java = resolve.java.ok_or_else(|| unsupported_class(class, span))?;
        let name = jvm_interop::string(&java(class), span);
        let payload = jvm_interop::member_payload(member, args, span);
        return Ok(jvm_interop::bridge_call(JvmOp::Static, name, payload, span));
    };
    if !host.statics.contains(&(member, args.len())) {
        return Err(unsupported_member(
            &format!("{class}/{member}"),
            args.len(),
            span,
        ));
    }
    let function = format!("__cljn-host-{}-{member}-{}", host.short_name(), args.len());
    let mut call_args = args.to_vec();
    call_args.extend(crate::class_names::static_extra_args(host, member, span));
    Ok(core_call(function, call_args, span))
}

/// The compiled-core function that returns static field `field` of `host`:
/// `__cljn-host-<Class>-<field>`, called without arguments (#360).
pub(crate) fn static_field_function(host: &HostClass, field: &str) -> String {
    format!("__cljn-host-{}-{field}", host.short_name())
}

/// Rewrites the interop call `operator args` into a compiled-core call, resolving
/// class names with `resolve`.
fn lower(
    operator: Operator<'_>,
    args: &[SForm],
    span: Span,
    resolve: &Resolvers<'_>,
) -> Result<SForm, Diagnostic> {
    match operator {
        Operator::Instance(method) => match args.split_first() {
            Some((target, rest)) => lower_instance(method, target, rest, span, resolve),
            None => Err(unsupported_member(&format!(".{method}"), 0, span)),
        },
        Operator::Dot => lower_dot(args, span, resolve),
        Operator::DotDot => lower_dot_dot(args, span, resolve),
        Operator::Constructor(class) => lower_constructor(class, args, span, resolve),
        Operator::New => {
            let class =
                class_operand(args.first()).ok_or_else(|| unsupported_class("new", span))?;
            lower_constructor(class, &args[1..], span, resolve)
        }
        Operator::Static(class, member) => lower_static((class, member), args, span, resolve),
    }
}

impl Analyzer<'_> {
    /// The fully qualified Java name of class `name` in the current namespace,
    /// for the JVM bridge (#459): `:import`ed, qualified or `java.lang`.
    pub(crate) fn java_class_name(&self, name: &str) -> String {
        jvm_interop::java_name(&self.imported_name(name))
    }

    /// The registered class `name` denotes in the current namespace: by fully
    /// qualified name, implicit `java.lang` short name, or `:import` (#326).
    pub(crate) fn host_class(&self, name: &str) -> Option<&'static HostClass> {
        find_class(name, self.jdk_emulation).or_else(|| {
            let imported = self.refers.get(&self.cur_ns)?.imports.get(name)?;
            find_class(imported, self.jdk_emulation)
        })
    }

    /// Analyzes `class/field` in value position as a read of a registered static
    /// field (#360), or returns `None` when `class` is not a registered class with
    /// that field, leaving the caller's diagnostic.
    ///
    /// # Errors
    ///
    /// Analysis errors of the lowered call.
    pub(crate) fn analyze_static_field(
        &mut self,
        class: &str,
        field: &str,
        span: Span,
    ) -> Option<Result<Ast, Diagnostic>> {
        if !looks_like_class(class) {
            return None;
        }
        let Some(host) = self.host_class(class) else {
            if !self.jvm_interop {
                return None;
            }
            let name = jvm_interop::string(&self.java_class_name(class), span);
            let payload = vec![jvm_interop::string(field, span)];
            let read = jvm_interop::bridge_call(JvmOp::Field, name, payload, span);
            return Some(self.analyze(&read, false));
        };
        if !host.fields.contains(&field) {
            return None;
        }
        let call = core_call(static_field_function(host, field), Vec::new(), span);
        Some(self.analyze(&call, false))
    }

    /// Analyzes call `ns/name args` as an interop form, or returns `None` when
    /// the operator is not one. `(.method ^Protocol target args)` is tried as a
    /// protocol method call first (see [`crate::protocol_interop`]), then
    /// `(.field r)` as a record field read (see [`crate::record_fields`]).
    ///
    /// # Errors
    ///
    /// E0140 for an unregistered class, E0141 for an unregistered member or a
    /// malformed `.`/`..` form, and errors of the lowered call's arguments.
    pub(crate) fn analyze_interop(
        &mut self,
        ns: Option<&str>,
        name: &str,
        args: &[SForm],
        span: Span,
    ) -> Option<Result<Ast, Diagnostic>> {
        let operator = classify(ns, name)?;
        if let Some((class, rest)) = constructed_class(&operator, args) {
            if let Some(call) = self.analyze_record_constructor(class, rest, span) {
                return Some(call);
            }
        }
        if let Operator::Instance(method) = operator {
            if let Some(call) = self.analyze_protocol_interface_call(method, args, span) {
                return Some(call);
            }
            if let Some(read) = self.analyze_record_field_read(method, args, span) {
                return Some(read);
            }
        }
        let host = |class: &str| self.host_class(class);
        let java = |class: &str| self.java_class_name(class);
        let resolve = Resolvers {
            host: &host,
            java: self.jvm_interop.then_some(&java as JavaNamer<'_>),
            emulation: self.jdk_emulation,
        };
        let lowered = lower(operator, args, span, &resolve);
        Some(lowered.and_then(|call| self.analyze(&call, false)))
    }
}

#[cfg(test)]
#[path = "../tests/unit/interop/mod.rs"]
mod tests;
