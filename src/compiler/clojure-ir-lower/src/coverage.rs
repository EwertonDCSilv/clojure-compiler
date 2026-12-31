//! Coverage map of the analyzer [`Ast`]: which variants this crate lowers and
//! which issue owns the others (OPTIMIZATION_IR_SPEC §6.4). The match is
//! exhaustive, so a new `Ast` variant cannot be left silently unlowered.
//! Since the inline type tests (#1441), every variant lowers.

use clojure_analyzer::Ast;

/// The construct name and owner issue of `ast` when this crate does not lower
/// it yet, or `None` when it does. Only the node itself is classified, not its
/// children.
pub(crate) fn unsupported(ast: &Ast) -> Option<(&'static str, u32)> {
    match ast {
        Ast::Int(_)
        | Ast::Float(_)
        | Ast::Bool(_)
        | Ast::Nil
        | Ast::Str(_)
        | Ast::Keyword(_)
        | Ast::Symbol(_)
        | Ast::Local(_)
        | Ast::If(..)
        | Ast::Do(_)
        | Ast::Let { .. }
        | Ast::Loop { .. }
        | Ast::Recur(_)
        | Ast::CallValue { .. }
        | Ast::Apply { .. }
        | Ast::Capture(_)
        | Ast::FnRef(_)
        | Ast::MakeFn { .. }
        | Ast::VecLit(_)
        | Ast::SetLit(_)
        | Ast::MapLit(_)
        | Ast::GlobalRef(_)
        | Ast::DefGlobal { .. }
        | Ast::MakeRecord { .. }
        | Ast::RegisterMethod { .. }
        | Ast::RegisterMulti { .. }
        | Ast::Call { .. } => None,
    }
}

/// The issue that owns the lowering of `ast`'s own node, or `None` when this
/// crate lowers it. Children are not inspected: `(if (f) 1 2)` maps to `None`.
pub fn lowering_owner(ast: &Ast) -> Option<u32> {
    unsupported(ast).map(|(_, owner)| owner)
}
