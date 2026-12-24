//! How the bootstrap interpreter evaluates a core name, for the generated
//! capability inventory (#1185).
//!
//! [`Interp::support`] answers for one `clojure.core` name: a head that
//! [`Interp`] evaluates itself, a macro it expands, a global value, or
//! nothing. The answer reads the interpreter's tables, so the inventory in
//! `specs/BOOTSTRAP_INVENTORY.md` follows the code, not a hand-kept list.
//! Presence is not full support: a name may still differ from the JVM in an
//! arity, a type or an error, which the conformance matrix measures (ADR-0030).

use crate::{expansion_state, Interp};

/// How the interpreter evaluates one core name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support {
    /// A head that `eval_list` evaluates before macros and calls: a special
    /// form, or a core function that needs the interpreter's state.
    Head,
    /// A macro the interpreter expands.
    Macro,
    /// A global value: a native or a function of the bootstrap core.
    Value,
    /// Not available: the name is unresolved.
    Absent,
}

impl Support {
    /// The inventory's word for this kind of support.
    pub fn label(self) -> &'static str {
        match self {
            Support::Head => "head",
            Support::Macro => "macro",
            Support::Value => "value",
            Support::Absent => "-",
        }
    }
}

/// The heads `eval_list` dispatches itself, besides the reflective forms of
/// `expansion_state`.
// INVARIANT: kept equal to the arms of the head `match` in `eval_list`; the
// unit tests evaluate each one in operator position.
pub(crate) const HEADS: [&str; 21] = [
    "quote",
    "if",
    "do",
    "let*",
    "let",
    "fn*",
    "fn",
    "def",
    "defonce",
    "loop*",
    "loop",
    "recur",
    "ns",
    "var",
    "apply",
    "binding",
    "set!",
    "try",
    "throw",
    "quote*",
    "with-out-str",
];

impl Interp {
    /// How this interpreter evaluates the unqualified core name `name`.
    pub fn support(&self, name: &str) -> Support {
        if HEADS.contains(&name) || expansion_state::reflective(name) {
            Support::Head
        } else if self.macros.contains(name) {
            Support::Macro
        } else if self.globals.contains_key(name)
            || self.globals.contains_key(&format!("clojure.core/{name}"))
        {
            Support::Value
        } else {
            Support::Absent
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/inventory/mod.rs"]
mod tests;
