//! Constant literals in the module pool (D36): fixnums, booleans and nil are
//! immediates, and every other literal, including a collection whose items
//! are all constants, is one interned [`HeapConstant`] read by `LoadConstant`.

use clojure_analyzer::Ast;
use clojure_ir::{Constant, HeapConstant, Module, PoolItem};

/// Whether `ast` is a literal the pool can hold, recursively.
pub(crate) fn is_constant(ast: &Ast) -> bool {
    match ast {
        Ast::Int(_)
        | Ast::Float(_)
        | Ast::Bool(_)
        | Ast::Nil
        | Ast::Str(_)
        | Ast::Keyword(_)
        | Ast::Symbol(_) => true,
        Ast::VecLit(items) | Ast::SetLit(items) => items.iter().all(is_constant),
        Ast::MapLit(entries) => entries
            .iter()
            .all(|(key, value)| is_constant(key) && is_constant(value)),
        _ => false,
    }
}

/// The immediate of `ast`, when it is one.
pub(crate) fn immediate(ast: &Ast) -> Option<Constant> {
    match ast {
        Ast::Int(value) => Some(Constant::Fixnum(*value)),
        Ast::Bool(value) => Some(Constant::Boolean(*value)),
        Ast::Nil => Some(Constant::Nil),
        _ => None,
    }
}

/// The pool item of constant `ast`, interning its heap parts into `module`
/// children first, so an entry only references earlier ones. `None` when
/// `ast` is not a constant literal.
pub(crate) fn pool_item(ast: &Ast, module: &mut Module) -> Option<PoolItem> {
    if let Some(constant) = immediate(ast) {
        return Some(PoolItem::Immediate(constant));
    }
    let heap = match ast {
        Ast::Float(value) => HeapConstant::float(*value),
        Ast::Str(text) => HeapConstant::Str(text.clone()),
        Ast::Keyword(name) => HeapConstant::Keyword(name.clone()),
        Ast::Symbol(name) => HeapConstant::Symbol(name.clone()),
        Ast::VecLit(items) => HeapConstant::Vector(pool_items(items, module)?),
        Ast::SetLit(items) => HeapConstant::Set(pool_items(items, module)?),
        Ast::MapLit(entries) => {
            let mut pairs = Vec::with_capacity(entries.len());
            for (key, value) in entries {
                pairs.push((pool_item(key, module)?, pool_item(value, module)?));
            }
            HeapConstant::Map(pairs)
        }
        _ => return None,
    };
    Some(PoolItem::Pooled(module.intern_constant(heap)))
}

/// The pool items of `items`, in order.
fn pool_items(items: &[Ast], module: &mut Module) -> Option<Vec<PoolItem>> {
    items.iter().map(|item| pool_item(item, module)).collect()
}
