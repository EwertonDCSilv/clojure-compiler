//! Release of the caller's argument roots at the entry of a generic entry
//! (#1510).
//!
//! Every caller of a generic entry `(self, argc, argv)` pushes the arguments
//! in shadow-stack slots of its own, passes them as `argv`, and pops them
//! after the call without reading them: the direct path's and the IR
//! backend's calls, `CallValue`, `apply`, the slow path of a core fast call,
//! and the runtime's `call_fn1..3`, whose callers root the arguments they use
//! afterwards, and `cljn_multi_call`, which passes the dispatch function a copy
//! because the method gets the same `argv`. The entry copies each argument into its own
//! frame slot or into the rest list, so after that `argv` keeps alive only
//! what the caller no longer needs: a walk over a lazy seq passed as an
//! argument would otherwise keep its head alive until the call returns.
//!
//! ABI: a generic entry consumes its `argv`: after binding it may store nil
//! in `argv[0..argc)`. A caller that needs an argument after the call roots it
//! elsewhere and passes a copy.
//!
//! GC: the release runs after the binding stores and `collect_rest`, the only
//! allocation of the entry, so no safepoint sees an argument only in `argv`.
//!
//! The IR backend's integral pipeline reads its arguments from `argv` without
//! copying them, so it releases the whole `argv` only when no argument is live
//! at a safepoint. Otherwise it clears the word of each dead argument at a
//! loop entry or before a tail call (`FnGen::release_argv_word`, #1514).

use crate::constants::NIL;
use crate::locals_clearing::for_each_child;
use crate::{CValue, FnGen};
use clojure_analyzer::{Ast, Callee};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{types, InstBuilder, MemFlagsData as M};

/// Bytes of one `argv` slot.
const SLOT_BYTES: i64 = 8;

/// Whether a method `body` may run long enough after binding its arguments
/// for a dead one to matter: it has a `loop`, a `recur`, or a call that is
/// not a primitive. A body of only primitives runs a bounded amount of code,
/// so releasing `argv` there would only cost stores (#1510).
pub(crate) fn may_outlive_arguments(body: &Ast) -> bool {
    match body {
        Ast::Loop { .. }
        | Ast::Recur(_)
        | Ast::CallValue { .. }
        | Ast::Apply { .. }
        | Ast::Call {
            callee: Callee::Fn(_),
            ..
        } => true,
        _ => {
            let mut found = false;
            for_each_child(body, &mut |child| {
                found = found || may_outlive_arguments(child)
            });
            found
        }
    }
}

impl FnGen<'_> {
    /// Stores nil in `argv[0..argc)` after a method of `fixed` parameters
    /// has bound them, and with `variadic`, its rest list.
    ///
    /// INVARIANT: no safepoint after this point needs an argument in `argv`:
    /// each is in a frame slot, the rest list, or dead at every safepoint.
    pub(crate) fn release_argv(
        &mut self,
        (argc, argv): (CValue, CValue),
        fixed: usize,
        variadic: bool,
    ) {
        let nil = self.konst(NIL);
        for index in 0..fixed {
            let offset = i32::try_from(index as i64 * SLOT_BYTES).expect("argv offset");
            self.builder.ins().store(M::trusted(), nil, argv, offset);
        }
        if variadic {
            self.release_rest_argv((argc, argv), fixed);
        }
    }

    /// Stores nil in `argv[word]`, whose arguments are dead (#1514).
    ///
    /// ABI: `argv` is the generic entry's argument vector, which the entry
    /// consumes (#1510); `word` is below the received argument count.
    pub(crate) fn release_argv_word(&mut self, argv: CValue, word: u32) {
        let nil = self.konst(NIL);
        let offset = i32::try_from(i64::from(word) * SLOT_BYTES).expect("argv offset");
        self.builder.ins().store(M::trusted(), nil, argv, offset);
    }

    /// Stores nil in `argv[fixed..argc)` and continues in a new block.
    fn release_rest_argv(&mut self, (argc, argv): (CValue, CValue), fixed: usize) {
        let head = self.builder.create_block();
        let step = self.builder.create_block();
        let done = self.builder.create_block();
        self.builder.append_block_param(head, types::I64);
        let first = self.builder.ins().iconst(types::I64, fixed as i64);
        self.builder.ins().jump(head, &[first.into()]);
        self.builder.switch_to_block(head);
        let index = self.builder.block_params(head)[0];
        let more = self.builder.ins().icmp(IntCC::SignedLessThan, index, argc);
        self.builder.ins().brif(more, step, &[], done, &[]);
        self.builder.switch_to_block(step);
        self.builder.seal_block(step);
        let offset = self.builder.ins().imul_imm_s(index, SLOT_BYTES);
        let address = self.builder.ins().iadd(argv, offset);
        let nil = self.konst(NIL);
        self.builder.ins().store(M::trusted(), nil, address, 0);
        let next = self.builder.ins().iadd_imm_s(index, 1);
        self.builder.ins().jump(head, &[next.into()]);
        self.builder.seal_block(head);
        self.builder.switch_to_block(done);
        self.builder.seal_block(done);
    }
}

#[cfg(test)]
#[path = "../tests/unit/static_argv/mod.rs"]
mod tests;
