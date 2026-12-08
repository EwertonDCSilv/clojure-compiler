//! Generic JVM-bridge lowering of Java interop (ADR-0024 amendment, spike #437).
//!
//! **Spike code, not a product contract.** When the `CLJN_JVM_INTEROP`
//! environment variable is set at build time, an interop form that the ADR-0021
//! registry cannot lower becomes one call of the `__cljn-jvm` primitive instead
//! of E0140/E0141:
//!
//! `(__cljn-jvm opcode subject [payload...])`
//!
//! | Opcode | Form | Subject | Payload |
//! | --- | --- | --- | --- |
//! | 0 | `(Foo. a)` | class name | arguments |
//! | 1 | `(.m x a)` | receiver | method name, arguments |
//! | 2 | `(Foo/m a)` | class name | method name, arguments |
//! | 3 | `Foo/F` | class name | field name |
//! | 4 | `(instance? Foo x)` | class name | value |
//! | 5 | handle test | value | (none) |
//! | 6 | `catch Foo` | class name | value; false for non-handles |
//!
//! Opcodes 5 and 6 never start the JVM. A registered instance member keeps its
//! native dispatcher for native receivers and calls the bridge for a Java
//! handle (see [`guarded_call`]).

use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// The bridge operation of one lowered interop form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum JvmOp {
    /// Constructor call.
    New = 0,
    /// Instance method call.
    Call = 1,
    /// Static method call.
    Static = 2,
    /// Static field read.
    Field = 3,
    /// `instance?` of a Java class.
    InstanceP = 4,
    /// Whether a value is a Java handle; native, never starts the JVM.
    HandleP = 5,
    /// `instance?` restricted to Java handles, for `catch`.
    HandleInstanceP = 6,
}

/// Whether this build lowers unregistered interop through the JVM bridge.
///
/// Spike shortcut: an environment variable instead of the `--jvm-interop` flag
/// and class index that ADR-0024 specifies.
pub(crate) fn enabled() -> bool {
    std::env::var_os("CLJN_JVM_INTEROP").is_some()
}

/// The fully qualified Java name of `name` as written, after `:import`
/// resolution produced `imported`: unqualified names are `java.lang` classes.
pub(crate) fn java_name(imported: &str) -> String {
    if imported.contains('.') {
        imported.to_string()
    } else {
        format!("java.lang.{imported}")
    }
}

/// A string literal at `span`.
pub(crate) fn string(text: &str, span: Span) -> SForm {
    Spanned::new(Form::Str(text.to_string()), span)
}

/// `(clojure.core/__cljn-jvm op subject [payload...])` at `span`.
pub(crate) fn bridge_call(op: JvmOp, subject: SForm, payload: Vec<SForm>, span: Span) -> SForm {
    let head = Spanned::new(
        Form::Symbol(Name::qualified("clojure.core", "__cljn-jvm")),
        span,
    );
    let opcode = Spanned::new(Form::Int(op as i64), span);
    let payload = Spanned::new(Form::Vector(payload), span);
    Spanned::new(Form::List(vec![head, opcode, subject, payload]), span)
}

/// `[name args...]`: the payload of a call of member `name`.
pub(crate) fn member_payload(name: &str, args: &[SForm], span: Span) -> Vec<SForm> {
    let mut payload = vec![string(name, span)];
    payload.extend(args.iter().cloned());
    payload
}

/// Calls the registered dispatcher `native` for a native receiver and the
/// bridge for a Java handle, evaluating the receiver and arguments once:
///
/// `(let* [r target a0 arg0 ...] (if (handle? r) (bridge r m a0...) (native r a0...)))`
pub(crate) fn guarded_call(
    (method, native): (&str, SForm),
    target: &SForm,
    args: &[SForm],
    span: Span,
) -> SForm {
    let symbol = |n: &str| Spanned::new(Form::sym(n), span);
    let receiver = "__cljn-jvm-receiver";
    let names: Vec<String> = (0..args.len())
        .map(|i| format!("__cljn-jvm-arg{i}"))
        .collect();
    let mut bindings = vec![symbol(receiver), target.clone()];
    for (name, arg) in names.iter().zip(args) {
        bindings.extend([symbol(name), arg.clone()]);
    }
    let locals: Vec<SForm> = names.iter().map(|n| symbol(n)).collect();
    let handle_test = bridge_call(JvmOp::HandleP, symbol(receiver), Vec::new(), span);
    let bridge = bridge_call(
        JvmOp::Call,
        symbol(receiver),
        member_payload(method, &locals, span),
        span,
    );
    let Form::List(native_items) = native.node else {
        return native;
    };
    let mut native_call = vec![native_items[0].clone(), symbol(receiver)];
    native_call.extend(locals);
    let branch = Spanned::new(
        Form::List(vec![
            symbol("if"),
            handle_test,
            bridge,
            Spanned::new(Form::List(native_call), span),
        ]),
        span,
    );
    Spanned::new(
        Form::List(vec![
            symbol("let*"),
            Spanned::new(Form::Vector(bindings), span),
            branch,
        ]),
        span,
    )
}

#[cfg(test)]
#[path = "../tests/unit/jvm_interop/mod.rs"]
mod tests;
