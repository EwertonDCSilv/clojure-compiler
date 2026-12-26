//! Java interop calls evaluated by the bootstrap interpreter (#1235).
//!
//! The interpreter lowers `(.method target args)`, `(. target method args)`,
//! `(.. target steps)`, `(Class. args)`, `(new Class args)`,
//! `(Class/member args)` and `Class/FIELD` with the analyzer's rules,
//! [`clojure_expand::interop_call`], into calls of the compiled-core
//! functions that implement the registered members (ADR-0021). Those
//! functions load on first use ([`crate::core_on_demand`]), so a member runs
//! the code the executable runs. A class resolves by its fully qualified
//! name, its implicit `java.lang` short name, or an `:import` of the code
//! namespace, with the emulated JDK classes enabled, as a default build
//! resolves them (#893).
//!
//! As in the analyzer, interop comes after locals and definitions: a local or
//! a global named by the operator, such as the build-time natives of
//! [`crate::host`] (`System/getProperty`) and [`crate::host_methods`]
//! (`.substring`), keeps its meaning. An unregistered class or member fails
//! with the analyzer's E0140 or E0141 message. A class name written as a
//! value evaluates to its class name symbol, as in the analyzer
//! ([`clojure_expand::class_values`]), the symbol the compiled core's `class`
//! returns for its instances.
//!
//! The interpreter has no JVM bridge: `__cljn-jvm`, which the compiled core
//! calls to test for a Java handle, reports none, and its other operations
//! fail. The class tables of `Class/forName` and `.getConstructors` are
//! calls of functions only the analyzer synthesizes.

use crate::{Control, EvalError, Interp};
use clojure_expand::class_values::class_value;
use clojure_expand::host_classes::{find_class, HostClass, JdkEmulation};
use clojure_expand::interop_call::looks_like_class;
use clojure_expand::interop_call::{classify, lower, static_field_read, Lowering};
use clojure_span::Span;
use clojure_syntax::{Form, Name, SForm};
use clojure_value::{NativeFn, Scope, Value};
use std::rc::Rc;

/// The `__cljn-jvm` operations that answer false without a bridge:
/// `HandleP` and `HandleInstanceP` of the analyzer's `JvmOp`, and the
/// runtime's `JVM_OP_ENABLED_P` (7) that `to-array` asks (#1259).
const NO_BRIDGE_TESTS: [i64; 3] = [5, 6, 7];

/// Installs `__cljn-jvm` without a bridge: no value is a Java handle and the
/// bridge is never enabled.
pub(crate) fn install(it: &mut Interp) {
    let jvm = |args: &[Value]| match args.first() {
        Some(Value::Int(op)) if NO_BRIDGE_TESTS.contains(op) => Ok(Value::Bool(false)),
        _ => Err("ponte JVM indisponível no interpretador de bootstrap".to_string()),
    };
    it.define(
        "__cljn-jvm",
        Value::Native(NativeFn::new("__cljn-jvm", jvm)),
    );
}

impl Interp {
    /// The registered class `name` denotes in the code namespace: by fully
    /// qualified name, implicit `java.lang` short name, or `:import`.
    fn host_class(&self, name: &str) -> Option<&'static HostClass> {
        find_class(name, JdkEmulation::Enabled).or_else(|| {
            let imported = self.imported_class(name)?;
            find_class(imported, JdkEmulation::Enabled)
        })
    }

    /// The compiled-core call that interop call `items` lowers to, or `None`
    /// when its operator is not an interop operator, or names a local or a
    /// global.
    ///
    /// # Errors
    ///
    /// Returns the E0140 or E0141 message of an unregistered class or member.
    pub(crate) fn lower_interop(
        &self,
        items: &[SForm],
        env: &Option<Rc<Scope>>,
        span: Span,
    ) -> Result<Option<SForm>, Control> {
        let Some((head, args)) = items.split_first() else {
            return Ok(None);
        };
        let Form::Symbol(name) = head.node.strip_meta() else {
            return Ok(None);
        };
        let Some(operator) = classify(name.ns.as_deref(), &name.name) else {
            return Ok(None);
        };
        if self.names_value(name, env) && !self.calls_bootstrap_field(name, args) {
            return Ok(None);
        }
        let host = |class: &str| self.host_class(class);
        let lowering = Lowering {
            host: &host,
            emulation: JdkEmulation::Enabled,
            // Declared types construct and read their fields (#1267).
            unregistered: &crate::types::TypeInterop(self),
        };
        lower(operator, args, span, &lowering)
            .map(Some)
            .map_err(|diagnostic| EvalError::at(diagnostic.message, span).into())
    }

    /// The read of registered static field `n`, `Class/FIELD`, or `None`.
    pub(crate) fn static_field_form(&self, n: &Name, span: Span) -> Option<SForm> {
        let class = n.ns.as_deref()?;
        let host = |class: &str| self.host_class(class);
        static_field_read((class, &n.name), span, &host)
    }

    /// The class name symbol unqualified symbol `n` evaluates to when it
    /// names a class, by its `:import` in the code namespace (see
    /// [`class_value`]) or as a declared `deftype` or `defrecord`
    /// (#1267), or `None`.
    pub(crate) fn class_symbol(&self, n: &Name) -> Option<Value> {
        if n.ns.is_some() || !looks_like_class(&n.name) {
            return None;
        }
        let full = self.imported_class(&n.name).unwrap_or(&n.name);
        if self.types.declares(full) || self.protocol_interface(full) {
            return Some(Value::symbol(Name::simple(full)));
        }
        let host = |class: &str| self.host_class(class);
        let class = class_value(&n.name, full, &host)?;
        Some(Value::symbol(Name::simple(class)))
    }

    /// Whether `full`, `pkg.Proto`, names the interface of protocol `Proto`
    /// that namespace `pkg` (with `_` for `-`) defines, as schema.core writes
    /// `schema.core.Schema` (#1349): its global holds the protocol map.
    fn protocol_interface(&self, full: &str) -> bool {
        let Some((package, short)) = full.rsplit_once('.') else {
            return false;
        };
        let global = format!("{}/{short}", package.replace('_', "-"));
        self.globals
            .get(&global)
            .is_some_and(crate::types::is_protocol)
    }

    /// Whether a registered static field installed as a bootstrap constant is
    /// written as a zero-argument call. Callable Vars and aliases keep precedence.
    fn calls_bootstrap_field(&self, name: &Name, args: &[SForm]) -> bool {
        let Some(class) = name.ns.as_deref().filter(|class| self.names_class(class)) else {
            return false;
        };
        args.is_empty()
            && self.global(name).is_some_and(|value| !value.is_callable())
            && self
                .host_class(class)
                .is_some_and(|host| host.fields.contains(&name.name.as_str()))
    }

    /// Whether `name` is a local of `env` or a global, which an interop
    /// operator of the same spelling leaves alone.
    fn names_value(&self, name: &Name, env: &Option<Rc<Scope>>) -> bool {
        let local = name.ns.is_none()
            && env
                .as_ref()
                .is_some_and(|scope| scope.lookup(&name.name).is_some());
        local || self.global(name).is_some()
    }
}

#[cfg(test)]
#[path = "../tests/unit/host_interop/mod.rs"]
mod tests;
