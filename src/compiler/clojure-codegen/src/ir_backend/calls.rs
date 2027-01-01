//! Emission of the IR backend's calls and closures (#1444), in the direct
//! path's order of runtime calls.
//!
//! GC: every argument of a call is pushed on the shadow stack, so `argv`
//! points into roots for the whole call, and the pushes are popped after it
//! returns, leaving the depth unchanged. The result is unrooted; a root store
//! of the plan follows it when it lives across a later safepoint. The
//! operands of a closure construction, an allocating safepoint, are in frame
//! slots of the plan, so the captures are rooted while `cljn_make_fn` runs,
//! and `cljn_fn_set_free` does not allocate.
//!
//! ABI: every entry is `(self, argc, argv) -> Value`. A direct call passes
//! `nil` as `self`, as the direct path does for a top-level function.

use crate::constants::NIL;
use crate::runtime_calls::constant_test;
use crate::{CValue, FnGen};
use clojure_ir::{CoreFastOp, InlineOp};
use cranelift_codegen::ir::{types, AbiParam, InstBuilder};
use cranelift_module::{FuncId, Module as _};

/// Calls the generic entry `callee` with the tagged `arguments`.
pub(super) fn direct(generator: &mut FnGen<'_>, callee: FuncId, arguments: &[CValue]) -> CValue {
    generator.stats.borrow_mut().generic_direct_calls += 1;
    for &argument in arguments {
        generator.gc_push_val(argument);
    }
    let argc = count(generator, arguments.len());
    let argv = generator.inline_argv(argc);
    let nil = generator.konst(NIL);
    let function = generator.func_ref(callee);
    generator.flush_sp();
    let call = generator.builder.ins().call(function, &[nil, argc, argv]);
    generator.sync_sp();
    let result = generator.builder.inst_results(call)[0];
    generator.gc_popn(arguments.len());
    result
}

/// The value of the `CoreFast` of `op` on the tagged `arguments` (#1455,
/// D65), with the direct path's inline fast path: a word comparison for a
/// constant test, the ASCII read for `.charAt`, the cons step for `next`
/// (#1476), and the fixnum operation for the others, whose slow path is the
/// generic call of `callee`.
///
/// GC: the slow path first stores the pending `SlowPathRootStore`s, then
/// roots the arguments in `argv` for the call; the fast path never
/// allocates.
pub(super) fn core_fast(
    generator: &mut FnGen<'_>,
    op: CoreFastOp,
    callee: FuncId,
    arguments: &[CValue],
) -> CValue {
    generator.stats.borrow_mut().inline_core_calls += 1;
    if let Some((condition, word)) = constant_test(op) {
        // INVARIANT: the module verifier accepted the `CoreFast`, so a
        // constant test has exactly its one argument.
        let holds = generator
            .builder
            .ins()
            .icmp_imm_s(condition, arguments[0], word);
        return generator.boolean(holds);
    }
    match (op, arguments) {
        (CoreFastOp::CharAt, [coll, idx]) => generator.char_at_values(*coll, *idx, callee),
        (CoreFastOp::Next, [coll]) => generator.next_values(*coll, callee),
        _ => generator.core_fast_values(op, arguments, callee),
    }
}

/// The value of the `InlineCall` of `op` on the tagged `arguments` (#1456,
/// D66), with the direct path's inline fast path and the runtime call of
/// [`InlineOp::slow_symbol`] as its slow path; `None` when the argument count
/// is not the arity of `op`, which the module verifier rejects.
///
/// GC: every slow path first stores the pending `SlowPathRootStore`s, then
/// roots the arguments for the call; the fast paths never allocate.
pub(super) fn inline(
    generator: &mut FnGen<'_>,
    op: InlineOp,
    arguments: &[CValue],
) -> Option<CValue> {
    Some(match (op, arguments) {
        (InlineOp::UncheckedInc, [value]) => {
            let slow = generator.rt.unchecked_inc;
            generator.gen_fix_unop(*value, 1, slow, true)
        }
        (InlineOp::Quot | InlineOp::Mod, [a, b]) => {
            generator.division_values(*a, *b, op == InlineOp::Quot, None)
        }
        (InlineOp::QuotByPowerOfTwo(divisor), [a, b]) => {
            generator.division_values(*a, *b, true, Some(divisor))
        }
        (InlineOp::ModByPowerOfTwo(divisor), [a, b]) => {
            generator.division_values(*a, *b, false, Some(divisor))
        }
        (InlineOp::Max | InlineOp::Min, [a, b]) => {
            generator.extremum_values(*a, *b, op == InlineOp::Max)
        }
        (InlineOp::Count, [value]) => generator.count_values(*value),
        (InlineOp::Nth, [coll, idx]) => generator.nth_values(*coll, *idx),
        (InlineOp::VectorNth { proven_index }, [coll, idx]) => {
            generator.proven_vector_nth_values(*coll, *idx, proven_index)
        }
        (InlineOp::IsZero, [value]) => generator.zero_values(*value),
        _ => return None,
    })
}

/// The vector of the tagged `items` (#1458), built as the direct path's
/// literal: the items are spilled in order into consecutive shadow-stack
/// slots, and `cljn_vec_of` copies them into the tail node of one vector.
///
/// GC: the spilled slots root the items while `cljn_vec_of` allocates, and
/// are popped after it returns; the vector is unrooted.
///
/// ABI: `cljn_vec_of(items, n)` reads `n` values from `items`, the top `n`
/// shadow-stack slots, with `n` at most `VECTOR_OF_MAX`.
pub(super) fn vector_of(generator: &mut FnGen<'_>, items: &[CValue]) -> CValue {
    for &item in items {
        generator.gc_push_val(item);
    }
    let count = count(generator, items.len());
    let first = generator.inline_argv(count);
    let vector = generator.call2(generator.rt.vec_of, first, count);
    generator.gc_popn(items.len());
    vector
}

/// Calls the private entry `callee` with its parameter `words` (ADR-0015).
///
/// GC: a private entry has no `argv`; the call is a safepoint, so the root
/// plan keeps each heap argument in a frame slot across it.
pub(super) fn private(generator: &mut FnGen<'_>, callee: FuncId, words: &[CValue]) -> CValue {
    generator.stats.borrow_mut().specialized_direct_calls += 1;
    let function = generator.func_ref(callee);
    generator.flush_sp();
    let call = generator.builder.ins().call(function, words);
    generator.sync_sp();
    generator.builder.inst_results(call)[0]
}

/// Calls the value `callee` with the tagged `arguments`: a function object
/// directly, any other callable through `cljn_as_fn`, which wraps a keyword or
/// a collection and rejects any other value that is not a function (#1180).
pub(super) fn value(generator: &mut FnGen<'_>, callee: CValue, arguments: &[CValue]) -> CValue {
    generator.gc_push_val(callee);
    for &argument in arguments {
        generator.gc_push_val(argument);
    }
    let callee = generator.callable_function(callee);
    let argc = count(generator, arguments.len());
    let result = indirect(generator, callee, argc);
    generator.gc_popn(1 + arguments.len());
    result
}

/// `(apply callee fixed… sequence)`: `cljn_spread_args` pushes the elements
/// of `sequence` above the fixed arguments and returns the total count.
pub(super) fn apply(
    generator: &mut FnGen<'_>,
    callee: CValue,
    fixed: &[CValue],
    sequence: CValue,
) -> CValue {
    generator.gc_push_val(callee);
    for &argument in fixed {
        generator.gc_push_val(argument);
    }
    let fixed_count = count(generator, fixed.len());
    let total = generator.call2(generator.rt.spread_args, fixed_count, sequence);
    let callee = generator.callable_function(callee);
    let result = indirect(generator, callee, total);
    // Pop the callee, the fixed arguments, and the spread elements.
    let pushed = generator.builder.ins().iadd_imm_s(total, 1);
    generator.gc_popn_val(pushed);
    result
}

/// A closure of the generic entry `function`, of callable `arity`, over the
/// tagged `captures`, in capture order.
pub(super) fn closure(
    generator: &mut FnGen<'_>,
    function: FuncId,
    arity: usize,
    captures: &[CValue],
) -> CValue {
    let code = generator.func_addr(function);
    let arity = count(generator, arity);
    let free = count(generator, captures.len());
    let value = generator.call3(generator.rt.make_fn, code, arity, free);
    for (index, &capture) in captures.iter().enumerate() {
        let index = count(generator, index);
        generator.call_void3(generator.rt.set_free, value, index, capture);
    }
    value
}

/// Capture `index` of the running closure `closure`.
pub(super) fn capture(generator: &mut FnGen<'_>, closure: CValue, index: u32) -> CValue {
    let index = generator.builder.ins().iconst(types::I64, i64::from(index));
    generator.call2(generator.rt.fn_free, closure, index)
}

/// Calls the function value `callee` with the `argc` arguments on top of the
/// shadow stack.
fn indirect(generator: &mut FnGen<'_>, callee: CValue, argc: CValue) -> CValue {
    let argv = generator.inline_argv(argc);
    let code = generator.function_code(callee);
    let mut signature = generator.module.make_signature();
    signature.params.push(AbiParam::new(types::I64));
    signature.params.push(AbiParam::new(types::I64));
    signature.params.push(AbiParam::new(generator.ptr));
    signature.returns.push(AbiParam::new(types::I64));
    let signature = generator.builder.import_signature(signature);
    generator.flush_sp();
    let call = generator
        .builder
        .ins()
        .call_indirect(signature, code, &[callee, argc, argv]);
    generator.sync_sp();
    generator.builder.inst_results(call)[0]
}

/// The `i64` constant `value`.
fn count(generator: &mut FnGen<'_>, value: usize) -> CValue {
    let value = i64::try_from(value).unwrap_or(i64::MAX);
    generator.builder.ins().iconst(types::I64, value)
}
