//! The `:require` and `:use` libspecs of an `ns` declaration (#1193).
//!
//! The analyzer, the bootstrap interpreter and the CLI's macro expander each
//! need the aliases and referrals of a namespace. They read them through
//! [`libspecs`] and [`libspec`], so the three agree on one grammar:
//!
//! - a spec is a bare namespace symbol or a vector `[lib & options]`; options
//!   are read in key/value pairs, and an unknown key is ignored;
//! - `:as` and `:as-alias` give aliases, in their order;
//! - `:refer :all`, and a `:use` spec without `:only`, refer every name;
//!   `:refer` or `:only` with a vector or list refers the listed symbols;
//! - `:rename {orig new}` makes `new` stand for the library's `orig`, which
//!   is then no longer referred by its own name.
//!
//! [`core_refers`] reads the `(:refer-clojure :exclude [..] :rename {..})`
//! clauses into the [`crate::NsEnv`] that decides what an unqualified name
//! means instead of `clojure.core`, and [`import_classes`] reads one
//! `:import` spec (#1235).
//!
//! Prefix lists arrive flattened by [`crate::prefix_lists`]; a spec of another shape, such as
//! a keyword flag, yields no libspec. Metadata on clauses and specs is
//! ignored.

use crate::NsEnv;
use clojure_syntax::{Form, SForm};

/// The `ns` clause a libspec comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    /// `(:require ...)`, or a `require` call.
    Require,
    /// `(:use ...)`, which refers every name unless `:only` lists them.
    Use,
}

/// How an alias of a libspec was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AliasKind {
    /// `:as`, an alias for Vars and keywords.
    As,
    /// `:as-alias`, an alias that does not load the namespace.
    AsAlias,
}

/// One alias of a libspec.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alias {
    /// The alias symbol's name.
    pub name: String,
    /// Whether it was written `:as` or `:as-alias`.
    pub kind: AliasKind,
}

/// The names a libspec refers into the declaring namespace.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Refers {
    /// Whether every public name of the library is referred.
    pub all: bool,
    /// The names listed by `:refer` or `:only`, in order.
    pub names: Vec<String>,
    /// The names suppressed by `:exclude`.
    pub excluded: Vec<String>,
    /// The `:rename` pairs `(original, new)`, in order.
    pub renames: Vec<(String, String)>,
}

impl Refers {
    /// The listed names still referred by their own name: those of
    /// [`Self::names`] that no rename replaces.
    pub fn referred(&self) -> Vec<String> {
        self.names
            .iter()
            .filter(|name| !self.omitted().any(|omitted| omitted == *name))
            .cloned()
            .collect()
    }

    /// Names a wholesale referral leaves out under their original spelling.
    pub fn omitted(&self) -> impl Iterator<Item = &String> {
        self.excluded
            .iter()
            .chain(self.renames.iter().map(|(original, _)| original))
    }

    /// Rename pairs for names selected by this libspec and not excluded.
    pub fn renamed(&self) -> impl Iterator<Item = &(String, String)> {
        self.renames.iter().filter(|(original, _)| {
            !self.excluded.contains(original) && (self.all || self.names.contains(original))
        })
    }
}

/// Checks that an alias is unbound or already refers to the requested namespace.
pub fn check_alias(
    aliases: &std::collections::HashMap<String, String>,
    alias: &str,
    target: &str,
) -> Result<(), String> {
    match aliases.get(alias) {
        Some(current) if current != target => Err(format!(
            "alias {alias} já vinculado a {current}; recebido {target}"
        )),
        _ => Ok(()),
    }
}

/// Records explicit aliases from the libspecs, rejecting conflicting targets.
pub fn declared_aliases(
    specs: &[Libspec],
) -> Result<std::collections::HashMap<String, String>, String> {
    let mut aliases = std::collections::HashMap::new();
    for spec in specs {
        for alias in &spec.aliases {
            check_alias(&aliases, &alias.name, &spec.lib)?;
            aliases.insert(alias.name.clone(), spec.lib.clone());
        }
    }
    Ok(aliases)
}

/// One parsed libspec.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Libspec {
    /// The required namespace, as written (`clojure.string`).
    pub lib: String,
    /// The clause the spec appears in.
    pub clause: Clause,
    /// Its `:as` and `:as-alias` aliases, in order.
    pub aliases: Vec<Alias>,
    /// The names it refers.
    pub refers: Refers,
}

impl Libspec {
    /// The first alias of either kind, as the interpreter and the expander
    /// record it.
    pub fn first_alias(&self) -> Option<&str> {
        self.aliases.first().map(|alias| alias.name.as_str())
    }

    /// The last `:as` alias, which names the library's Vars in compiled code.
    pub fn var_alias(&self) -> Option<&str> {
        self.aliases
            .iter()
            .rev()
            .find(|alias| alias.kind == AliasKind::As)
            .map(|alias| alias.name.as_str())
    }
}

/// The libspecs of the `:require` and `:use` clauses among `clauses`, the
/// arguments of an `ns` form after its name, in order.
pub fn libspecs(clauses: &[SForm]) -> Vec<Libspec> {
    clauses.iter().flat_map(clause_libspecs).collect()
}

/// The libspecs of one `ns` clause; another clause has none.
fn clause_libspecs(clause: &SForm) -> Vec<Libspec> {
    let Form::List(items) = clause.node.strip_meta() else {
        return Vec::new();
    };
    let Some((head, specs)) = items.split_first() else {
        return Vec::new();
    };
    let clause = match head.node.strip_meta() {
        Form::Keyword(k) if k.ns.is_none() && k.name == "require" => Clause::Require,
        Form::Keyword(k) if k.ns.is_none() && k.name == "use" => Clause::Use,
        _ => return Vec::new(),
    };
    specs
        .iter()
        .filter_map(|spec| libspec(spec, clause))
        .collect()
}

/// Parses one libspec of `clause`; `None` when it is not a symbol or a
/// vector headed by a symbol.
pub fn libspec(spec: &SForm, clause: Clause) -> Option<Libspec> {
    let (lib, options) = match spec.node.strip_meta() {
        Form::Symbol(lib) => (lib.to_string(), &[][..]),
        Form::Vector(items) => {
            let (head, options) = items.split_first()?;
            let Form::Symbol(lib) = head.node.strip_meta() else {
                return None;
            };
            (lib.to_string(), options)
        }
        _ => return None,
    };
    let mut parsed = Libspec {
        lib,
        clause,
        aliases: Vec::new(),
        refers: Refers {
            all: clause == Clause::Use,
            ..Refers::default()
        },
    };
    for pair in options.chunks_exact(2) {
        apply_option(&mut parsed, &pair[0], &pair[1]);
    }
    Some(parsed)
}

/// Applies one `key value` option pair to `spec`.
fn apply_option(spec: &mut Libspec, key: &SForm, value: &SForm) {
    let Form::Keyword(key) = key.node.strip_meta() else {
        return;
    };
    match (key.name.as_str(), value.node.strip_meta()) {
        ("as", Form::Symbol(alias)) => spec.aliases.push(alias_of(alias, AliasKind::As)),
        ("as-alias", Form::Symbol(alias)) => spec.aliases.push(alias_of(alias, AliasKind::AsAlias)),
        ("refer", Form::Keyword(all)) if all.name == "all" => spec.refers.all = true,
        ("refer" | "only", Form::Vector(names) | Form::List(names)) => {
            spec.refers.all &= key.name != "only";
            spec.refers
                .names
                .extend(names.iter().filter_map(symbol_name));
        }
        ("exclude", Form::Vector(names) | Form::List(names)) => {
            spec.refers
                .excluded
                .extend(names.iter().filter_map(symbol_name));
        }
        ("rename", Form::Map(pairs)) => spec.refers.renames.extend(
            pairs
                .iter()
                .filter_map(|(original, new)| Some((symbol_name(original)?, symbol_name(new)?))),
        ),
        _ => {}
    }
}

/// An alias named by `symbol`.
fn alias_of(symbol: &clojure_syntax::Name, kind: AliasKind) -> Alias {
    Alias {
        name: symbol.name.clone(),
        kind,
    }
}

/// The simple name of a symbol form.
fn symbol_name(form: &SForm) -> Option<String> {
    match form.node.strip_meta() {
        Form::Symbol(name) => Some(name.name.clone()),
        _ => None,
    }
}

/// The fully qualified classes one `:import` spec names: `pkg.Class`, or
/// `(pkg A B)` and `[pkg A B]` for `pkg.A` and `pkg.B`. Any other shape
/// names none.
pub fn import_classes(spec: &SForm) -> Vec<String> {
    let text = |form: &SForm| match form.node.strip_meta() {
        Form::Symbol(name) => Some(name.to_string()),
        _ => None,
    };
    match spec.node.strip_meta() {
        Form::Symbol(_) => text(spec).into_iter().collect(),
        Form::List(items) | Form::Vector(items) => {
            let Some((package, names)) = items.split_first() else {
                return Vec::new();
            };
            let Some(package) = text(package) else {
                return Vec::new();
            };
            names
                .iter()
                .filter_map(text)
                .map(|name| format!("{package}.{name}"))
                .collect()
        }
        _ => Vec::new(),
    }
}

/// The fully qualified classes of every `(:import ...)` clause among
/// `clauses`, the arguments of an `ns` form after its name, in order.
pub fn ns_imports(clauses: &[SForm]) -> Vec<String> {
    clauses
        .iter()
        .filter_map(|clause| match clause.node.strip_meta() {
            Form::List(items) => Some(items.as_slice()),
            _ => None,
        })
        .filter_map(|items| items.split_first())
        .filter(|(head, _)| {
            matches!(head.node.strip_meta(), Form::Keyword(k) if k.ns.is_none() && k.name == "import")
        })
        .flat_map(|(_, specs)| specs.iter().flat_map(import_classes))
        .collect()
}

/// The class name `class` stands for without its package, as an `:import`
/// makes it resolvable.
pub fn short_class_name(class: &str) -> &str {
    class.rsplit('.').next().unwrap_or(class)
}

/// The `clojure.core` names an `ns` form excludes or renames.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CoreRefers {
    /// The `:exclude` names, in order.
    pub excludes: Vec<String>,
    /// The `:rename` pairs `(original, new)`, in order.
    pub renames: Vec<(String, String)>,
}

impl CoreRefers {
    /// The namespace mappings these exclusions and renames make.
    pub fn env(&self) -> NsEnv {
        let mut env = NsEnv::default();
        self.excludes.iter().for_each(|name| env.exclude_core(name));
        for (original, new) in &self.renames {
            env.rename_core(original, new);
        }
        env
    }
}

/// The exclusions and renames of the `(:refer-clojure ...)` clauses among
/// `clauses`, the arguments of an `ns` form after its name.
pub fn core_refers(clauses: &[SForm]) -> CoreRefers {
    let mut core = CoreRefers::default();
    for clause in clauses {
        if let Form::List(items) = clause.node.strip_meta() {
            add_refer_clojure(&mut core, items);
        }
    }
    core
}

/// Adds the options of `clause`, the items of one `ns` clause, when it is a
/// `(:refer-clojure ...)` clause.
pub fn add_refer_clojure(core: &mut CoreRefers, clause: &[SForm]) {
    let Some((head, options)) = clause.split_first() else {
        return;
    };
    let refer_clojure = matches!(head.node.strip_meta(), Form::Keyword(k) if k.ns.is_none() && k.name == "refer-clojure");
    if !refer_clojure {
        return;
    }
    for pair in options.chunks_exact(2) {
        let Form::Keyword(key) = pair[0].node.strip_meta() else {
            continue;
        };
        match (key.name.as_str(), pair[1].node.strip_meta()) {
            ("exclude", Form::Vector(names) | Form::List(names)) => {
                core.excludes.extend(names.iter().filter_map(symbol_name));
            }
            ("rename", Form::Map(pairs)) => {
                core.renames
                    .extend(pairs.iter().filter_map(|(original, new)| {
                        Some((symbol_name(original)?, symbol_name(new)?))
                    }))
            }
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/namespace_decl/mod.rs"]
mod tests;
