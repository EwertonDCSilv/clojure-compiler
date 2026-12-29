//! Coverage map of the analyzer [`Ast`]: which variants this crate lowers and
//! which issue owns the others (OPTIMIZATION_IR_SPEC §6.4). The match is
//! exhaustive, so a new `Ast` variant cannot be left silently unlowered.

use crate::primitives::{descriptor, FastPath, PrimPath};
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
        | Ast::MakeFn { .. }
        | Ast::VecLit(_)
        | Ast::SetLit(_)
        | Ast::MapLit(_) => None,
        Ast::Call { callee, .. } => match callee {
            Callee::Prim(Prim::Try) => Some(("try", 503)),
            Callee::Prim(prim) | Callee::ProvenFixnumPrim(prim) if is_type_test(*prim) => {
                Some(("teste de tipo de primitiva", 505))
            }
            Callee::Prim(_) | Callee::ProvenFixnumPrim(_) | Callee::Fn(_) => None,
        },
        Ast::GlobalRef(_) => Some(("GlobalRef", 504)),
        Ast::DefGlobal { .. } => Some(("DefGlobal", 504)),
        Ast::MakeRecord { .. } => Some(("MakeRecord", 504)),
        Ast::RegisterMethod { .. } => Some(("RegisterMethod", 504)),
        Ast::RegisterMulti { .. } => Some(("RegisterMulti", 504)),
    }
}

/// Whether `prim` is an inline tag test without a runtime symbol, which the
/// IR cannot express before the backend adds a tag-test instruction (#505).
fn is_type_test(prim: Prim) -> bool {
    matches!(
        descriptor(prim).path,
        PrimPath::Inline {
            fast: FastPath::TypeTest,
            ..
        }
    )
}

/// The issue that owns the lowering of `ast`'s own node, or `None` when this
/// crate lowers it. Children are not inspected: `(if (f) 1 2)` maps to `None`.
pub fn lowering_owner(ast: &Ast) -> Option<u32> {
    unsupported(ast).map(|(_, owner)| owner)
}
