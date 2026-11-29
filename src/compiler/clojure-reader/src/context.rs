//! Immutable name-resolution snapshots for context-sensitive reader features.
//!
//! Callers supply namespace, alias, Var and symbolic class bindings explicitly,
//! optionally selecting a pinned core identity profile.
//! Lookups never evaluate source, load classes, inspect the analyzer or consult
//! global state. Auto-keywords consume this contract through contextual/source
//! reading; ordinary [`crate::read_all`] remains structural.

use clojure_diagnostics::Diagnostic;
use clojure_span::Span;
use clojure_syntax::Name;
use std::collections::BTreeMap;

/// Owned resolution environment corresponding to `LispReader.Resolver` lookups.
///
/// Values represent identities, not live Vars or JVM classes. Consuming builders
/// create a new snapshot; an existing borrowed snapshot cannot change. Names must
/// use the reader's canonical namespace/name split; bindings are caller-validated.
#[derive(Clone, Debug)]
pub struct Resolver {
    namespace: String,
    aliases: BTreeMap<String, String>,
    vars: BTreeMap<String, Name>,
    classes: BTreeMap<String, Name>,
    core_profile: bool,
}

impl Resolver {
    /// Creates an empty snapshot in `namespace`, with no implicit core bindings.
    pub fn new(namespace: impl Into<String>) -> Self {
        Self {
            namespace: namespace.into(),
            aliases: BTreeMap::new(),
            vars: BTreeMap::new(),
            classes: BTreeMap::new(),
            core_profile: false,
        }
    }

    /// Adds pinned Clojure 1.12.5 core Var and default class identities.
    ///
    /// Existing explicit bindings win. This opt-in profile performs no JVM calls,
    /// class loading or runtime feature installation. Source-file reading carries
    /// the profile, but not namespace-local bindings, into newly declared namespaces.
    pub fn with_clojure_core(mut self) -> Self {
        self.core_profile = true;
        for row in include_str!("../data/clojure-1.12.5-resolver.tsv")
            .lines()
            .skip(1)
        {
            let mut columns = row.split('\t');
            let kind = columns.next().expect("pinned binding kind");
            let local = columns.next().expect("pinned local name");
            let target = columns.next().expect("pinned identity");
            let identity = target.split_once('/').map_or_else(
                || Name::simple(target),
                |(ns, name)| Name::qualified(ns, name),
            );
            let bindings = if kind == "var" {
                &mut self.vars
            } else {
                &mut self.classes
            };
            bindings.entry(local.to_string()).or_insert(identity);
        }
        self
    }

    /// Seeds a new namespace with the selected profile, excluding local bindings.
    pub(super) fn fresh_namespace(&self, namespace: &str) -> Self {
        let snapshot = Self::new(namespace);
        if self.core_profile {
            snapshot.with_clojure_core()
        } else {
            snapshot
        }
    }

    /// Returns a snapshot with `alias` mapped to `namespace`, replacing that key.
    pub fn with_alias(mut self, alias: impl Into<String>, namespace: impl Into<String>) -> Self {
        self.aliases.insert(alias.into(), namespace.into());
        self
    }

    /// Returns a snapshot mapping a source symbol to its supplied Var identity.
    pub fn with_var(mut self, symbol: Name, identity: Name) -> Self {
        self.vars.insert(symbol.to_string(), identity);
        self
    }

    /// Removes one local Var identity for a literal core exclusion or rename.
    pub(super) fn without_var(mut self, symbol: &Name) -> Self {
        self.vars.remove(&symbol.to_string());
        self
    }

    /// Returns a snapshot mapping a source symbol to a symbolic class identity.
    ///
    /// This neither checks class existence nor loads or instantiates a class.
    pub fn with_class(mut self, symbol: Name, identity: Name) -> Self {
        self.classes.insert(symbol.to_string(), identity);
        self
    }

    /// Returns the explicitly supplied current namespace.
    pub fn current_namespace(&self) -> &str {
        &self.namespace
    }

    /// Looks up an alias exactly; an unknown alias returns `None`.
    pub fn resolve_alias(&self, alias: &str) -> Option<&str> {
        self.aliases.get(alias).map(String::as_str)
    }

    /// Looks up a Var identity exactly, without namespace or alias inference.
    pub fn resolve_var(&self, symbol: &Name) -> Option<&Name> {
        self.vars.get(&symbol.to_string())
    }

    /// Looks up a symbolic class identity exactly, without JVM reflection.
    pub fn resolve_class(&self, symbol: &Name) -> Option<&Name> {
        self.classes.get(&symbol.to_string())
    }
}

/// Explicit choice between structural reading and a borrowed resolution snapshot.
///
/// Auto-keywords (#10) and syntax quote (#11) consume this context. Namespaced maps
/// (#20) and metadata class resolution (#24) remain planned consumers.
#[derive(Clone, Copy, Debug, Default)]
pub enum ReaderContext<'a> {
    /// Preserve names as supplied; operations requiring a namespace diagnose it.
    #[default]
    Structural,
    /// Resolve only from this snapshot; no implicit fallback environment exists.
    Resolved(&'a Resolver),
}

impl ReaderContext<'_> {
    /// Returns the current namespace or strictly resolves a required alias.
    ///
    /// `None` requests the current namespace. `Some(alias)` requires an existing
    /// alias, unlike an ordinary qualified symbol whose namespace may be literal.
    ///
    /// # Errors
    ///
    /// Returns E0023 in structural mode or E0024 for an unknown alias. The supplied
    /// source-byte `span` is attached unchanged to either diagnostic.
    pub fn resolve_namespace(&self, alias: Option<&str>, span: Span) -> Result<&str, Diagnostic> {
        let Self::Resolved(resolver) = self else {
            return Err(Diagnostic::error(
                "E0023",
                "resolução de namespace requer contexto do reader",
            )
            .with_span(span));
        };
        match alias {
            None => Ok(resolver.current_namespace()),
            Some(alias) => resolver.resolve_alias(alias).ok_or_else(|| {
                Diagnostic::error(
                    "E0024",
                    format!("alias de namespace desconhecido `{alias}`"),
                )
                .with_span(span)
            }),
        }
    }

    /// Resolves an ordinary symbol identity, or preserves it in structural mode.
    ///
    /// Class mappings take precedence. Qualified symbols expand known aliases and
    /// otherwise preserve their literal namespace. Unqualified symbols use a Var
    /// mapping, then the current namespace. Special forms, gensyms, constructor and
    /// member syntax remain the responsibility of the consuming reader feature.
    ///
    /// # Examples
    ///
    /// ```
    /// use clojure_reader::{ReaderContext, Resolver};
    /// use clojure_syntax::Name;
    ///
    /// let resolver = Resolver::new("app").with_alias("s", "clojure.string");
    /// let context = ReaderContext::Resolved(&resolver);
    /// assert_eq!(context.resolve_symbol(&Name::qualified("s", "join")),
    ///            Name::qualified("clojure.string", "join"));
    /// assert_eq!(ReaderContext::Structural.resolve_symbol(&Name::simple("x")),
    ///            Name::simple("x"));
    /// ```
    pub fn resolve_symbol(&self, symbol: &Name) -> Name {
        let Self::Resolved(resolver) = self else {
            return symbol.clone();
        };
        if let Some(class) = resolver.resolve_class(symbol) {
            return class.clone();
        }
        if let Some(namespace) = &symbol.ns {
            return Name::qualified(
                resolver.resolve_alias(namespace).unwrap_or(namespace),
                &symbol.name,
            );
        }
        resolver
            .resolve_var(symbol)
            .cloned()
            .unwrap_or_else(|| Name::qualified(resolver.current_namespace(), &symbol.name))
    }
}
