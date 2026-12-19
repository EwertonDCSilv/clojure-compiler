//! Generic JVM-bridge lowering of Java interop (ADR-0024 amendment, #459).
//!
//! Under `build --jvm-interop` ([`crate::AnalyzeOptions::jvm_interop`], #459),
//! an interop form that the ADR-0021 registry cannot lower becomes one call of
//! the `__cljn-jvm` primitive instead of E0140/E0141:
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
//! Internal opcode 7 reports whether the bridge is enabled. Opcodes 5 and 7
//! never start the JVM, and opcode 6 returns directly for native values. A registered instance member keeps its
//! native dispatcher for native receivers and calls the bridge for a Java
//! handle (see [`guarded_call`]).
//!
//! A member name `-f` is the public field `f` (#603): with no argument the
//! bridge reads it, with one it stores it, which is how [`field_set`] lowers
//! `set!`.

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

/// The name of unqualified symbol `form`, or `None`.
fn simple_symbol(form: &SForm) -> Option<&str> {
    match form.node.strip_meta() {
        Form::Symbol(Name { ns: None, name }) => Some(name),
        _ => None,
    }
}

/// `(set! place value)` on a Java field (#603), as the one-argument call of
/// member `-field` that the bridge reads as a field write: `(. target -f
/// value)` for `(.-f target)` and `(. target -f)`, and `(Class/-F value)` for
/// the static `Class/F`. `None` for any other `set!`.
pub(crate) fn field_set(args: &[SForm], span: Span) -> Option<SForm> {
    let [place, value] = args else {
        return None;
    };
    let form = |f: Form| Spanned::new(f, span);
    let write = |target: &SForm, field: &str| {
        let member = form(Form::sym(&format!("-{field}")));
        form(Form::List(vec![
            form(Form::sym(".")),
            target.clone(),
            member,
            value.clone(),
        ]))
    };
    match place.node.strip_meta() {
        Form::List(items) => match items.as_slice() {
            [head, target] => Some(write(target, simple_symbol(head)?.strip_prefix(".-")?)),
            [dot, target, member] if simple_symbol(dot) == Some(".") => {
                Some(write(target, simple_symbol(member)?.strip_prefix('-')?))
            }
            _ => None,
        },
        Form::Symbol(Name {
            ns: Some(class),
            name,
        }) => {
            let field = form(Form::Symbol(Name::qualified(class, format!("-{name}"))));
            Some(form(Form::List(vec![field, value.clone()])))
        }
        _ => None,
    }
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
