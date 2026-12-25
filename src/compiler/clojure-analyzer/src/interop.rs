//! Java interop forms lowered through the host-class registry (ADR-0021, #323).
//!
//! `resolve_call` tries this module only after primitives, locals and top-level
//! definitions, so a user function named `new` or `.` keeps its meaning. The
//! recognized operators are `(.method target args)`, `(. target method args)`,
//! `(. target (method args))`, `(.. target steps)`, `(Class. args)`,
//! `(new Class args)` and `(Class/member args)`. The bootstrap interpreter
//! lowers them with the same rules, those of [`clojure_expand::interop_call`]
//! (#1235): a registered member becomes a call of its compiled-core function
//! (see `host_classes::member_function`); an unregistered class reports E0140
//! and an unregistered member E0141, in Portuguese with the call's span, unless
//! the build's JVM bridge (`--jvm-interop`) calls it. Operators that are not interop (a lowercase
//! qualifier such as an unknown namespace alias) are left to the caller's E0101.
//! `(.method ^Protocol target args)` naming a program protocol is a protocol
//! method call instead (see [`crate::protocol_interop`], #393), and `(.field r)`
//! naming a program record field reads it (see [`crate::record_fields`], #391).

use crate::analysis::Analyzer;
use crate::ast::Ast;
use crate::host_classes::{find_class, HostClass};
use crate::jvm_interop::{self, JvmOp};
use clojure_diagnostics::Diagnostic;
use clojure_expand::interop_call::{
    classify, constructed_class, lower, static_field_read, Lowering, Operator, RegistryOnly,
    Unregistered,
};
pub(crate) use clojure_expand::interop_call::{looks_like_class, unsupported_class};
use clojure_span::Span;
use clojure_syntax::SForm;

/// Resolves a class name as written to its registered class: by fully qualified
/// name, implicit `java.lang` short name, or the namespace's `:import`.
pub(crate) type ClassResolver<'r> = &'r dyn Fn(&str) -> Option<&'static HostClass>;

/// Maps a class name as written to its fully qualified Java name, for the JVM
/// bridge (#459).
pub(crate) type JavaNamer<'r> = &'r dyn Fn(&str) -> String;

/// The JVM bridge of `build --jvm-interop` (see [`crate::jvm_interop`]): it
/// calls unregistered classes and members through the bridge and guards
/// registered instance calls, so a Java handle receiver reaches the bridge.
struct JvmBridge<'r> {
    java: JavaNamer<'r>,
}

impl Unregistered for JvmBridge<'_> {
    fn constructor(&self, class: &str, args: &[SForm], span: Span) -> Option<SForm> {
        let name = jvm_interop::string(&(self.java)(class), span);
        Some(jvm_interop::bridge_call(
            JvmOp::New,
            name,
            args.to_vec(),
            span,
        ))
    }

    fn static_call(
        &self,
        (class, member): (&str, &str),
        args: &[SForm],
        span: Span,
    ) -> Option<SForm> {
        let name = jvm_interop::string(&(self.java)(class), span);
        let payload = jvm_interop::member_payload(member, args, span);
        Some(jvm_interop::bridge_call(JvmOp::Static, name, payload, span))
    }

    fn instance_call(
        &self,
        method: &str,
        target: &SForm,
        args: &[SForm],
        span: Span,
    ) -> Option<SForm> {
        let payload = jvm_interop::member_payload(method, args, span);
        Some(jvm_interop::bridge_call(
            JvmOp::Call,
            target.clone(),
            payload,
            span,
        ))
    }

    fn registered_instance(
        &self,
        method: &str,
        native: SForm,
        (target, args): (&SForm, &[SForm]),
        span: Span,
    ) -> SForm {
        jvm_interop::guarded_call((method, native), target, args, span)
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
        let call = static_field_read((class, field), span, &|_| Some(host))?;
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
        if operator == Operator::Dot {
            if let Some(read) = self.analyze_record_field_dot(args, span) {
                return Some(read);
            }
        }
        let host = |class: &str| self.host_class(class);
        let java = |class: &str| self.java_class_name(class);
        let bridge = JvmBridge { java: &java };
        let lowering = Lowering {
            host: &host,
            emulation: self.jdk_emulation,
            unregistered: if self.jvm_interop {
                &bridge
            } else {
                &RegistryOnly
            },
        };
        let lowered = lower(operator, args, span, &lowering);
        Some(lowered.and_then(|call| self.analyze(&call, false)))
    }
}

#[cfg(test)]
#[path = "../tests/unit/interop/mod.rs"]
mod tests;
