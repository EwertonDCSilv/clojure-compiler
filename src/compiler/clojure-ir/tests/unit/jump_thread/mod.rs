//! Unit tests for jump_thread.rs: edges into a block that only branches on
//! its parameter go straight to that branch's targets (#1529).

use super::*;
use crate::{
    propagate_facts, verify_function, Arity, BinaryOp, Effects, FunctionBuilder, InstructionKind,
    MethodEntry, Representation, VerifyOptions,
};

/// Effects of a checked comparison, whose slow path may allocate and throw.
const CHECKED: Effects = Effects::MAY_ALLOCATE
    .union(Effects::MAY_SAFEPOINT)
    .union(Effects::MAY_THROW);

/// Which short-circuit form the tested function builds.
#[derive(Clone, Copy)]
enum Form {
    /// `(if (or (< a b) (< c d)) a d)`.
    Or,
    /// `(if (and (< a b) (< c d)) a d)`.
    And,
    /// [`Form::Or`] whose then branch reads the join's parameter directly.
    OrReadingTheJoin,
}

/// The function of `form` over four parameters `a`, `b`, `c` and `d`.
fn short_circuit(form: Form) -> Function {
    let mut builder = FunctionBuilder::new("f");
    builder.add_entry_parameter(Representation::CallableTagged);
    let method = builder.create_method_block(Arity::fixed(4));
    builder.terminate(Terminator::ArityDispatch(vec![MethodEntry::new(
        Arity::fixed(4),
        method,
    )]));
    builder.switch_to_block(method);
    let [a, b, c, d] = builder.parameters(method)[..] else {
        unreachable!("four parameters")
    };
    let first = less(&mut builder, a, b);
    let second_block = builder.create_block(&[]);
    let join = builder.create_block(&[Representation::UnknownTagged]);
    let (then, otherwise) = (builder.create_block(&[]), builder.create_block(&[]));
    let to_join = (join, vec![first]);
    let to_second = (second_block, Vec::new());
    let ((then_target, then_arguments), (else_target, else_arguments)) = match form {
        Form::And => (to_second, to_join),
        Form::Or | Form::OrReadingTheJoin => (to_join, to_second),
    };
    builder.terminate(Terminator::CondBranch {
        condition: first,
        then_target,
        then_arguments,
        else_target,
        else_arguments,
    });
    builder.switch_to_block(second_block);
    let second = less(&mut builder, c, d);
    builder.terminate(Terminator::Branch {
        target: join,
        arguments: vec![second],
    });
    builder.switch_to_block(join);
    let truth = builder.parameters(join)[0];
    builder.terminate(Terminator::CondBranch {
        condition: truth,
        then_target: then,
        then_arguments: Vec::new(),
        else_target: otherwise,
        else_arguments: Vec::new(),
    });
    builder.switch_to_block(then);
    let returned = match form {
        Form::OrReadingTheJoin => truth,
        Form::Or | Form::And => a,
    };
    builder.terminate(Terminator::Return(returned));
    builder.switch_to_block(otherwise);
    builder.terminate(Terminator::Return(d));
    builder.finish()
}

/// Appends the checked `(< left right)`.
fn less(builder: &mut FunctionBuilder, left: ValueId, right: ValueId) -> ValueId {
    let kind = InstructionKind::Binary {
        op: BinaryOp::LessThan,
        left,
        right,
    };
    builder.append(kind, Representation::UnknownTagged, CHECKED, None)
}

/// The targets of each conditional branch of `function` on a block
/// parameter, which threading removes.
fn branches_on_parameters(function: &Function) -> usize {
    function
        .blocks
        .iter()
        .filter(|block| match block.terminator {
            Terminator::CondBranch { condition, .. } => block
                .parameters
                .iter()
                .any(|parameter| parameter.value == condition),
            _ => false,
        })
        .count()
}

/// Threads `function`, which must stay valid, also after the facts remove
/// the blocks no edge reaches; returns the threaded edges and the branches
/// on parameters left.
fn threaded(mut function: Function) -> (usize, usize) {
    let edges = thread_jumps(&mut function);
    verify_function(&function, VerifyOptions::default()).expect("valid threaded IR");
    propagate_facts(&mut function);
    verify_function(&function, VerifyOptions::default()).expect("valid IR with facts");
    (edges, branches_on_parameters(&function))
}

#[test]
fn both_edges_of_an_or_go_straight_to_its_branch() {
    assert_eq!(threaded(short_circuit(Form::Or)), (2, 0));
}

#[test]
fn both_edges_of_an_and_go_straight_to_its_branch() {
    assert_eq!(threaded(short_circuit(Form::And)), (2, 0));
}

#[test]
fn a_join_whose_parameter_is_read_after_the_branch_is_kept() {
    assert_eq!(threaded(short_circuit(Form::OrReadingTheJoin)), (0, 1));
}

#[test]
fn the_threaded_or_branches_on_the_comparisons() {
    let mut function = short_circuit(Form::Or);
    thread_jumps(&mut function);
    let second_block = &function.blocks[2];
    let Terminator::CondBranch { condition, .. } = second_block.terminator else {
        panic!("the second comparison's block branches: {second_block:?}");
    };
    assert_eq!(
        second_block.instructions.last().unwrap().result,
        Some(condition)
    );
}

#[test]
fn a_join_with_instructions_is_kept() {
    let mut function = short_circuit(Form::Or);
    let join = function
        .blocks
        .iter_mut()
        .find(|block| {
            matches!(block.terminator, Terminator::CondBranch { condition, .. }
                if block.parameters.iter().any(|parameter| parameter.value == condition))
        })
        .expect("the join");
    let truth = join.parameters[0].value;
    join.instructions.push(crate::Instruction {
        result: Some(ValueId(1000)),
        kind: InstructionKind::Copy(truth),
        representation: Some(Representation::UnknownTagged),
        effects: Effects::none(),
        span: None,
    });
    function
        .representations
        .insert(ValueId(1000), Representation::UnknownTagged);
    assert_eq!(thread_jumps(&mut function), 0);
}

/// How the tested function enters a block that tests `(< a b)` again.
#[derive(Clone, Copy, PartialEq)]
enum Entry {
    /// By the true edge of a branch on the same comparison.
    TrueEdge,
    /// By an unconditional branch.
    Unconditional,
}

/// `(< a b)` tested, then tested again in an empty block entered by `entry`,
/// which returns `a` when it holds and `b` otherwise; the first test's false
/// edge returns `c`.
fn repeated_test(entry: Entry) -> Function {
    let mut builder = FunctionBuilder::new("f");
    builder.add_entry_parameter(Representation::CallableTagged);
    let method = builder.create_method_block(Arity::fixed(3));
    builder.terminate(Terminator::ArityDispatch(vec![MethodEntry::new(
        Arity::fixed(3),
        method,
    )]));
    builder.switch_to_block(method);
    let [a, b, c] = builder.parameters(method)[..] else {
        unreachable!("three parameters")
    };
    let first = less(&mut builder, a, b);
    let again = builder.create_block(&[]);
    let returns: Vec<BlockId> = (0..3).map(|_| builder.create_block(&[])).collect();
    builder.terminate(match entry {
        Entry::TrueEdge => Terminator::CondBranch {
            condition: first,
            then_target: again,
            then_arguments: Vec::new(),
            else_target: returns[2],
            else_arguments: Vec::new(),
        },
        Entry::Unconditional => Terminator::Branch {
            target: again,
            arguments: Vec::new(),
        },
    });
    builder.switch_to_block(again);
    builder.terminate(Terminator::CondBranch {
        condition: first,
        then_target: returns[0],
        then_arguments: Vec::new(),
        else_target: returns[1],
        else_arguments: Vec::new(),
    });
    for (block, value) in returns.into_iter().zip([a, b, c]) {
        builder.switch_to_block(block);
        builder.terminate(Terminator::Return(value));
    }
    builder.finish()
}

#[test]
fn a_repeated_test_goes_straight_to_its_known_target() {
    let mut function = repeated_test(Entry::TrueEdge);
    assert_eq!(thread_jumps(&mut function), 1);
    verify_function(&function, VerifyOptions::default()).expect("valid threaded IR");
    let Terminator::CondBranch { then_target, .. } = function.blocks[1].terminator else {
        panic!("the method block branches: {:?}", function.blocks[1]);
    };
    let returned = &function.block(then_target).expect("target").terminator;
    let a = function.blocks[1].parameters[0].value;
    assert_eq!(*returned, Terminator::Return(a));
}

/// Only an edge whose truth is known threads into a test of an outer value.
#[test]
fn an_unconditional_branch_into_a_repeated_test_is_kept() {
    let mut function = repeated_test(Entry::Unconditional);
    assert_eq!(thread_jumps(&mut function), 0);
}
