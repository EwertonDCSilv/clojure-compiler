//! Protocol extensions of a type computed at run time (#1355).
//!
//! On the JVM, `extend-type` and `extend-protocol` with a target that is not a
//! class name, such as schema's `(class @(resolve 'double))`, expand to
//! `(extend target P {:m (fn ...)})`, which evaluates the target when it runs.
//! The core-macro expander makes the same rewrite with
//! [`expand_extend_type`], and [`crate::lexical_extend`] registers the methods
//! of such an `extend` for the dispatch keys of the class value the target
//! evaluates to, looked up in the table of [`class_keys_table`]:
//!
//! - a class of native values, such as `clojure.lang.PersistentArrayMap`, gives
//!   the keys a literal `extend-type` of that class registers;
//! - any other class value, such as a host class or a record name keyword,
//!   is its own key, as a literal extension of it registers;
//! - a class of functions gives no key. Every native function shares the class
//!   `clojure.lang.IFn`, while the JVM gives each function its own class, so
//!   an extension of the class of one function reaches no other function there.
//!   Natively it extends nothing, and calling the method on that function
//!   throws as for a value without an implementation.

use crate::analysis::Analyzer;
use crate::ast::Ast;
use clojure_expand::class_values::HIERARCHY_CLASSES;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// The dispatch key of native functions.
///
/// ABI: the `T_FN` key of `cljn_type_key` in `runtime/60_records_and_dispatch.c`.
const FUNCTION_KEY: i64 = 1003;

/// Class values of native values that [`HIERARCHY_CLASSES`] does not list.
const OTHER_NATIVE_CLASSES: &[&str] = &[
    "java.lang.Character",
    "clojure.lang.Atom",
    "clojure.lang.Volatile",
    "clojure.lang.Delay",
    "clojure.lang.IDeref",
    "clojure.lang.IRef",
    "clojure.lang.IReference",
    "clojure.lang.IPending",
    "clojure.lang.IBlockingDeref",
];

/// Whether `target`, the type operand of `extend`, is computed at run time:
/// a call, such as `(class x)`. A symbol is a type name, as in the bootstrap
/// interpreter, whose `extend` is a macro; `nil` and other literals are not
/// computed.
pub(crate) fn is_computed(target: &SForm) -> bool {
    matches!(target.node.strip_meta(), Form::List(items) if !items.is_empty())
}

/// Rewrites `(extend-type target P (m fn-tail) ... Q ...)` (`args` after the
/// head) with a computed `target` as `(extend target P {:m (fn fn-tail)} ...)`,
/// as the JVM's `extend-type` does. `None` when the target is not a call:
/// top-level analysis handles `nil` and type names, and reports literals.
/// Also `None` for a malformed form.
pub(crate) fn expand_extend_type(args: &[SForm], span: Span) -> Option<SForm> {
    let (target, specs) = args.split_first()?;
    if !is_computed(target) {
        return None;
    }
    let mut items = vec![clojure_expand::core_symbol("extend", span), target.clone()];
    let mut methods: Option<Vec<(SForm, SForm)>> = None;
    for spec in specs {
        match spec.node.strip_meta() {
            Form::Symbol(_) => {
                if let Some(done) = methods.take() {
                    items.push(Spanned::new(Form::Map(done), span));
                }
                items.push(spec.clone());
                methods = Some(Vec::new());
            }
            Form::List(parts) => methods.as_mut()?.push(method_entry(parts, spec.span)?),
            _ => return None,
        }
    }
    items.push(Spanned::new(Form::Map(methods?), span));
    Some(Spanned::new(Form::List(items), span))
}

/// The `:m (fn fn-tail)` entry of method `(m fn-tail)`.
fn method_entry(parts: &[SForm], span: Span) -> Option<(SForm, SForm)> {
    let (name, tail) = parts.split_first()?;
    let Form::Symbol(name) = name.node.strip_meta() else {
        return None;
    };
    if tail.is_empty() {
        return None;
    }
    let key = Spanned::new(Form::Keyword(Name::simple(name.name.clone())), span);
    let function = std::iter::once(clojure_expand::core_symbol("fn", span))
        .chain(tail.iter().cloned())
        .collect();
    Some((key, Spanned::new(Form::List(function), span)))
}

/// The map from each class value of native values to the vector of its
/// dispatch keys, as a literal form at `span`; classes of functions map to
/// `[]`. A class value missing from it is its own key.
pub(crate) fn class_keys_table(an: &Analyzer<'_>, span: Span) -> SForm {
    let node = |form: Form| Spanned::new(form, span);
    let entries = HIERARCHY_CLASSES
        .iter()
        .chain(OTHER_NATIVE_CLASSES.iter())
        .filter_map(|class| {
            let keys = crate::extend_type::dispatch_keys(class, an)?;
            let keys: Vec<SForm> = keys.iter().filter_map(|key| key_form(key, span)).collect();
            Some((quoted(class, span), node(Form::Vector(keys))))
        })
        .collect();
    node(Form::Map(entries))
}

/// The literal form of dispatch key `key`, or `None` for the key of
/// functions, which a computed class never extends.
fn key_form(key: &Ast, span: Span) -> Option<SForm> {
    let node = |form: Form| Spanned::new(form, span);
    match key {
        Ast::Int(FUNCTION_KEY) => None,
        Ast::Int(code) => Some(node(Form::Int(*code))),
        Ast::Symbol(class) => Some(quoted(class, span)),
        Ast::Keyword(name) => Some(node(Form::Keyword(Name::simple(name.clone())))),
        _ => None,
    }
}

/// `(quote name)` at `span`.
fn quoted(name: &str, span: Span) -> SForm {
    let node = |form: Form| Spanned::new(form, span);
    node(Form::List(vec![
        node(Form::sym("quote")),
        node(Form::Symbol(Name::simple(name))),
    ]))
}

#[cfg(test)]
#[path = "../tests/unit/computed_extend/mod.rs"]
mod tests;
