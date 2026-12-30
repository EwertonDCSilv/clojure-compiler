//! Branches of `if` tests on the flag of a comparison (#1161).
//!
//! As a value, `(< i n)` is `true` or `false`, which `select` materializes.
//! An `if` then compared that value with `false` and `nil` again before its
//! branch. [`FnGen::branch_on`] instead branches on the comparison flag itself,
//! the positional encoding of a boolean (*Engineering a Compiler*, 2nd ed.,
//! §7.4.1). It covers, as the test of an `if` (and of `when` and `cond`, which
//! expand to it):
//!
//! - the numeric comparisons `<`, `<=`, `>` and `>=`, with their fixnum fast
//!   path and runtime slow path, and the comparisons the IR proved fixnum;
//! - `not`, which swaps the targets, `nil?`, and `identical?`;
//! - the compiled-core predicates `pos?`, `neg?` and `==`, the core call kept
//!   for a non-fixnum operand, and `some?`, `true?` and `false?`;
//! - an `if` or a `let` as the test, so `and` and `or`, whose expansion binds
//!   the first operand to a local that the `if` then tests, jump to the targets
//!   when that operand is one of the tests above.
//!
//! Any other test is evaluated as a value and branches when it is neither
//! `nil` nor `false`, as before.
//!
//! INVARIANT: every call [`is_flag_test`] accepts yields `true` or `false` as
//! a value, so a branch on its flag sees the truthiness of that value. A slow
//! path tests the value its runtime or core call returns for `nil` and `false`.
//! GC: each branch has net-zero shadow-stack effect: the operands stay rooted
//! by [`FnGen::operand`] until their slow-path call returns, and every path
//! pops them before its terminating branch, so both targets see the depth
//! they had before the test.

use super::core_fast_calls::{core_fast_op, CoreFastOp};
use crate::constants::{FALSEV, NIL, TRUEV};
use crate::inline_double::{double_condition, is_double_literal};
use crate::value::VKind;
use crate::{CValue, FnGen};
use clojure_analyzer::{Ast, Callee, Prim, QueryOp};
use clojure_diagnostics::Diagnostic;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{Block, InstBuilder};

/// The blocks an `if` test branches to.
#[derive(Clone, Copy)]
pub(crate) struct Targets {
    /// Entered when the test is truthy.
    pub(crate) then: Block,
    /// Entered when the test is `nil` or `false`.
    pub(crate) otherwise: Block,
}

impl Targets {
    /// The targets of the negated test.
    fn swapped(self) -> Targets {
        Targets {
            then: self.otherwise,
            otherwise: self.then,
        }
    }
}

/// The signed condition of a numeric comparison primitive, or `None`.
fn comparison_cc(prim: Prim) -> Option<IntCC> {
    Some(match prim {
        Prim::Lt => IntCC::SignedLessThan,
        Prim::Le => IntCC::SignedLessThanOrEqual,
        Prim::Gt => IntCC::SignedGreaterThan,
        Prim::Ge => IntCC::SignedGreaterThanOrEqual,
        _ => return None,
    })
}

/// The word comparison of compiled-core `some?`, `true?` or `false?` with
/// one argument, which compare their operand with one constant, or `None`.
pub(super) fn core_constant_test(name: &str, argc: usize) -> Option<(IntCC, i64)> {
    CoreFastOp::of(name, argc).and_then(constant_test)
}

/// The comparison and word of the constant test `op` (`some?`, `true?` or
/// `false?`); `None` for any other operation. Shared with the IR backend
/// (#1455).
pub(crate) fn constant_test(op: CoreFastOp) -> Option<(IntCC, i64)> {
    match op {
        CoreFastOp::IsSome => Some((IntCC::NotEqual, NIL)),
        CoreFastOp::IsTrue => Some((IntCC::Equal, TRUEV)),
        CoreFastOp::IsFalse => Some((IntCC::Equal, FALSEV)),
        _ => None,
    }
}

/// Whether `name` with `argc` arguments is a compiled-core predicate with an
/// inline fixnum test: `pos?`, `neg?`, `==`, `zero?`, `even?`, `odd?`,
/// `integer?` or `reduced?`.
fn core_fixnum_predicate(name: &str, argc: usize) -> Option<CoreFastOp> {
    use CoreFastOp::*;
    match core_fast_op(name, argc) {
        Some(op @ (Pos | Neg | NumEq | Zero | Even | Odd | IsInteger | IsReduced)) => Some(op),
        _ => None,
    }
}

/// Whether `test` is a call [`FnGen::branch_on`] branches on by flag, whose
/// value is always `true` or `false`.
fn is_flag_test(test: &Ast) -> bool {
    let Ast::Call { callee, args, .. } = test else {
        return false;
    };
    match callee {
        Callee::Prim(Prim::Not | Prim::NilP | Prim::Query(QueryOp::Identical)) => true,
        Callee::Prim(prim) => comparison_cc(*prim).is_some(),
        Callee::ProvenFixnumPrim(prim) => *prim == Prim::Eq || comparison_cc(*prim).is_some(),
        Callee::Fn(name) => {
            core_constant_test(name, args.len()).is_some()
                || core_fixnum_predicate(name, args.len()).is_some()
        }
    }
}

impl FnGen<'_> {
    /// Emits the branch of `(if test …)`: to `targets.then` when `test` is
    /// truthy, otherwise to `targets.otherwise`, terminating the current
    /// block. Net-zero shadow-stack effect on every path.
    ///
    /// # Errors
    ///
    /// Propagates operand lowering failures.
    pub(crate) fn branch_on(&mut self, test: &Ast, targets: Targets) -> Result<(), Diagnostic> {
        match test {
            Ast::Call { callee, args, .. } if self.branch_on_call(callee, args, targets)? => Ok(()),
            Ast::If(condition, then, otherwise) => {
                self.branch_on_if(condition, [then, otherwise], targets)
            }
            Ast::Let { slots, body } => self.branch_on_let(slots, body, targets),
            _ => {
                let condition = self.if_condition(test)?;
                self.branch(condition, targets);
                Ok(())
            }
        }
    }

    /// Terminates the current block with a branch on `condition`.
    fn branch(&mut self, condition: CValue, targets: Targets) {
        self.builder
            .ins()
            .brif(condition, targets.then, &[], targets.otherwise, &[]);
    }

    /// Branches on the flag of a call the module covers; `Ok(false)`,
    /// emitting nothing, for any other call.
    fn branch_on_call(
        &mut self,
        callee: &Callee,
        args: &[Ast],
        targets: Targets,
    ) -> Result<bool, Diagnostic> {
        match (callee, args) {
            (Callee::Prim(Prim::Not), [x]) => self.branch_on(x, targets.swapped())?,
            (Callee::Prim(Prim::NilP), [x]) => {
                self.branch_on_constant(IntCC::Equal, x, NIL, targets)?
            }
            (Callee::Prim(Prim::Query(QueryOp::Identical)), [x, y]) => {
                self.branch_on_identical(x, y, targets)?
            }
            (Callee::Prim(prim), [x, y]) if comparison_cc(*prim).is_some() => {
                self.branch_on_comparison(*prim, [x, y], targets)?
            }
            (Callee::ProvenFixnumPrim(prim), [x, y])
                if *prim == Prim::Eq || comparison_cc(*prim).is_some() =>
            {
                self.branch_on_proven(*prim, [x, y], targets)?
            }
            (Callee::Fn(name), _) => return self.branch_on_core_predicate(name, args, targets),
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Branches on the comparison `cc` of `x` with the constant word `word`.
    fn branch_on_constant(
        &mut self,
        cc: IntCC,
        x: &Ast,
        word: i64,
        targets: Targets,
    ) -> Result<(), Diagnostic> {
        let (value, pushed) = self.operand(x)?;
        let holds = self.builder.ins().icmp_imm_s(cc, value, word);
        self.gc_popn(usize::from(pushed));
        self.stats.borrow_mut().flag_branches += 1;
        self.branch(holds, targets);
        Ok(())
    }

    /// Branches on `(identical? x y)`: equal words are identical; different
    /// words ask `cljn_identical`, which relates two handles of one Java
    /// object.
    fn branch_on_identical(
        &mut self,
        x: &Ast,
        y: &Ast,
        targets: Targets,
    ) -> Result<(), Diagnostic> {
        let (left, left_pushed) = self.operand(x)?;
        let (right, right_pushed) = self.operand(y)?;
        let roots = usize::from(left_pushed) + usize::from(right_pushed);
        let same = self.builder.ins().icmp(IntCC::Equal, left, right);
        let equal = self.builder.create_block();
        let different = self.builder.create_block();
        self.builder.ins().brif(same, equal, &[], different, &[]);
        self.builder.switch_to_block(equal);
        self.builder.seal_block(equal);
        self.gc_popn(roots);
        self.stats.borrow_mut().flag_branches += 1;
        self.builder.ins().jump(targets.then, &[]);
        self.builder.switch_to_block(different);
        self.builder.seal_block(different);
        let answer = self.call2(self.rt.identical, left, right);
        self.gc_popn(roots);
        self.branch_on_answer(answer, targets);
        Ok(())
    }

    /// Branches on a numeric comparison: on its flag when both operands are
    /// fixnums, whose tagging preserves signed order, and otherwise on the
    /// answer of its runtime function.
    fn branch_on_comparison(
        &mut self,
        prim: Prim,
        [x, y]: [&Ast; 2],
        targets: Targets,
    ) -> Result<(), Diagnostic> {
        let cc = comparison_cc(prim).expect("a comparison primitive");
        let slow = match prim {
            Prim::Lt => self.rt.lt,
            Prim::Le => self.rt.le,
            Prim::Gt => self.rt.gt,
            _ => self.rt.ge,
        };
        let (left, left_pushed) = self.operand(x)?;
        let (right, right_pushed) = self.operand(y)?;
        let roots = usize::from(left_pushed) + usize::from(right_pushed);
        let fixnums = self.fix_both_guard(left, right);
        self.branch_with_slow_path(fixnums, roots, targets, |this| {
            this.builder.ins().icmp(cc, left, right)
        });
        if is_double_literal(x) || is_double_literal(y) {
            self.branch_on_doubles(cc, (left, right), roots, targets);
        }
        let answer = self.call2(slow, left, right);
        self.gc_popn(roots);
        self.branch_on_answer(answer, targets);
        Ok(())
    }

    /// In the slow block of a comparison `cc` with a double literal operand:
    /// pops `roots` and branches to `targets` on the comparison of the
    /// operands as doubles (#1181), then
    /// leaves a new block current, sealed, for the runtime call, which two
    /// fixnums, other numbers and non-numbers take.
    fn branch_on_doubles(
        &mut self,
        cc: IntCC,
        operands: (CValue, CValue),
        roots: usize,
        targets: Targets,
    ) {
        let Some(condition) = double_condition(cc) else {
            return;
        };
        let call = self.builder.create_block();
        let holds = self.double_order(condition, operands, call);
        self.gc_popn(roots);
        self.branch(holds, targets);
        self.builder.switch_to_block(call);
        self.builder.seal_block(call);
    }

    /// Emits `brif fast_case, fast, slow`. In the fast block, pops `roots` and
    /// branches to `targets` on the flag `fast` computes; then leaves the slow
    /// block current for the caller's slow path.
    fn branch_with_slow_path(
        &mut self,
        fast_case: CValue,
        roots: usize,
        targets: Targets,
        fast: impl FnOnce(&mut Self) -> CValue,
    ) {
        let fast_block = self.builder.create_block();
        let slow_block = self.builder.create_block();
        self.builder
            .ins()
            .brif(fast_case, fast_block, &[], slow_block, &[]);
        self.builder.switch_to_block(fast_block);
        self.builder.seal_block(fast_block);
        let holds = fast(self);
        self.gc_popn(roots);
        self.stats.borrow_mut().flag_branches += 1;
        self.branch(holds, targets);
        self.builder.switch_to_block(slow_block);
        self.builder.seal_block(slow_block);
    }

    /// Branches on a comparison whose operands the IR proved fixnum, without
    /// a slow path: on raw payloads under ADR-0015, otherwise on tagged words.
    fn branch_on_proven(
        &mut self,
        prim: Prim,
        [x, y]: [&Ast; 2],
        targets: Targets,
    ) -> Result<(), Diagnostic> {
        let cc = comparison_cc(prim).unwrap_or(IntCC::Equal);
        let (left, right, roots) = if self.enable_adr15 {
            let (left, left_roots) = self.raw_fixnum_operand(x)?;
            let (right, right_roots) = self.raw_fixnum_operand(y)?;
            (left, right, left_roots + right_roots)
        } else {
            let (left, left_pushed) = self.operand(x)?;
            let (right, right_pushed) = self.operand(y)?;
            let roots = usize::from(left_pushed) + usize::from(right_pushed);
            (left, right, roots)
        };
        let holds = self.builder.ins().icmp(cc, left, right);
        self.gc_popn(roots);
        self.stats.borrow_mut().flag_branches += 1;
        self.branch(holds, targets);
        Ok(())
    }

    /// Branches on a compiled-core predicate call `name` with `args`;
    /// `Ok(false)`, emitting nothing, when it is not one of those covered.
    fn branch_on_core_predicate(
        &mut self,
        name: &str,
        args: &[Ast],
        targets: Targets,
    ) -> Result<bool, Diagnostic> {
        if let Some((cc, word)) = core_constant_test(name, args.len()) {
            self.branch_on_constant(cc, &args[0], word, targets)?;
            return Ok(true);
        }
        let Some(op) = core_fixnum_predicate(name, args.len()) else {
            return Ok(false);
        };
        self.stats.borrow_mut().inline_core_calls += 1;
        let mut values = Vec::with_capacity(args.len());
        let mut roots = 0;
        for argument in args {
            let (value, pushed) = self.operand(argument)?;
            roots += usize::from(pushed);
            values.push(value);
        }
        let fixnums = match values[..] {
            [x] => self.fix_guard(x),
            [x, y] => self.fix_both_guard(x, y),
            _ => unreachable!("core predicates take one or two operands"),
        };
        self.branch_with_slow_path(fixnums, roots, targets, |this| {
            this.fixnum_predicate(op, &values)
                .expect("core_fixnum_predicate admits only predicates")
        });
        let answer = self.core_slow_call(name, &values);
        self.gc_popn(roots);
        self.branch_on_answer(answer, targets);
        Ok(true)
    }

    /// Branches on the truthiness of `answer`, the value a slow path returned.
    fn branch_on_answer(&mut self, answer: CValue, targets: Targets) {
        let not_false = self
            .builder
            .ins()
            .icmp_imm_s(IntCC::NotEqual, answer, FALSEV);
        let not_nil = self.builder.ins().icmp_imm_s(IntCC::NotEqual, answer, NIL);
        let truthy = self.builder.ins().band(not_false, not_nil);
        self.branch(truthy, targets);
    }

    /// Branches on `(if condition then otherwise)` as a test: `condition`
    /// selects which of the two branches is tested, each jumping to `targets`.
    fn branch_on_if(
        &mut self,
        condition: &Ast,
        branches: [&Ast; 2],
        targets: Targets,
    ) -> Result<(), Diagnostic> {
        let inner = Targets {
            then: self.builder.create_block(),
            otherwise: self.builder.create_block(),
        };
        self.branch_on(condition, inner)?;
        for (block, branch) in [inner.then, inner.otherwise].into_iter().zip(branches) {
            self.builder.switch_to_block(block);
            self.builder.seal_block(block);
            self.branch_on(branch, targets)?;
        }
        Ok(())
    }

    /// Branches on a `let` as a test: binds its slots, then branches on its
    /// body. The expansion of `and` and `or`, `(let [g x] (if g …))` with a
    /// flag test `x`, branches on `x` and binds `g` to `true` or `false` in
    /// each successor; there, a branch that is `g` itself jumps to `targets`.
    fn branch_on_let(
        &mut self,
        slots: &[(u32, Ast)],
        body: &Ast,
        targets: Targets,
    ) -> Result<(), Diagnostic> {
        if let ([(slot, init)], Ast::If(test, then, otherwise)) = (slots, body) {
            if matches!(**test, Ast::Local(local) if local == *slot) && is_flag_test(init) {
                return self.branch_on_bound_flag(*slot, init, [then, otherwise], targets);
            }
        }
        self.bind_let_slots(slots)?;
        self.branch_on(body, targets)
    }

    /// Branches on the flag test `init` bound to `slot`, then tests the branch
    /// of `(if slot then otherwise)` it selects with `slot` bound to its value.
    fn branch_on_bound_flag(
        &mut self,
        slot: u32,
        init: &Ast,
        branches: [&Ast; 2],
        targets: Targets,
    ) -> Result<(), Diagnostic> {
        let inner = Targets {
            then: self.builder.create_block(),
            otherwise: self.builder.create_block(),
        };
        self.branch_on(init, inner)?;
        let successors = [
            (inner.then, TRUEV, targets.then),
            (inner.otherwise, FALSEV, targets.otherwise),
        ];
        for ((block, word, exit), branch) in successors.into_iter().zip(branches) {
            self.builder.switch_to_block(block);
            self.builder.seal_block(block);
            let value = self.konst(word);
            self.bind_local_kind(slot, value, VKind::Imm);
            if matches!(branch, Ast::Local(local) if *local == slot) {
                self.builder.ins().jump(exit, &[]);
            } else {
                self.branch_on(branch, targets)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/runtime_calls/branch_conditions/mod.rs"]
mod tests;
