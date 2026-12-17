//! The constructor table of native constructor reflection (#933).
//!
//! Records and `deftype`s are the only classes a program defines, so
//! `.getConstructors`, `Reflector/invokeConstructor` and
//! `Reflector/invokeStaticMethod` look their class up in a synthesized
//! `clojure.core/__cljn-constructor-table` function that the reflection pass
//! ([`crate::reflection`]) appends. It maps each class value (a record's name
//! keyword, a deftype's class symbol) to
//! `{:name "jvm.ClassName" :arity n :new positional-factory :record bool}`.
//! The positional factory is `->Name`; a record's `create` builds the record
//! from a map. [`crate::class_names`] passes the table to the compiled-core
//! functions as their last argument.

use crate::top_level::{form_ns, match_defn, match_defrecord};
use clojure_syntax::SForm;
use std::collections::{BTreeMap, HashMap};

/// The `:name "..." :arity n :new ns/->Name` fields of one table entry.
fn entry(ns: &str, name: &str, arity: usize, record: bool) -> String {
    format!(
        "{{:name \"{}.{name}\" :arity {arity} :new {ns}/->{name} :record {record}}}",
        ns.replace('-', "_")
    )
}

/// The deftype short name of factory `defn` name `factory` in namespace `ns`,
/// when `deftypes` (short name to class name) declares that type there.
fn deftype_of<'a>(
    factory: &'a str,
    ns: &str,
    deftypes: &HashMap<String, String>,
) -> Option<&'a str> {
    let name = factory.strip_prefix("->")?;
    let class = deftypes.get(name)?;
    (*class == format!("{}.{name}", ns.replace('-', "_"))).then_some(name)
}

/// The `class-value entry` pairs of the constructor table of `forms`, whose
/// deftypes `deftypes` maps from short name to class name.
fn table_entries(forms: &[SForm], deftypes: &HashMap<String, String>) -> BTreeMap<String, String> {
    let mut entries = BTreeMap::new();
    let mut ns = String::from("user");
    for form in forms {
        if let Some(name) = form_ns(form) {
            ns = name;
        } else if let Some((name, fields)) = match_defrecord(form) {
            entries.insert(format!(":{name}"), entry(&ns, &name, fields.len(), true));
        } else if let Some((factory, methods)) = match_defn(form) {
            let Some(name) = deftype_of(&factory, &ns, deftypes) else {
                continue;
            };
            let arity = methods.first().map_or(0, |(params, _, _)| params.len());
            let class = format!("(quote {})", deftypes[name]);
            entries.insert(class, entry(&ns, name, arity, false));
        }
    }
    entries
}

/// The Clojure source of `__cljn-constructor-table` for `forms`, in namespace
/// `clojure.core`.
pub(crate) fn table_source(forms: &[SForm], deftypes: &HashMap<String, String>) -> String {
    let entries: Vec<String> = table_entries(forms, deftypes)
        .into_iter()
        .map(|(class, entry)| format!("{class} {entry}"))
        .collect();
    format!(
        "(defn __cljn-constructor-table [] {{{}}})\n",
        entries.join(" ")
    )
}

#[cfg(test)]
#[path = "../tests/unit/constructor_table/mod.rs"]
mod tests;
