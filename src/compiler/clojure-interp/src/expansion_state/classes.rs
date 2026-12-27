//! The JVM classes that build-time `instance?` and `class?` know (#1071).
//!
//! Each class maps to the interpreter values that would be its instances on
//! the JVM. A `java.lang` class may be written by its simple name, as Clojure
//! imports the package; exception classes come from [`crate::exceptions`]. A
//! seq here is always a list, so it is an `IPersistentList` as well, where the
//! JVM's `(seq [1])` is not.

use crate::exceptions;
use clojure_expand::class_hierarchy;
use clojure_expand::host_classes::{find_class, superclass_name, JdkEmulation};
use clojure_value::{CellKind, Value};

/// Whether `class`, a simple `java.lang` or fully qualified name, is known.
pub(super) fn known(class: &str) -> bool {
    instance(class, &Value::Nil).is_some()
}

/// Whether `value` is an instance of `class`, or `None` for an unknown class.
/// A record is an instance of its own class and of `clojure.lang.IRecord`
/// besides the map interfaces (#1267), but not of `APersistentMap`.
pub(super) fn instance(class: &str, value: &Value) -> Option<bool> {
    if let Some(record) = value.record_type() {
        if *record.class == *class || class == "clojure.lang.IRecord" {
            return Some(true);
        }
        if class == "clojure.lang.APersistentMap" {
            return Some(false);
        }
    }
    let value = value.unmeta();
    // An array class such as `[J` is a binary name, not a java.lang one (#1355).
    let qualified = match class.contains('.') || class.starts_with('[') {
        true => class.to_string(),
        false => format!("java.lang.{class}"),
    };
    if let Some(throwable) = exceptions::resolve_class(class) {
        return Some(matches!(value, Value::Exception(e) if exceptions::is_a(&e.class, throwable)));
    }
    if matches!(value, Value::Host(object) if object.class == "java.util.ArrayList")
        && matches!(
            qualified.as_str(),
            "java.util.List"
                | "java.util.Collection"
                | "java.util.RandomAccess"
                | "java.lang.Iterable"
        )
    {
        return Some(true);
    }
    if matches!(
        qualified.as_str(),
        "java.util.List" | "java.util.Collection" | "java.lang.Iterable"
    ) && matches!(value, Value::Host(object) if object.class == "java.util.LinkedList")
    {
        return Some(true);
    }
    value_instance(&qualified, value)
}

/// Whether `value` is an instance of the non-exception class `class`.
fn value_instance(class: &str, value: &Value) -> Option<bool> {
    use Value as V;
    Some(match class {
        "clojure.lang.Agent" => {
            matches!(value, Value::Host(object) if object.class == class)
        }
        "java.lang.Object" => !matches!(value, V::Nil),
        "java.lang.String" | "java.lang.CharSequence" => matches!(value, V::Str(_)),
        "java.lang.Number" => match value {
            V::Int(_) | V::BigInt(_) | V::Float(_) => true,
            V::Host(object) => object.boxed_number().is_some(),
            _ => false,
        },
        "java.lang.Long" => matches!(value, V::Int(_)),
        "java.lang.Double" => matches!(value, V::Float(_)),
        "clojure.lang.BigInt" => matches!(value, V::BigInt(_)),
        "java.lang.Boolean" => matches!(value, V::Bool(_)),
        "java.lang.Character" => matches!(value, V::Char(_)),
        "clojure.lang.Keyword" => matches!(value, V::Keyword(_)),
        "clojure.lang.Symbol" => matches!(value, V::Symbol(_)),
        "clojure.lang.Named" => matches!(value, V::Keyword(_) | V::Symbol(_)),
        "java.util.regex.Pattern" => matches!(value, V::Regex(_)),
        "clojure.lang.Atom" | "clojure.lang.IAtom" => {
            matches!(value, V::Atom(cell) if cell.kind == CellKind::Atom)
        }
        "clojure.lang.Volatile" => {
            matches!(value, V::Atom(cell) if cell.kind == CellKind::Volatile)
        }
        // `reduced` builds a host object; Reduced is an IDeref on the JVM (#1346).
        "clojure.lang.IDeref" => {
            matches!(value, V::Atom(_) | V::Var(_) | V::Delay(_))
                || matches!(value, V::Host(object) if matches!(
                    object.class.as_str(),
                    "clojure.lang.Reduced" | "clojure.lang.Agent" | "clojure.core.Promise"
                ))
        }
        "clojure.lang.IRef" => is_iref(value),
        "clojure.lang.IReference" => is_iref(value) || matches!(value, V::Namespace(_)),
        "clojure.lang.IBlockingDeref" => matches!(value, V::Delay(cell) if cell.future),
        "clojure.lang.Delay" => matches!(value, V::Delay(cell) if !cell.future),
        // Struct maps (#1349) are not native; a record is
        // an IRecord above, and, as in compiled code, no value is a
        // clojure.lang.Cons (#1280).
        "clojure.lang.PersistentStructMap" | "clojure.lang.IRecord" | "clojure.lang.Cons" => false,
        "clojure.lang.Associative" => matches!(value, V::Map(_) | V::Vector(_)),
        // The scalars, names and vectors that implement compareTo (#1280).
        "java.lang.Comparable" => matches!(
            value,
            V::Int(_)
                | V::Float(_)
                | V::Str(_)
                | V::Char(_)
                | V::Bool(_)
                | V::Keyword(_)
                | V::Symbol(_)
                | V::Vector(_)
        ),
        // Class values are dotted symbols with a capitalized last segment, as
        // the runtime's protocol key decides (#1349).
        "java.lang.Class" => matches!(value, V::Symbol(n) if n.ns.is_none()
            && n.name.contains('.')
            && clojure_expand::interop_call::looks_like_class(&n.name)),
        // Delays, futures and lazy seqs report whether they are realized (#1351).
        "clojure.lang.IPending" => matches!(value, V::Delay(_) | V::LazySeq(_)),
        "java.util.concurrent.Future" => matches!(value, V::Delay(cell) if cell.future),
        "clojure.lang.Var" => matches!(value, V::Var(_)),
        "clojure.lang.Namespace" => matches!(value, V::Namespace(_)),
        "clojure.lang.Fn" => matches!(value, V::Fn(_) | V::Native(_)),
        // AFunction implements Comparator, so any function orders a sorted
        // collection (#1392).
        "java.util.Comparator" => matches!(value, V::Fn(_) | V::Native(_)),
        _ => return collection_instance(class, value),
    })
}

/// Vars and atoms are the native objects implementing JVM IRef.
fn is_iref(value: &Value) -> bool {
    matches!(value, Value::Var(_))
        || matches!(value, Value::Atom(cell) if cell.kind == CellKind::Atom)
}

/// Whether `value` is a sorted map or set (#1392).
fn is_sorted(value: &Value) -> bool {
    match value.unmeta() {
        Value::Map(map) => map.sorted_pairs().is_some(),
        Value::Set(set) => set.sorted_items().is_some(),
        _ => false,
    }
}

/// Whether `value` is a seq: a list, a lazy seq or a cons cell (#1198).
fn is_seq(value: &Value) -> bool {
    matches!(value, Value::List(_) | Value::LazySeq(_) | Value::Cons(_))
}

/// Whether `value` is an instance of the collection or function interface
/// `class`, or `None` for an unknown class.
fn collection_instance(class: &str, value: &Value) -> Option<bool> {
    use Value as V;
    Some(match class {
        "clojure.lang.IPersistentVector" | "clojure.lang.APersistentVector" => {
            matches!(value, V::Vector(_))
        }
        // A map entry is a `[key value]` vector here, so every two-item
        // vector is one, where the JVM's `[1 2]` is not (#1270).
        "clojure.lang.MapEntry"
        | "clojure.lang.AMapEntry"
        | "clojure.lang.IMapEntry"
        | "java.util.Map$Entry" => {
            matches!(value, V::Vector(items) if items.len() == 2)
        }
        "clojure.lang.IPersistentMap" | "clojure.lang.APersistentMap" | "java.util.Map" => {
            matches!(value, V::Map(_))
        }
        "clojure.lang.IPersistentSet" | "clojure.lang.APersistentSet" | "java.util.Set" => {
            matches!(value, V::Set(_))
        }
        "clojure.lang.Sorted" => is_sorted(value),
        "clojure.lang.Reversible" => matches!(value, V::Vector(_)) || is_sorted(value),
        "clojure.lang.IPersistentList" => matches!(value, V::List(_)),
        "clojure.lang.ISeq" => is_seq(value),
        "clojure.lang.LazySeq" => matches!(value, V::LazySeq(_)),
        "clojure.lang.Sequential" | "java.util.List" => {
            is_seq(value) || matches!(value, V::Vector(_))
        }
        "java.util.Collection" => is_seq(value) || matches!(value, V::Vector(_) | V::Set(_)),
        "java.util.Iterator" => {
            matches!(value, V::Host(object) if object.class == "clojure.lang.SeqIterator")
        }
        "java.util.RandomAccess" => matches!(value, V::Vector(_)),
        "java.lang.Iterable" => {
            is_seq(value) || matches!(value, V::Map(_) | V::Vector(_) | V::Set(_))
        }
        "clojure.lang.IPersistentCollection" => {
            is_seq(value) || matches!(value, V::Vector(_) | V::Map(_) | V::Set(_))
        }
        "clojure.lang.IFn" => matches!(
            value,
            V::Fn(_)
                | V::Native(_)
                | V::Var(_)
                | V::Keyword(_)
                | V::Symbol(_)
                | V::Map(_)
                | V::Set(_)
                | V::Vector(_)
        ),
        "clojure.lang.IObj" | "clojure.lang.IMeta" => matches!(
            value,
            V::Symbol(_)
                | V::List(_)
                | V::LazySeq(_)
                | V::Cons(_)
                | V::Vector(_)
                | V::Map(_)
                | V::Set(_)
                | V::Fn(_)
                | V::Native(_)
        ),
        _ => return host_class_instance(class, value),
    })
}

/// Whether `value` is an instance of `class` by its own class name or, for
/// a host object such as a `core.async` channel (#1247), by a registered
/// class it inherits from; `None` for a class neither registered nor the
/// value's own.
fn host_class_instance(class: &str, value: &Value) -> Option<bool> {
    if matches!(class, "clojure.lang.Seqable" | "clojure.lang.IReduceInit")
        && matches!(value, Value::Host(object) if object.class == "clojure.core.Iteration")
    {
        return Some(true);
    }

    let mut current = Some(class_name(value));
    while let Some(name) = current {
        if name == class {
            return Some(true);
        }
        current = superclass_name(&name).map(str::to_owned);
    }
    find_class(class, JdkEmulation::Enabled).map(|_| false)
}

/// Whether class name `child` is `ancestor` or below it, as `isa?` compares
/// classes (#1272): through the native runtime's parent table of superclasses
/// and interfaces ([`clojure_expand::class_hierarchy`], #1305) and the
/// superclass chain of the host registry, or `java.lang.Object` for a known
/// class. Terminates because both hierarchies are acyclic.
pub(super) fn class_isa(child: &str, ancestor: &str) -> bool {
    if ancestor == "java.lang.Object" && child.contains('.') && known(child) {
        return true;
    }
    child == ancestor
        || class_hierarchy::parents(child)
            .iter()
            .copied()
            .chain(superclass_name(child))
            .any(|parent| class_isa(parent, ancestor))
}

/// Packages whose classes a protocol extension may name by their simple
/// name, as an `:import` of the class makes them, besides `java.lang`.
const IMPORTED_PACKAGES: [&str; 3] = ["java.util.regex.", "java.util.", "clojure.lang."];

/// The short type names that an extension in compiled code accepts besides
/// the JVM's, with the class each stands for here, as the analyzer's
/// `type_names::dispatch_code` maps them (#1267): `Vector` is the persistent
/// vector, not `java.util.Vector`, and `List` a list or seq.
const NATIVE_TYPE_NAMES: [(&str, &str); 11] = [
    ("Int", "java.lang.Long"),
    ("Integer", "java.lang.Long"),
    ("List", "clojure.lang.ISeq"),
    ("Seq", "clojure.lang.ISeq"),
    ("Fn", "clojure.lang.Fn"),
    ("Function", "clojure.lang.Fn"),
    ("Vector", "clojure.lang.IPersistentVector"),
    ("Map", "clojure.lang.IPersistentMap"),
    ("Set", "clojure.lang.IPersistentSet"),
    ("Nil", "nil"),
    ("Bool", "java.lang.Boolean"),
];

/// Whether a protocol extension for the type named `type_name` applies to
/// `value` (#1224): `nil` for nil, else a class by full name, by `java.lang`
/// simple name or by the simple name of a class of [`IMPORTED_PACKAGES`].
/// A native type name of [`NATIVE_TYPE_NAMES`] stands for its class. An
/// unknown class applies to no value.
pub(super) fn extension_applies(type_name: &str, value: &Value) -> bool {
    let type_name = NATIVE_TYPE_NAMES
        .iter()
        .find(|(native, _)| *native == type_name)
        .map_or(type_name, |(_, class)| class);
    if type_name == "nil" {
        return matches!(value, Value::Nil);
    }
    let imported = || {
        IMPORTED_PACKAGES
            .iter()
            .find_map(|package| instance(&format!("{package}{type_name}"), value))
    };
    let simple = !type_name.contains('.');
    instance(type_name, value)
        .or_else(|| simple.then(imported).flatten())
        .unwrap_or(false)
}

/// How specific an extension for the type named `type_name` is: the depth of
/// an exception class in its hierarchy, else its rank in
/// [`COLLECTION_CLASS_RANKS`], else its [`host_class_depth`], else 0, as for
/// an interface. Protocol dispatch
/// prefers the deeper of two applicable extensions, as the JVM prefers a
/// subclass and a superclass to an interface.
pub(super) fn extension_depth(type_name: &str) -> usize {
    let ranked = || {
        COLLECTION_CLASS_RANKS
            .iter()
            .find(|(class, _)| *class == type_name || class.rsplit('.').next() == Some(type_name))
            .map_or(0, |(_, rank)| *rank)
    };
    let ranked_or_host = || match ranked() {
        0 => host_class_depth(type_name),
        rank => rank,
    };
    exceptions::resolve_class(type_name).map_or_else(ranked_or_host, exceptions::depth)
}

/// The number of registered superclasses above host class `type_name`, so a
/// subclass such as `java.io.PushbackReader` ranks before `java.io.Reader`,
/// as the JVM walks the superclass chain (#1358); 0 for an unregistered
/// class. Terminates because the registry's hierarchy is acyclic.
fn host_class_depth(type_name: &str) -> usize {
    std::iter::successors(superclass_name(type_name), |name| superclass_name(name)).count()
}

/// The collection classes with their rank for [`extension_depth`], higher
/// before lower, as the JVM walks the superclass chain of a value before its
/// interfaces: the concrete classes that [`class_name`] gives values and
/// `clojure.lang.MapEntry` (so `LazySeq` before `ISeq`), then `AMapEntry`,
/// then the abstract `APersistent*` classes (#1356).
const COLLECTION_CLASS_RANKS: &[(&str, usize)] = &[
    ("clojure.lang.PersistentList", 3),
    ("clojure.lang.PersistentVector", 3),
    ("clojure.lang.PersistentArrayMap", 3),
    ("clojure.lang.PersistentHashSet", 3),
    ("clojure.lang.PersistentTreeMap", 3),
    ("clojure.lang.PersistentTreeSet", 3),
    ("clojure.lang.LazySeq", 3),
    ("clojure.lang.Cons", 3),
    ("clojure.lang.MapEntry", 3),
    ("clojure.lang.AMapEntry", 2),
    ("clojure.lang.APersistentVector", 1),
    ("clojure.lang.APersistentMap", 1),
    ("clojure.lang.APersistentSet", 1),
];

/// The JVM class name of `value`, as `(.getName (class x))` gives it, or
/// `nil` for nil. Collections name the class the JVM uses for small ones.
pub(crate) fn class_name(value: &Value) -> String {
    use Value as V;
    let name = match value {
        V::Nil => "nil",
        V::Bool(_) => "java.lang.Boolean",
        V::Int(_) => "java.lang.Long",
        V::BigInt(_) => "clojure.lang.BigInt",
        V::Float(_) => "java.lang.Double",
        V::Char(_) => "java.lang.Character",
        V::Str(_) => "java.lang.String",
        V::Regex(_) => "java.util.regex.Pattern",
        V::Symbol(_) => "clojure.lang.Symbol",
        V::Keyword(_) => "clojure.lang.Keyword",
        V::List(_) => "clojure.lang.PersistentList",
        V::LazySeq(_) => "clojure.lang.LazySeq",
        V::Cons(_) => "clojure.lang.Cons",
        V::Vector(_) => "clojure.lang.PersistentVector",
        V::Map(map) if map.sorted_pairs().is_some() => "clojure.lang.PersistentTreeMap",
        V::Map(_) => "clojure.lang.PersistentArrayMap",
        V::Set(set) if set.sorted_items().is_some() => "clojure.lang.PersistentTreeSet",
        V::Set(_) => "clojure.lang.PersistentHashSet",
        V::Fn(_) | V::Native(_) => "clojure.lang.AFunction",
        V::Atom(cell) if cell.kind == CellKind::Volatile => "clojure.lang.Volatile",
        V::Atom(_) => "clojure.lang.Atom",
        V::Delay(cell) if cell.future => "clojure.core$future_call$reify",
        V::Delay(_) => "clojure.lang.Delay",
        V::Var(_) => "clojure.lang.Var",
        V::Namespace(_) => "clojure.lang.Namespace",
        V::Writer(writer) => writer.class_name(),
        V::Exception(thrown) => return thrown.class.to_string(),
        V::Host(object) => return object.class.clone(),
        V::Meta(annotated) => match &annotated.record {
            Some(record) => return record.class.to_string(),
            None => return class_name(&annotated.value),
        },
    };
    name.to_string()
}

/// The class value of `value`, its class name symbol, or nil for nil, as
/// `class` returns it (#1267).
pub(super) fn class_value(value: &Value) -> Value {
    match value {
        Value::Nil => Value::Nil,
        other => Value::symbol(clojure_syntax::Name::simple(class_name(other))),
    }
}

/// `(type x)`: the `:type` of the metadata of `value`, else its class value.
pub(super) fn type_value(value: &Value) -> Value {
    let tagged = match value.meta().unmeta() {
        Value::Map(meta) => meta
            .get(&Value::keyword(clojure_syntax::Name::simple("type")))
            .cloned(),
        _ => None,
    };
    tagged.unwrap_or_else(|| class_value(value))
}

#[cfg(test)]
#[path = "../../tests/unit/classes/mod.rs"]
mod tests;
