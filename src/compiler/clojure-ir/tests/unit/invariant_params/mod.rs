//! Unit tests for invariant_params.rs: which block parameters are trivial
//! phis, and how their removal rewrites edges and uses (#1535).

use super::*;
use crate::{
    verify_function, Arity, BinaryOp, Constant, Effects, FunctionBuilder, InstructionKind,
    MethodEntry, Representation, VerifyOptions,
};

/// Effects of checked arithmetic with its slow path.
const CHECKED: Effects = Effects::MAY_ALLOCATE
    .union(Effects::MAY_SAFEPOINT)
    .union(Effects::MAY_THROW);

/// What the loop's back edge passes for `v`.
#[derive(Clone, Copy, PartialEq)]
enum BackEdge {
    /// `v` itself, as `(recur f v (inc i))` does.
    Same,
    /// The sum computed in the body, a second value.
    Other,
}

/// Appends the checked binary `op` on `left` and `right`.
fn binary(builder: &mut FunctionBuilder, op: BinaryOp, left: ValueId, right: ValueId) -> ValueId {
    let kind = InstructionKind::Binary { op, left, right };
    builder.append(kind, Representation::UnknownTagged, CHECKED, None)
}

/// Appends the fixnum `value`, tagged.
fn fixnum(builder: &mut FunctionBuilder, value: i64) -> ValueId {
    builder.append(
        InstructionKind::Constant(Constant::Fixnum(value)),
        Representation::FixnumTagged,
        Effects::none(),
        None,
    )
}

/// `(fn [f v] (loop [f f v v i 0] (if (< i 10) (recur f v' (+ i 1)) (+ f v))))`,
/// where the back edge passes `v'` as `back` says, with the header block.
fn counting_loop(back: BackEdge) -> (Function, BlockId) {
    let arity = Arity::fixed(2);
    let mut builder = FunctionBuilder::new("f");
    builder.add_entry_parameter(Representation::CallableTagged);
    let method = builder.create_method_block(arity);
    builder.terminate(Terminator::ArityDispatch(vec![MethodEntry::new(
        arity, method,
    )]));
    let tagged = [Representation::UnknownTagged; 3];
    let header = builder.create_block(&tagged);
    let body = builder.create_block(&[]);
    let exit = builder.create_block(&[]);
    builder.switch_to_block(method);
    let arguments = builder.parameters(method);
    let zero = builder.append(
        InstructionKind::Constant(Constant::Fixnum(0)),
        Representation::UnknownTagged,
        Effects::none(),
        None,
    );
    builder.terminate(Terminator::Branch {
        target: header,
        arguments: vec![arguments[0], arguments[1], zero],
    });
    builder.switch_to_block(header);
    let [f, v, i] = builder.parameters(header)[..] else {
        unreachable!("the header has three parameters");
    };
    let ten = fixnum(&mut builder, 10);
    let condition = binary(&mut builder, BinaryOp::LessThan, i, ten);
    builder.terminate(Terminator::CondBranch {
        condition,
        then_target: body,
        then_arguments: Vec::new(),
        else_target: exit,
        else_arguments: Vec::new(),
    });
    builder.switch_to_block(body);
    let one = fixnum(&mut builder, 1);
    let next = binary(&mut builder, BinaryOp::Add, i, one);
    let v_next = match back {
        BackEdge::Same => v,
        BackEdge::Other => binary(&mut builder, BinaryOp::Add, v, one),
    };
    builder.terminate(Terminator::Branch {
        target: header,
        arguments: vec![f, v_next, next],
    });
    builder.switch_to_block(exit);
    let sum = binary(&mut builder, BinaryOp::Add, f, v);
    builder.terminate(Terminator::Return(sum));
    (builder.finish(), header)
}

/// The parameters of `block` in `function`.
fn parameters(function: &Function, block: BlockId) -> Vec<ValueId> {
    let block = function.block(block).expect("block exists");
    block
        .parameters
        .iter()
        .map(|parameter| parameter.value)
        .collect()
}

/// The operands of every instruction and terminator of `function`.
fn operands(function: &Function) -> BTreeSet<ValueId> {
    function
        .blocks
        .iter()
        .flat_map(|block| {
            let instructions = block.instructions.iter().flat_map(|i| i.kind.operands());
            instructions.chain(block.terminator.operands())
        })
        .collect()
}

#[test]
fn a_loop_parameter_that_recur_passes_unchanged_becomes_its_initial_value() {
    let (mut function, header) = counting_loop(BackEdge::Same);
    let method = function.blocks[1].id;
    let initial = parameters(&function, method);
    let [f, v, i] = parameters(&function, header)[..] else {
        unreachable!("three parameters");
    };
    assert_eq!(forward_invariant_parameters(&mut function), 2);
    assert_eq!(parameters(&function, header), vec![i]);
    let used = operands(&function);
    assert!(!used.contains(&f) && !used.contains(&v));
    assert!(used.contains(&initial[0]) && used.contains(&initial[1]));
    assert!(!function.representations.contains_key(&f));
    verify_function(&function, VerifyOptions::default()).expect("valid IR");
}

#[test]
fn a_parameter_of_two_values_and_the_method_block_are_kept() {
    let (mut function, header) = counting_loop(BackEdge::Other);
    let method = function.blocks[1].id;
    let [_, v, i] = parameters(&function, header)[..] else {
        unreachable!("three parameters");
    };
    assert_eq!(forward_invariant_parameters(&mut function), 1);
    assert_eq!(parameters(&function, header), vec![v, i]);
    assert_eq!(parameters(&function, method).len(), 2);
    verify_function(&function, VerifyOptions::default()).expect("valid IR");
}

#[test]
fn a_parameter_of_another_representation_is_kept() {
    let (mut function, header) = counting_loop(BackEdge::Same);
    let method = function.blocks[1].id;
    for parameter in parameters(&function, method) {
        function
            .representations
            .insert(parameter, Representation::HeapReference);
    }
    let block = function.blocks.iter_mut().find(|block| block.id == method);
    for parameter in &mut block.expect("method block").parameters {
        parameter.representation = Representation::HeapReference;
    }
    assert_eq!(forward_invariant_parameters(&mut function), 0);
    assert_eq!(parameters(&function, header).len(), 3);
}

#[test]
fn a_cycle_of_parameters_that_only_hold_each_other_is_left() {
    let mut builder = FunctionBuilder::new("g");
    let nil = builder.append(
        InstructionKind::Constant(Constant::Nil),
        Representation::UnknownTagged,
        Effects::none(),
        None,
    );
    builder.terminate(Terminator::Return(nil));
    let first = builder.create_block(&[Representation::UnknownTagged]);
    let second = builder.create_block(&[Representation::UnknownTagged]);
    builder.switch_to_block(first);
    let p = builder.parameters(first)[0];
    builder.terminate(Terminator::Branch {
        target: second,
        arguments: vec![p],
    });
    builder.switch_to_block(second);
    let q = builder.parameters(second)[0];
    builder.terminate(Terminator::Branch {
        target: first,
        arguments: vec![q],
    });
    let mut function = builder.finish();
    assert_eq!(forward_invariant_parameters(&mut function), 0);
    assert_eq!(parameters(&function, first), vec![p]);
}

#[test]
fn a_parameter_of_a_block_with_one_predecessor_is_kept() {
    let mut builder = FunctionBuilder::new("h");
    let nil = builder.append(
        InstructionKind::Constant(Constant::Nil),
        Representation::UnknownTagged,
        Effects::none(),
        None,
    );
    let next = builder.create_block(&[Representation::UnknownTagged]);
    builder.terminate(Terminator::Branch {
        target: next,
        arguments: vec![nil],
    });
    builder.switch_to_block(next);
    let copy = builder.parameters(next)[0];
    builder.terminate(Terminator::Return(copy));
    let mut function = builder.finish();
    assert_eq!(forward_invariant_parameters(&mut function), 0);
    assert_eq!(parameters(&function, next), vec![copy]);
}
