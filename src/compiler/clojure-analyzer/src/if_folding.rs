//! Folding of `if` forms whose test is a literal constant (#1369).
//!
//! `cond` expands as on the JVM, `(if :else expr (cond))`, so a `cond` with an
//! `:else` clause leaves an `if` whose test is a keyword literal. Without
//! folding, code generation materializes the keyword and calls the runtime
//! truthiness test on every evaluation. The analyzer replaces such an `if` by
//! the branch its test always takes.
//!
//! Input: the analyzed test and branches of one `if`. Output: the same `if`,
//! or the taken branch when the test is a literal whose truthiness is fixed.
//! Both branches are analyzed before folding, so a diagnostic in the dropped
//! branch is still reported, as the JVM compiles both. Expansion output, and
//! so `macroexpand`, is unchanged.

use crate::ast::Ast;

/// The fixed truthiness of literal `test`, or `None` when it depends on
/// evaluation. Only `nil` and `false` are falsey; numbers, strings, keywords,
/// symbols and `true` are truthy. Collection literals are not folded, since
/// their elements may have effects.
pub(crate) fn literal_truth(test: &Ast) -> Option<bool> {
    match test {
        Ast::Nil | Ast::Bool(false) => Some(false),
        Ast::Bool(true)
        | Ast::Int(_)
        | Ast::Float(_)
        | Ast::Str(_)
        | Ast::Keyword(_)
        | Ast::Symbol(_) => Some(true),
        _ => None,
    }
}

/// `(if test then els)`, or the branch a literal `test` always takes.
pub(crate) fn fold_if(test: Ast, then: Ast, els: Ast) -> Ast {
    match literal_truth(&test) {
        Some(true) => then,
        Some(false) => els,
        None => Ast::If(Box::new(test), Box::new(then), Box::new(els)),
    }
}

#[cfg(test)]
#[path = "../tests/unit/if_folding/mod.rs"]
mod tests;
