//! What the symbol in operator position of a list names.
//!
//! [`classify_head`] applies the JVM's order (`Compiler.analyzeSeq` and
//! `Compiler.isMacro`, Clojure 1.12.5): a special form is recognized first and
//! is never shadowed; then a lexical local shadows any macro or function of the
//! same name; then the namespace's own mappings decide whether an unqualified
//! name still names `clojure.core`: `(:refer-clojure :exclude [..])`,
//! `(:refer-clojure :rename {..})` and the namespace's own definitions. Only a
//! [`Head::Core`] result may expand as a core macro.

use crate::core_names::{builtin_name, is_core};
use clojure_syntax::Name;
use std::collections::{HashMap, HashSet};

/// A special form of `clojure.lang.Compiler` (Clojure 1.12.5).
///
/// INVARIANT: the set is closed; [`SpecialForm::named`] and [`SpecialForm::name`]
/// are inverse on it. `import*` is the JVM's `clojure.core/import*`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecialForm {
    /// `def`.
    Def,
    /// `loop*`.
    Loop,
    /// `recur`.
    Recur,
    /// `if`.
    If,
    /// `case*`.
    Case,
    /// `let*`.
    Let,
    /// `letfn*`.
    Letfn,
    /// `do`.
    Do,
    /// `fn*`.
    Fn,
    /// `quote`.
    Quote,
    /// `var`.
    Var,
    /// `import*`.
    Import,
    /// `.`, host member access.
    Dot,
    /// `set!`.
    Assign,
    /// `deftype*`.
    Deftype,
    /// `reify*`.
    Reify,
    /// `try`.
    Try,
    /// `throw`.
    Throw,
    /// `monitor-enter`.
    MonitorEnter,
    /// `monitor-exit`.
    MonitorExit,
    /// `catch`, inside `try`.
    Catch,
    /// `finally`, inside `try`.
    Finally,
    /// `new`.
    New,
    /// `&`, the rest-parameter marker.
    Ampersand,
}

/// Every special form with its source spelling.
const SPECIAL_FORMS: [(&str, SpecialForm); 24] = [
    ("def", SpecialForm::Def),
    ("loop*", SpecialForm::Loop),
    ("recur", SpecialForm::Recur),
    ("if", SpecialForm::If),
    ("case*", SpecialForm::Case),
    ("let*", SpecialForm::Let),
    ("letfn*", SpecialForm::Letfn),
    ("do", SpecialForm::Do),
    ("fn*", SpecialForm::Fn),
    ("quote", SpecialForm::Quote),
    ("var", SpecialForm::Var),
    ("import*", SpecialForm::Import),
    (".", SpecialForm::Dot),
    ("set!", SpecialForm::Assign),
    ("deftype*", SpecialForm::Deftype),
    ("reify*", SpecialForm::Reify),
    ("try", SpecialForm::Try),
    ("throw", SpecialForm::Throw),
    ("monitor-enter", SpecialForm::MonitorEnter),
    ("monitor-exit", SpecialForm::MonitorExit),
    ("catch", SpecialForm::Catch),
    ("finally", SpecialForm::Finally),
    ("new", SpecialForm::New),
    ("&", SpecialForm::Ampersand),
];

impl SpecialForm {
    /// The special form spelled `name`, or `None` for any other name.
    pub fn named(name: &str) -> Option<Self> {
        SPECIAL_FORMS
            .iter()
            .find(|(spelling, _)| *spelling == name)
            .map(|(_, form)| *form)
    }

    /// The source spelling of the special form.
    pub fn name(self) -> &'static str {
        SPECIAL_FORMS
            .iter()
            .find(|(_, form)| *form == self)
            .map_or("", |(spelling, _)| spelling)
    }
}

/// What a list's operator symbol names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Head<'a> {
    /// A special form, recognized before locals.
    Special(SpecialForm),
    /// A lexical local: the list calls the local's value.
    Local,
    /// A name the current namespace excludes, renames away or defines: it does
    /// not name `clojure.core` there.
    Namespace,
    /// The `clojure.core` name `name` (a macro, primitive or function), spelled
    /// unqualified, `clojure.core/`-qualified or through a `:rename`.
    Core(&'a str),
    /// A name qualified by a namespace other than `clojure.core`.
    Qualified,
}

/// The lexical locals visible where a head is classified.
pub trait LexicalView {
    /// Whether an enclosing binding form binds `name` as a local.
    fn is_local(&self, name: &str) -> bool;
}

impl<F: Fn(&str) -> bool> LexicalView for F {
    fn is_local(&self, name: &str) -> bool {
        self(name)
    }
}

/// The mappings of one namespace that change what an unqualified name means
/// there instead of `clojure.core`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NsEnv {
    /// Names that do not refer to `clojure.core` here.
    shadowed: HashSet<String>,
    /// `:rename` new name -> the `clojure.core` name it stands for.
    renamed: HashMap<String, String>,
}

impl NsEnv {
    /// Records `(:refer-clojure :exclude [name])`.
    pub fn exclude_core(&mut self, name: &str) {
        self.shadowed.insert(name.to_owned());
    }

    /// Records `(:refer-clojure :rename {original new})`: `new` names the core
    /// `original`, and `original` no longer does.
    pub fn rename_core(&mut self, original: &str, new: &str) {
        self.shadowed.insert(original.to_owned());
        self.renamed.insert(new.to_owned(), original.to_owned());
    }

    /// Records a definition of `name` in the namespace (`def`, `defn`,
    /// `declare`, ...), which replaces the core mapping from then on.
    pub fn define(&mut self, name: &str) {
        self.renamed.remove(name);
        self.shadowed.insert(name.to_owned());
    }

    /// Whether unqualified `name` does not refer to `clojure.core` here.
    pub fn shadows_core(&self, name: &str) -> bool {
        self.shadowed.contains(name)
    }

    /// The unqualified spellings exposed by core renames.
    pub fn renamed_names(&self) -> impl Iterator<Item = &String> {
        self.renamed.keys()
    }

    /// The `clojure.core` name that a `:rename` maps `name` to.
    pub fn renamed_core(&self, name: &str) -> Option<&str> {
        self.renamed.get(name).map(String::as_str)
    }
}

/// Classifies operator symbol `name` given the visible `locals` and the
/// namespace mappings `ns`, in the JVM's order (see the module documentation).
///
/// A `clojure.core/`-qualified name never refers to a local or to the
/// namespace's own definitions.
pub fn classify_head<'a>(name: &'a Name, locals: &impl LexicalView, ns: &'a NsEnv) -> Head<'a> {
    if name.ns.is_some() && !is_core(name.ns.as_deref()) {
        return Head::Qualified;
    }
    let text = name.name.as_str();
    if let Some(special) = SpecialForm::named(text) {
        return Head::Special(special);
    }
    if name.ns.is_some() {
        return builtin_name(name).map_or(Head::Qualified, Head::Core);
    }
    if locals.is_local(text) {
        return Head::Local;
    }
    if let Some(original) = ns.renamed_core(text) {
        return Head::Core(original);
    }
    if ns.shadows_core(text) {
        return Head::Namespace;
    }
    Head::Core(text)
}

#[cfg(test)]
#[path = "../tests/unit/head/mod.rs"]
mod tests;
