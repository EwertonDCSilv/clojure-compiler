//! Contract of the cached `gc_sp` across IR blocks (#511).
//!
//! A call flushes the cached `gc_sp` to the global and reloads it after the
//! callee returns. Within one block, the flush of a later call with no push
//! or pop in between is elided (#483). A block whose incoming edges all
//! carry the same synchronized value inherits that fact, and the arity
//! dispatch chain carries the entry's, so in these functions, which push
//! nothing, no call stores `gc_sp`: the module stores it only for a push, at
//! a join of two different reloads, and at a loop header, whose back edge is
//! not emitted when the header is.

#[allow(dead_code)]
mod ir_support;

use clojure_codegen::{compile_ir_module, CodegenOptions};
use clojure_ir::{
    Arity, Effects, Function, FunctionBuilder, FunctionId, InstructionKind, MethodEntry, Module,
    Representation, Terminator, ValueId,
};
use ir_support::{fixnum, function, module};

/// Effects of a call, which may do anything.
const CALL: Effects = Effects::READS_STATE
    .union(Effects::WRITES_STATE)
    .union(Effects::MAY_ALLOCATE)
    .union(Effects::MAY_SAFEPOINT)
    .union(Effects::MAY_THROW)
    .union(Effects::MAY_PERFORM_IO);

/// `(fn zero [] zero)`, the function the tested bodies call without
/// arguments. It reads its `self`, so inlining (#515) keeps the call.
const ZERO: FunctionId = FunctionId(0);
/// `(fn one [x] one)`, called with one argument, which is pushed: a
/// function that reads its `self` keeps the generic entry, which takes its
/// arguments in `argv` (#512).
const ONE: FunctionId = FunctionId(1);

/// What each branch of the tested `if` does before it returns.
#[derive(Clone, Copy)]
enum Branch {
    /// Returns a constant: no call.
    Constant,
    /// Calls `ZERO`, which pushes nothing.
    CallWithoutArguments,
    /// Calls `ONE` with a constant, which pushes it.
    CallWithAnArgument,
}

/// A call of `callee` with `arguments`.
fn call(builder: &mut FunctionBuilder, callee: FunctionId, arguments: Vec<ValueId>) -> ValueId {
    builder.append(
        InstructionKind::Call { callee, arguments },
        Representation::UnknownTagged,
        CALL,
        None,
    )
}

/// Emits the call of a branch of `kind`, if it has one, and returns the
/// constant the branch then returns. The call is not in tail position: a
/// tail call leaves the frame instead of flushing for a return.
fn branch(builder: &mut FunctionBuilder, kind: Branch) -> ValueId {
    match kind {
        Branch::Constant => {}
        Branch::CallWithoutArguments => {
            call(builder, ZERO, Vec::new());
        }
        Branch::CallWithAnArgument => {
            let argument = fixnum(builder, 3);
            call(builder, ONE, vec![argument]);
        }
    }
    fixnum(builder, 2)
}

/// `(fn [] (if (zero) <branch> <branch>))`, where each branch returns, or
/// with `join`, jumps to a block that calls `(zero)` and returns 5.
fn conditional(kind: Branch, join: bool) -> Function {
    function("ir_conditional", 0, |builder, _| {
        let condition = call(builder, ZERO, Vec::new());
        let then = builder.create_block(&[]);
        let otherwise = builder.create_block(&[]);
        let after = builder.create_block(&[]);
        builder.terminate(Terminator::CondBranch {
            condition,
            then_target: then,
            then_arguments: Vec::new(),
            else_target: otherwise,
            else_arguments: Vec::new(),
        });
        for block in [then, otherwise] {
            builder.switch_to_block(block);
            let result = branch(builder, kind);
            builder.terminate(if join {
                Terminator::Branch {
                    target: after,
                    arguments: Vec::new(),
                }
            } else {
                Terminator::Return(result)
            });
        }
        builder.switch_to_block(after);
        call(builder, ZERO, Vec::new());
        let five = fixnum(builder, 5);
        builder.terminate(Terminator::Return(five));
    })
}

/// `(fn [] (zero) (loop [] (if <test> (recur) 4)))`: the loop header is
/// reached from the entry and from its own back edge; its test is a call of
/// `(zero)` when `header_call` holds, and the constant 1 otherwise.
fn looping(header_call: bool) -> Function {
    function("ir_looping", 0, |builder, _| {
        call(builder, ZERO, Vec::new());
        let header = builder.create_block(&[]);
        let exit = builder.create_block(&[]);
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: Vec::new(),
        });
        builder.switch_to_block(header);
        let condition = if header_call {
            call(builder, ZERO, Vec::new())
        } else {
            fixnum(builder, 1)
        };
        builder.terminate(Terminator::CondBranch {
            condition,
            then_target: header,
            then_arguments: Vec::new(),
            else_target: exit,
            else_arguments: Vec::new(),
        });
        builder.switch_to_block(exit);
        let four = fixnum(builder, 4);
        builder.terminate(Terminator::Return(four));
    })
}

/// The module of `ZERO`, `ONE` and `tested`.
fn with_callees(tested: Function) -> Module {
    let zero = returns_self("ir_zero", 0);
    let one = returns_self("ir_one", 1);
    module(vec![zero, one, tested])
}

/// `(fn name [x…] name)` of `fixed` parameters, which returns its `self`.
fn returns_self(name: &str, fixed: u32) -> Function {
    let arity = Arity::fixed(fixed);
    let mut builder = FunctionBuilder::new(name);
    let this = builder.add_entry_parameter(Representation::CallableTagged);
    let method = builder.create_method_block(arity);
    builder.terminate(Terminator::ArityDispatch(vec![MethodEntry::new(
        arity, method,
    )]));
    builder.switch_to_block(method);
    builder.terminate(Terminator::Return(this));
    builder.finish()
}

/// The stores of the cached `gc_sp` to the global in the module of `tested`.
fn gc_sp_stores(tested: Function) -> u64 {
    let compiled = compile_ir_module(&with_callees(tested), CodegenOptions::default())
        .unwrap_or_else(|errors| panic!("{:?}", errors.items));
    compiled.object.stats.gc_sp_global_stores
}

/// The method entry, reached through the arity dispatch from the entry's
/// load, and both branches after the entry's call store no `gc_sp`; neither
/// does the arity error's call.
#[test]
fn calls_after_a_synchronized_edge_store_no_gc_sp() {
    assert_eq!(gc_sp_stores(conditional(Branch::Constant, false)), 0);
    assert_eq!(
        gc_sp_stores(conditional(Branch::CallWithoutArguments, false)),
        0
    );
}

/// A join whose two incoming edges carry the value reloaded after the
/// entry's call inherits it: its call stores nothing.
#[test]
fn a_join_of_one_synchronized_value_inherits_it() {
    assert_eq!(gc_sp_stores(conditional(Branch::Constant, true)), 0);
}

/// Rejection: the argument pushed before each branch's call changes the
/// cached `gc_sp`, so each branch flushes it before the call and publishes
/// its pop at the return.
#[test]
fn a_push_in_the_branch_keeps_its_flush() {
    assert_eq!(
        gc_sp_stores(conditional(Branch::CallWithAnArgument, false)),
        4
    );
}

/// Rejection: each branch reloads `gc_sp` after its own call, so the join
/// receives two different values and its call flushes, while the branches'
/// calls flush nothing.
#[test]
fn a_join_of_two_reloads_keeps_its_flush() {
    assert_eq!(
        gc_sp_stores(conditional(Branch::CallWithoutArguments, true)),
        1
    );
}

/// Rejection: a loop header is emitted before its back edge, whose state is
/// unknown then, so a call in the header flushes; without it nothing does.
#[test]
fn a_loop_header_keeps_its_flush() {
    assert_eq!(gc_sp_stores(looping(true)), 1);
    assert_eq!(gc_sp_stores(looping(false)), 0);
}
