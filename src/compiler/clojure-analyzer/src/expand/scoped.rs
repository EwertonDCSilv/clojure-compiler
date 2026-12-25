//! Head classification and lexical scope during core-macro expansion (#1147).
//!
//! The expander classifies each list head with [`clojure_expand::classify_head`]
//! before it expands a core macro: a local, a parameter or a field named like a
//! macro shadows it, and so does a namespace's `(:refer-clojure :exclude ..)`,
//! `(:refer-clojure :rename ..)` or own definition, as on the JVM. A renamed
//! core macro expands under its new name. The operands of a binding form are
//! expanded with the names it binds in scope ([`clojure_expand::rewrite_operands`]).
//!
//! Namespace mappings follow the top-level forms in order: an `ns` form starts
//! the namespace's mappings from its clauses, and a top-level definition
//! (`def`, `defn`, `defn-`, `defmulti`, `defonce`, `declare`, `defmacro`)
//! replaces the core name from that form on, the form itself included, since
//! the JVM interns the Var before it analyzes the definition. Definitions in
//! `clojure.core` itself are the core and change nothing.

use super::Expander;
use clojure_expand::{
    binder, builtin_name, classify_head, rewrite_operands, Head, LexicalScope, NsEnv,
    ScopedRewrite, SpecialForm, CORE_NS,
};
use clojure_span::Spanned;
use clojure_syntax::{Form, SForm};

/// The top-level forms that define the Var their first operand names.
const DEFINITION_HEADS: [&str; 6] = ["def", "defn", "defn-", "defmulti", "defonce", "defmacro"];

impl Expander {
    /// Expands top-level `form` in the namespace the earlier forms set up,
    /// recording an `ns` form's mappings or a definition's name first.
    pub(super) fn expand_top_level(&mut self, form: SForm) -> SForm {
        if let Some(name) = crate::top_level::form_ns(&form) {
            self.ns = namespace_env(&form);
            self.ns_name = name;
        } else if self.ns_name != CORE_NS {
            for name in defined_names(&form) {
                self.ns.define(&name);
            }
        }
        self.expand(form, &mut LexicalScope::default())
    }

    /// Expands non-empty list `f`: a core macro head expands to a fixed point;
    /// `quote` is a boundary; any other list keeps a symbol head, expands a
    /// non-symbol head, and has its operands expanded in the scope its head
    /// sets up.
    pub(super) fn expand_list(&mut self, f: SForm, scope: &mut LexicalScope) -> SForm {
        let Form::List(items) = f.node else {
            return f;
        };
        let head = expandable_head(&items[0], scope, &self.ns);
        if head.as_deref() == Some(SpecialForm::Quote.name()) {
            return Spanned::new(Form::List(items), f.span);
        }
        if let Some(name) = head.as_deref() {
            if let Some(expanded) = self.try_expand(name, &items[1..], f.span) {
                return self.expand(expanded, scope);
            }
        }
        let mut items = items;
        let operands = items.split_off(1);
        let scoping = head.as_deref().and_then(binder);
        // A non-symbol head, such as `((fn ...) x)`, is an expression too.
        let operator = items.remove(0);
        let mut rewritten = match operator.node.strip_meta() {
            Form::Symbol(_) => vec![operator],
            _ => vec![self.expand(operator, scope)],
        };
        rewritten.extend(rewrite_operands(scoping, operands, scope, self));
        Spanned::new(Form::List(rewritten), f.span)
    }
}

impl ScopedRewrite for Expander {
    fn rewrite(&mut self, form: SForm, scope: &mut LexicalScope) -> SForm {
        self.expand(form, scope)
    }
}

/// The core name that list head `head` expands as: a special form or a core
/// name it is not shadowed from; `None` for a local, a namespace name, another
/// namespace's name or a non-symbol head.
fn expandable_head(head: &SForm, scope: &LexicalScope, ns: &NsEnv) -> Option<String> {
    let Form::Symbol(name) = head.node.strip_meta() else {
        return None;
    };
    match classify_head(name, scope, ns) {
        Head::Special(special) => Some(special.name().to_owned()),
        Head::Core(core) => Some(core.to_owned()),
        Head::Local | Head::Namespace | Head::Qualified => None,
    }
}

/// The core mappings of `(ns name clauses...)`: its `:refer-clojure`
/// exclusions and renames.
fn namespace_env(ns_form: &SForm) -> NsEnv {
    crate::refers::form_refers(ns_form).core_env
}

/// The names top-level `form` defines: the first operand of a definition, or
/// every operand of `declare`.
fn defined_names(form: &SForm) -> Vec<String> {
    let Form::List(items) = form.node.strip_meta() else {
        return Vec::new();
    };
    let Some(Form::Symbol(head)) = items.first().map(|head| head.node.strip_meta()) else {
        return Vec::new();
    };
    let operands: &[SForm] = match builtin_name(head) {
        Some("declare") => &items[1..],
        Some(name) if DEFINITION_HEADS.contains(&name) => items.get(1..2).unwrap_or_default(),
        _ => &[],
    };
    operands
        .iter()
        .filter_map(|operand| match operand.node.strip_meta() {
            Form::Symbol(name) if name.ns.is_none() => Some(name.name.clone()),
            _ => None,
        })
        .collect()
}
