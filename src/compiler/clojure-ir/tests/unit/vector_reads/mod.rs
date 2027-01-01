//! Unit tests for vector_reads.rs: marking and verifying the index reads of
//! proven vectors (#1532).

use super::*;
use crate::{
    analyze, verify_facts, Arity, Constant, Effects, FunctionBuilder, MethodEntry, Representation,
    Terminator, TypeTestKind,
};

/// Effects of a checked operation, whose slow path may allocate and throw.
const CHECKED: Effects = Effects::MAY_ALLOCATE
    .union(Effects::MAY_SAFEPOINT)
    .union(Effects::MAY_THROW);

/// The index of the read.
#[derive(Clone, Copy)]
enum Index {
    /// The fixnum constant 2.
    Constant,
    /// The parameter `i`, any value.
    Parameter,
}

/// `(fn [v i] (if (vector? v) (nth v index) nil))` whose read is the index
/// read of a proven vector, marked `proven_index`; with `tested`, the read is
/// on the true edge of the vector test, otherwise before it.
fn reading(index: Index, proven_index: bool, tested: bool) -> Function {
    let mut builder = FunctionBuilder::new("f");
    builder.add_entry_parameter(Representation::CallableTagged);
    let method = builder.create_method_block(Arity::fixed(2));
    builder.terminate(Terminator::ArityDispatch(vec![MethodEntry::new(
        Arity::fixed(2),
        method,
    )]));
    builder.switch_to_block(method);
    let (v, i) = (builder.parameters(method)[0], builder.parameters(method)[1]);
    let index = match index {
        Index::Constant => builder.append(
            InstructionKind::Constant(Constant::Fixnum(2)),
            Representation::FixnumTagged,
            Effects::none(),
            None,
        ),
        Index::Parameter => i,
    };
    let (vector, other) = (builder.create_block(&[]), builder.create_block(&[]));
    let read = |builder: &mut FunctionBuilder| {
        builder.append(
            InstructionKind::InlineCall {
                op: InlineOp::VectorNth { proven_index },
                arguments: vec![v, index],
            },
            Representation::UnknownTagged,
            CHECKED,
            None,
        )
    };
    let early = (!tested).then(|| read(&mut builder));
    let test = builder.append(
        InstructionKind::TypeTest {
            kind: TypeTestKind::PersistentVector,
            value: v,
        },
        Representation::BooleanImmediate,
        Effects::none(),
        None,
    );
    builder.terminate(Terminator::CondBranch {
        condition: test,
        then_target: vector,
        then_arguments: Vec::new(),
        else_target: other,
        else_arguments: Vec::new(),
    });
    builder.switch_to_block(vector);
    let late = early.unwrap_or_else(|| read(&mut builder));
    builder.terminate(Terminator::Return(late));
    builder.switch_to_block(other);
    let nil = builder.append(
        InstructionKind::Constant(Constant::Nil),
        Representation::NilImmediate,
        Effects::none(),
        None,
    );
    builder.terminate(Terminator::Return(nil));
    builder.finish()
}

/// The ops of the index reads of `function`.
fn reads(function: &Function) -> Vec<InlineOp> {
    function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .filter_map(|instruction| match &instruction.kind {
            InstructionKind::InlineCall { op, .. } => Some(*op),
            _ => None,
        })
        .collect()
}

/// `(proven, ops)` after [`prove_indices`] on `function`.
fn proved(mut function: Function) -> (usize, Vec<InlineOp>) {
    let facts = analyze(&function);
    let proven = prove_indices(&mut function, &facts);
    verify_facts(&function).expect("justified reads");
    (proven, reads(&function))
}

#[test]
fn a_constant_index_of_a_proven_vector_is_marked() {
    let (proven, ops) = proved(reading(Index::Constant, false, true));
    assert_eq!(proven, 1);
    assert_eq!(ops, vec![InlineOp::VectorNth { proven_index: true }]);
}

#[test]
fn an_index_that_may_not_be_a_fixnum_is_not_marked() {
    let (proven, ops) = proved(reading(Index::Parameter, false, true));
    assert_eq!(proven, 0);
    assert_eq!(
        ops,
        vec![InlineOp::VectorNth {
            proven_index: false
        }]
    );
}

#[test]
fn a_read_of_a_value_not_proven_a_vector_is_rejected() {
    let error = verify_facts(&reading(Index::Constant, false, false)).unwrap_err();
    assert!(error.to_string().contains("lê vetor"), "{error}");
}

#[test]
fn a_marked_index_without_a_fixnum_fact_is_rejected() {
    let error = verify_facts(&reading(Index::Parameter, true, true)).unwrap_err();
    assert!(error.to_string().contains("lê vetor"), "{error}");
}
