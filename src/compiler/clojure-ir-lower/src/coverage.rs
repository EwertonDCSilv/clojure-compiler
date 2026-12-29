//! Coverage map of the analyzer [`Ast`]: which variants this crate lowers and
//! which issue owns the others (OPTIMIZATION_IR_SPEC §6.4). The match is
//! exhaustive, so a new `Ast` variant cannot be left silently unlowered.

use crate::constants::is_constant;
use clojure_analyzer::{Ast, Callee, Prim};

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
        | Ast::MakeFn { .. } => None,
        Ast::VecLit(_) | Ast::SetLit(_) | Ast::MapLit(_) if is_constant(ast) => None,
        Ast::VecLit(_) => Some(("VecLit com item não constante", 1435)),
        Ast::SetLit(_) => Some(("SetLit com item não constante", 1435)),
        Ast::MapLit(_) => Some(("MapLit com item não constante", 1435)),
        Ast::Call { callee, .. } => match callee {
            Callee::Prim(Prim::Throw) => None,
            Callee::Prim(Prim::Try) => Some(("try", 503)),
            Callee::Prim(_) | Callee::ProvenFixnumPrim(_) => Some(("Call de primitiva", 1435)),
            Callee::Fn(_) => None,
        },
        Ast::GlobalRef(_) => Some(("GlobalRef", 504)),
        Ast::DefGlobal { .. } => Some(("DefGlobal", 504)),
        Ast::MakeRecord { .. } => Some(("MakeRecord", 504)),
        Ast::RegisterMethod { .. } => Some(("RegisterMethod", 504)),
        Ast::RegisterMulti { .. } => Some(("RegisterMulti", 504)),
    }
}

/// The issue that owns the lowering of `ast`'s own node, or `None` when this
/// crate lowers it. Children are not inspected: `(if (f) 1 2)` maps to `None`.
pub fn lowering_owner(ast: &Ast) -> Option<u32> {
    unsupported(ast).map(|(_, owner)| owner)
}
