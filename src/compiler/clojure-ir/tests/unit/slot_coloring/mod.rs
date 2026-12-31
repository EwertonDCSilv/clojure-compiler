//! Unit tests for slot_coloring.rs: interference and branch hints.

use super::*;
use crate::{
    compute_liveness, Arity, BinaryOp, Effects, FunctionBuilder, InstructionKind, MethodEntry,
    Representation, Terminator,
};

/// Effects of an allocating runtime call.
const ALLOC: Effects = Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT);

/// Appends an allocating runtime call of `arguments`.
fn alloc(builder: &mut FunctionBuilder, arguments: Vec<ValueId>) -> ValueId {
    builder.append(
        InstructionKind::RuntimeCall {
            symbol: "cljn_alloc".into(),
            arguments,
        },
        Representation::HeapReference,
        ALLOC,
        None,
    )
}

/// A tagged function of one fixed parameter, whose body `body` writes from
/// the method block with that parameter.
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

/// The slots that `color_slots` gives `values` of `function`, in order.
fn colored(function: &Function, values: &[ValueId]) -> Vec<u32> {
    let set: BTreeSet<ValueId> = values.iter().copied().collect();
    let slots = color_slots(function, &compute_liveness(function), &set);
    values.iter().map(|value| slots[value]).collect()
}

/// `a` dies at the allocation that uses it, before `b` exists: they share a
/// slot. `c` and `d` are both live at the allocation of `d`: they do not.
#[test]
fn values_with_disjoint_lives_share_a_slot_and_others_do_not() {
    let mut values = Vec::new();
    let function = generic(|builder, _| {
        let a = alloc(builder, Vec::new());
        alloc(builder, vec![a]);
        let b = alloc(builder, Vec::new());
        alloc(builder, vec![b]);
        let c = alloc(builder, Vec::new());
        let d = alloc(builder, Vec::new());
        let last = alloc(builder, vec![c, d]);
        values = vec![a, b, c, d];
        builder.terminate(Terminator::Return(last));
    });
    assert_eq!(colored(&function, &values), vec![0, 0, 0, 1]);
}

/// In a loop whose header receives `(w, p)`, `w` takes slot 0 and `p` slot 1.
/// The sum `q` of both, passed back as `p`, is free to take either; it takes
/// the slot of `p`, the parameter it is passed to.
#[test]
fn a_value_passed_to_a_parameter_prefers_its_slot() {
    let mut values = Vec::new();
    let function = generic(|builder, n| {
        let initial = alloc(builder, Vec::new());
        let header = builder.create_block(&[Representation::UnknownTagged; 2]);
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![n, initial],
        });
        builder.switch_to_block(header);
        let parameters = builder.parameters(header);
        let (w, p) = (parameters[0], parameters[1]);
        let q = builder.append(
            InstructionKind::Binary {
                op: BinaryOp::Add,
                left: p,
                right: w,
            },
            Representation::UnknownTagged,
            ALLOC.union(Effects::MAY_THROW),
            None,
        );
        builder.terminate(Terminator::CondBranch {
            condition: n,
            then_target: header,
            then_arguments: vec![n, q],
            else_target: header,
            else_arguments: vec![q, n],
        });
        values = vec![w, p, q];
    });
    assert_eq!(colored(&function, &values), vec![0, 1, 1]);
}
