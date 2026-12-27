//! Reified `clojure.lang` interfaces and `Object` methods in the interpreter
//! (#1366).
//!
//! `reify` builds the map `{:clojure.core/reify {section {method fn}}}`
//! (`__reify` in `core.clj`), where a section of a `clojure.lang` interface or
//! of `Object` is keyed by its class name, such as `"clojure.lang.Counted"`.
//! The core natives cannot call interpreted code, so [`Interp::reified_native`]
//! runs at the native call site: when the first argument of `count`, `get`,
//! `nth`, `seq`, `deref` (its native `__deref`), `hash` or `=`, or any argument of `str`, is a reified
//! object with the matching method, the method runs instead of the native.
//! [`Interp::reified_invoke`] calls a reified `IFn`. `meta` and `with-meta`
//! keep working on the map. Natives that hash or compare their items, such as
//! a set's, still see the map, not `hashCode` or `equals`.

use crate::expansion_state::call_native;
use crate::{primitives, Control, EvalError, Interp, E};
use clojure_span::Span;
use clojure_syntax::Name;
use clojure_value::{List, NativeFn, Value};

/// The key of a reified object's sections.
const REIFY: (&str, &str) = ("clojure.core", "reify");

/// `(native, argument count, interface, method)`: the natives whose first
/// argument dispatches to a reified method of that arity.
const DISPATCH: [(&str, usize, &str, &str); 9] = [
    ("count", 1, "clojure.lang.Counted", "count"),
    ("get", 2, "clojure.lang.ILookup", "valAt"),
    ("get", 3, "clojure.lang.ILookup", "valAt"),
    ("nth", 2, "clojure.lang.Indexed", "nth"),
    ("nth", 3, "clojure.lang.Indexed", "nth"),
    ("seq", 1, "clojure.lang.Seqable", "seq"),
    ("__deref", 1, "clojure.lang.IDeref", "deref"),
    ("=", 2, "java.lang.Object", "equals"),
    ("hash", 1, "clojure.lang.IHashEq", "hasheq"),
];

/// The function of `method` in the `interface` section of the reified object
/// `value`, or `None` when `value` is not reified or lacks it.
fn method(value: &Value, interface: &str, method: &str) -> Option<Value> {
    let key = Value::keyword(Name::qualified(REIFY.0, REIFY.1));
    let sections = match value.unmeta() {
        Value::Map(map) => map.get(&key)?.clone(),
        _ => return None,
    };
    let section = primitives::get(&sections, &Value::str(interface));
    match primitives::get(&section, &Value::str(method)) {
        Value::Nil => None,
        function => Some(function),
    }
}

/// Whether the reified object `value` is an instance of `class`: of a core
/// interface or `Object` that one of its sections names, and, as every JVM
/// `reify`, of `clojure.lang.IObj` and `clojure.lang.IMeta`; `None` when
/// `value` is not reified or `class` is no such interface.
pub(crate) fn instance(value: &Value, class: &str) -> Option<bool> {
    let key = Value::keyword(Name::qualified(REIFY.0, REIFY.1));
    let Value::Map(map) = value.unmeta() else {
        return None;
    };
    let sections = map.get(&key)?;
    if matches!(
        class,
        "clojure.lang.IObj" | "clojure.lang.IMeta" | "java.lang.Object"
    ) {
        return Some(true);
    }
    let interface = DISPATCH
        .iter()
        .any(|&(.., interface, _)| interface == class)
        || class == "clojure.lang.IFn";
    interface.then(|| primitives::get(sections, &Value::str(class)) != Value::Nil)
}

/// Whether `value` declares the nominal protocol class `class` in reify.
pub(crate) fn implements_protocol(value: &Value, class: &str) -> bool {
    let Some((package, interface)) = class.rsplit_once('.') else {
        return false;
    };
    let Value::Map(map) = value.unmeta() else {
        return false;
    };
    let key = Value::keyword(Name::qualified(REIFY.0, REIFY.1));
    map.get(&key).is_some_and(|sections| {
        let protocol = Value::str(format!("{}/{interface}", package.replace('_', "-")));
        primitives::get(sections, &protocol) != Value::Nil
    })
}

/// The method that native `name` with `args` dispatches to, with the
/// arguments to pass it: the receiver first.
fn dispatch(name: &str, args: &[Value]) -> Option<Value> {
    let receiver = args.first()?;
    let found = DISPATCH
        .iter()
        .filter(|&&(native, count, ..)| native == name && count == args.len())
        .find_map(|&(_, _, interface, m)| method(receiver, interface, m));
    match (found, name) {
        (None, "hash") => method(receiver, "java.lang.Object", "hashCode"),
        (found, _) => found,
    }
}

impl Interp {
    /// The result of native `native` with `args` when a reified object
    /// implements it (see the module documentation), or `None` to run the
    /// native.
    ///
    /// # Errors
    ///
    /// Returns the failure of the method, or of the native on another
    /// argument of `str`.
    pub(crate) fn reified_native(
        &mut self,
        native: &NativeFn,
        args: &[Value],
        span: Option<Span>,
    ) -> Option<E> {
        let name = native.name.as_str();
        if name == "str" {
            return self.reified_str(native, args, span);
        }
        let nominal = match (name, args) {
            ("=", [receiver, _]) => self.deftype_object_method(receiver, "equals"),
            ("hash", [receiver]) => self.deftype_object_method(receiver, "hashCode"),
            _ => None,
        };
        let function = nominal.or_else(|| dispatch(name, args))?;
        Some(self.invoke(&function, args.to_vec(), span))
    }

    /// `str` of `args` when one is a reified object with `toString`: each
    /// such argument's method text, and the native `str` of the others,
    /// concatenated; `None` when no argument has the method.
    fn reified_str(&mut self, native: &NativeFn, args: &[Value], span: Option<Span>) -> Option<E> {
        let methods: Vec<Option<Value>> = args
            .iter()
            .map(|arg| {
                self.deftype_object_method(arg, "toString")
                    .or_else(|| method(arg, "java.lang.Object", "toString"))
            })
            .collect();
        if methods.iter().all(Option::is_none) {
            return None;
        }
        let mut text = String::new();
        for (arg, to_string) in args.iter().zip(methods) {
            let piece = match to_string {
                Some(function) => self.invoke(&function, vec![arg.clone()], span),
                None => call_native(native, std::slice::from_ref(arg))
                    .map_err(|msg| Control::Err(EvalError { msg, span })),
            };
            match piece {
                Ok(Value::Str(s)) => text.push_str(&s),
                Ok(Value::Nil) => {}
                Ok(other) => text.push_str(&clojure_value::str_text(&other)),
                Err(error) => return Some(Err(error)),
            }
        }
        Some(Ok(Value::str(text)))
    }

    /// The call of the reified object `f` with `args`: its `invoke` method
    /// with the object first, or its `applyTo` with the arguments as a list.
    /// Gives `args` back when `f` implements neither.
    pub(crate) fn reified_invoke(
        &mut self,
        f: &Value,
        args: Vec<Value>,
        span: Option<Span>,
    ) -> Result<E, Vec<Value>> {
        if let Some(invoke) = method(f, "clojure.lang.IFn", "invoke") {
            let mut with_self = vec![f.clone()];
            with_self.extend(args);
            return Ok(self.invoke(&invoke, with_self, span));
        }
        match method(f, "clojure.lang.IFn", "applyTo") {
            Some(apply_to) => {
                let listed = Value::List(List::from_vec(args));
                Ok(self.invoke(&apply_to, vec![f.clone(), listed], span))
            }
            None => Err(args),
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/reified/mod.rs"]
mod tests;
