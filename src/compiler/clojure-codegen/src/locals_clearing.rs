//! Locals clearing of the direct pipeline (#1511).
//!
//! The direct pipeline keeps each heap-capable local and parameter in a root
//! slot of its function's frame until the function returns. A local read for
//! the last time before a long walk would then keep alive everything it
//! reaches: a parameter used only in a `loop` initializer holds the head of
//! the seq the loop walks, and `reduce`'s `coll` holds it while the tail call
//! of `reduce-items` folds it. The JVM avoids this with locals clearing; this
//! module does it at two points where no AST liveness beyond the current
//! expression is needed:
//!
//! - at a call in tail position of its method, after the arguments are on the
//!   shadow stack and before the call, every local root slot is cleared: no
//!   local is read after the call;
//! - at the entry of a `loop` in tail position, after its bindings, the slots
//!   of the locals its body does not read are cleared: nothing after the loop
//!   reads a local either.
//!
//! A tail position is the method body, the last form of a `do`, the body of a
//! `let` or `loop` and both branches of an `if` in a tail position. `try`,
//! `binding` and `with-out-str` run their bodies in separate lambdas, so a
//! catch or finally clause never reads a local of the lambda it guards.
//!
//! GC: the collector does not move objects, so a local's Cranelift variable
//! stays valid after its slot is cleared; only reading it at a later safepoint
//! would be unsafe, and the two points above have none that reads it.

use crate::constants::NIL;
use crate::FnGen;
use clojure_analyzer::Ast;
use std::collections::HashSet;

/// Addresses of the expressions in tail position of a method body.
///
/// INVARIANT: the AST is not moved or mutated while the set is in use, so an
/// address identifies one expression.
#[derive(Debug, Default)]
pub(crate) struct TailPositions(HashSet<*const Ast>);

impl TailPositions {
    /// The tail positions of `body`, a method body.
    pub(crate) fn of(body: &Ast) -> Self {
        let mut positions = Self::default();
        positions.mark(body);
        positions
    }

    /// Whether `ast` is in tail position.
    pub(crate) fn contains(&self, ast: &Ast) -> bool {
        self.0.contains(&std::ptr::from_ref(ast))
    }

    /// Marks `ast`, in tail position, and the subexpressions that produce its
    /// value.
    fn mark(&mut self, ast: &Ast) {
        self.0.insert(std::ptr::from_ref(ast));
        match ast {
            Ast::Do(forms) => {
                if let Some(last) = forms.last() {
                    self.mark(last);
                }
            }
            Ast::Let { body, .. } | Ast::Loop { body, .. } => self.mark(body),
            Ast::If(_, then, otherwise) => {
                self.mark(then);
                self.mark(otherwise);
            }
            _ => {}
        }
    }
}

/// Calls `visit` with each subexpression of `ast` that runs in its frame. A
/// lambda's body is not one: [`Ast::MakeFn`] runs only its captures.
pub(crate) fn for_each_child<'a>(ast: &'a Ast, visit: &mut impl FnMut(&'a Ast)) {
    match ast {
        Ast::VecLit(items) | Ast::SetLit(items) | Ast::Do(items) | Ast::Recur(items) => {
            items.iter().for_each(visit);
        }
        Ast::MapLit(pairs) => pairs.iter().for_each(|(key, value)| {
            visit(key);
            visit(value);
        }),
        Ast::DefGlobal { value, .. } => visit(value),
        Ast::MakeFn { captures, .. } => captures.iter().for_each(visit),
        Ast::If(test, then, otherwise) => {
            [test, then, otherwise].into_iter().for_each(|a| visit(a))
        }
        Ast::Let { slots, body } | Ast::Loop { slots, body } => {
            slots.iter().for_each(|(_, init)| visit(init));
            visit(body);
        }
        Ast::Call { args, .. } => args.iter().for_each(visit),
        Ast::CallValue { f, args, .. } => std::iter::once(&**f).chain(args).for_each(visit),
        Ast::Apply { f, fixed, coll, .. } => {
            let operands = std::iter::once(&**f).chain(fixed);
            operands.chain(std::iter::once(&**coll)).for_each(visit);
        }
        Ast::MakeRecord { fields, .. } => fields.iter().for_each(|(_, value)| visit(value)),
        Ast::RegisterMethod { key, impl_fn, .. } => {
            visit(key);
            visit(impl_fn);
        }
        Ast::RegisterMulti { dispatch_fn, .. } => visit(dispatch_fn),
        Ast::Nil
        | Ast::Bool(_)
        | Ast::Int(_)
        | Ast::Float(_)
        | Ast::Str(_)
        | Ast::Keyword(_)
        | Ast::Symbol(_)
        | Ast::GlobalRef(_)
        | Ast::Local(_)
        | Ast::Capture(_)
        | Ast::FnRef(_) => {}
    }
}

/// Adds to `read` the slot of every local that `ast` reads.
pub(crate) fn locals_read(ast: &Ast, read: &mut HashSet<u32>) {
    if let Ast::Local(slot) = ast {
        read.insert(*slot);
    }
    for_each_child(ast, &mut |child| locals_read(child, read));
}

impl FnGen<'_> {
    /// Clears every local root slot before a call when `tail` says the call is
    /// in tail position (#1511), then flushes `gc_sp` for the call.
    ///
    /// INVARIANT: the call's callee and arguments are already on the shadow
    /// stack, above the frame, so clearing the frame leaves them rooted.
    pub(crate) fn flush_sp_for_call(&mut self, tail: bool) {
        if tail {
            let locals: HashSet<u32> = self.root_slots.keys().copied().collect();
            self.clear_local_roots(&locals);
        }
        self.flush_sp();
    }

    /// At the entry of a `loop` whose `body` is in tail position, clears the
    /// root slots of the locals that `body` does not read, except the loop's
    /// own `slots` (#1511).
    pub(crate) fn clear_locals_dead_in_loop(&mut self, slots: &[u32], body: &Ast) {
        if !self.tail_positions.contains(body) {
            return;
        }
        let mut live: HashSet<u32> = slots.iter().copied().collect();
        locals_read(body, &mut live);
        let dead = self
            .root_slots
            .keys()
            .filter(|slot| !live.contains(slot))
            .copied()
            .collect();
        self.clear_local_roots(&dead);
    }

    /// Stores nil in the frame root slot of each local in `locals`. A function
    /// without a frame has no root slot to clear.
    fn clear_local_roots(&mut self, locals: &HashSet<u32>) {
        if self.frame_base.is_none() {
            return;
        }
        let mut root_slots: Vec<u32> = locals
            .iter()
            .filter_map(|local| self.root_slots.get(local).copied())
            .collect();
        root_slots.sort_unstable();
        for root_slot in root_slots {
            let nil = self.konst(NIL);
            self.set_frame_slot(root_slot, nil);
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/locals_clearing/mod.rs"]
mod tests;
