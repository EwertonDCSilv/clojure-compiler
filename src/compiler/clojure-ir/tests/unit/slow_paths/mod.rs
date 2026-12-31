//! Unit tests for slow_paths.rs: which safepoints are hot.

use super::*;
use crate::{Arity, BinaryOp, Effects, FunctionBuilder, MethodEntry};

/// Effects of an allocating runtime call.
const ALLOC: Effects = Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT);

/// Effects of a checked operation, whose slow path may allocate and throw.
const CHECKED: Effects = ALLOC.union(Effects::MAY_THROW);

/// Appends a runtime call that returns a heap reference, such as a boxed
/// double.
fn heap(builder: &mut FunctionBuilder) -> ValueId {
    builder.append(
        InstructionKind::RuntimeCall {
            symbol: "cljn_alloc".into(),
            arguments: Vec::new(),
        },
        Representation::HeapReference,
        ALLOC,
        None,
    )
}

/// Appends the checked sum of `left` and `right`.
fn checked_add(builder: &mut FunctionBuilder, left: ValueId, right: ValueId) -> ValueId {
    builder.append(
        InstructionKind::Binary {
            op: BinaryOp::Add,
            left,
            right,
        },
        Representation::UnknownTagged,
        CHECKED,
        None,
    )
}

/// A tagged function of one fixed parameter, whose body `body` writes from
/// the method block, block 1, with that parameter.
fn generic(body: impl FnOnce(&mut FunctionBuilder, ValueId)) -> Function {
    let mut builder = FunctionBuilder::new("f");
    builder.add_entry_parameter(Representation::CallableTagged);
    let arity = Arity::fixed(1);
    let method = builder.create_method_block(arity);
    builder.terminate(Terminator::ArityDispatch(vec![MethodEntry::new(
        arity, method,
    )]));
    builder.switch_to_block(method);
    let parameter = builder.parameters(method)[0];
    body(&mut builder, parameter);
    builder.finish()
}

/// In block 1: i0 adds the fixnum-or-unknown parameter, i1 allocates, and i2
/// adds the heap result. Only the first addition is cold.
#[test]
fn a_checked_operation_is_hot_only_with_a_boxed_operand() {
    let function = generic(|builder, n| {
        checked_add(builder, n, n);
        let boxed = heap(builder);
        let sum = checked_add(builder, boxed, n);
        builder.terminate(Terminator::Return(sum));
    });
    let hot = HotSites::new(&function);
    let block = function.blocks[1].id;
    let hot_at = |index| hot.is_hot(&function, Site::Instruction(block, index));
    assert_eq!([hot_at(0), hot_at(1), hot_at(2)], [false, true, true]);
    assert!(hot.is_hot(&function, Site::Terminator(block)));
}

/// A loop parameter that receives a heap value on entry, and the sums of it
/// on the back edge, may be a boxed number: its additions in the loop are
/// hot. A loop over the fixnum parameter keeps its additions cold.
#[test]
fn a_loop_parameter_that_receives_a_boxed_number_makes_its_operations_hot() {
    let function = |boxed_entry: bool| {
        generic(|builder, n| {
            let initial = if boxed_entry { heap(builder) } else { n };
            let header = builder.create_block(&[Representation::UnknownTagged]);
            builder.terminate(Terminator::Branch {
                target: header,
                arguments: vec![initial],
            });
            builder.switch_to_block(header);
            let z = builder.parameters(header)[0];
            let next = checked_add(builder, z, n);
            builder.terminate(Terminator::CondBranch {
                condition: n,
                then_target: header,
                then_arguments: vec![next],
                else_target: header,
                else_arguments: vec![n],
            });
        })
    };
    for boxed_entry in [true, false] {
        let function = function(boxed_entry);
        let hot = HotSites::new(&function);
        let add = Site::Instruction(function.blocks[2].id, 0);
        assert_eq!(hot.is_hot(&function, add), boxed_entry, "{boxed_entry}");
    }
}
