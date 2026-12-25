//! The `proxy` form of an emulated `java.lang.ThreadLocal` (#899).
//!
//! AOT compilation generates no JVM classes, so `proxy` is supported only in
//! the shape tools.reader's `default_data_readers.clj` uses:
//!
//! ```clojure
//! (proxy [ThreadLocal] [] (initialValue [] body...))
//! ```
//!
//! [`expand`] rewrites it to `(java.lang.ThreadLocal/withInitial (fn* []
//! body...))`, the JDK's own equivalent, whose emulated class resolves only
//! under `build --emulated-jdk-classes` (#893). Any other `proxy` form stays
//! unexpanded, so the analyzer reports `proxy` as an unresolved function
//! (E0101). The body cannot refer to `this`.

use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// Expands `(proxy [ThreadLocal] [] (initialValue [] body...))` (see the module
/// docs); returns `None` for another name or any other `proxy` form.
pub fn expand(name: &str, args: &[SForm], span: Span) -> Option<SForm> {
    if name != "proxy" {
        return None;
    }
    let [classes, constructor_args, method] = args else {
        return None;
    };
    if !names_only_thread_local(classes) || !is_empty_vector(constructor_args) {
        return None;
    }
    let body = initial_value_body(method)?;
    let form = |f: Form| Spanned::new(f, span);
    let mut thunk = vec![form(Form::sym("fn*")), form(Form::Vector(Vec::new()))];
    thunk.extend(body.iter().cloned());
    Some(form(Form::List(vec![
        form(Form::Symbol(Name::qualified(
            "java.lang.ThreadLocal",
            "withInitial",
        ))),
        form(Form::List(thunk)),
    ])))
}

/// Whether `classes` is the vector `[ThreadLocal]` or `[java.lang.ThreadLocal]`.
fn names_only_thread_local(classes: &SForm) -> bool {
    let Form::Vector(items) = classes.node.strip_meta() else {
        return false;
    };
    matches!(items.as_slice(), [class] if matches!(class.node.strip_meta(),
        Form::Symbol(n) if n.ns.is_none()
            && (n.name == "ThreadLocal" || n.name == "java.lang.ThreadLocal")))
}

/// Whether `form` is the empty vector `[]`.
fn is_empty_vector(form: &SForm) -> bool {
    matches!(form.node.strip_meta(), Form::Vector(items) if items.is_empty())
}

/// The body of method form `(initialValue [] body...)`, or `None` for another
/// method or a method with parameters.
fn initial_value_body(method: &SForm) -> Option<&[SForm]> {
    let Form::List(items) = method.node.strip_meta() else {
        return None;
    };
    let (name, rest) = items.split_first()?;
    let (params, body) = rest.split_first()?;
    let named = matches!(name.node.strip_meta(),
        Form::Symbol(n) if n.ns.is_none() && n.name == "initialValue");
    (named && is_empty_vector(params)).then_some(body)
}

#[cfg(test)]
#[path = "../../tests/unit/macros/proxy/mod.rs"]
mod tests;
