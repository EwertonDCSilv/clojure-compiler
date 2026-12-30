//! Unit tests for root_placement.rs: the arguments the caller roots, the
//! slow-path stores of checked operations, and stores outside a loop.

use super::*;
use crate::{
    plan_roots, verify_function, Arity, BinaryOp, FunctionBuilder, FunctionId, MethodEntry,
    Representation, VerifyOptions,
};

/// Effects of an allocating runtime call.
const ALLOC: Effects = Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT);

/// Effects of a checked operation, whose slow path may allocate and throw.
const CHECKED: Effects = ALLOC.union(Effects::MAY_THROW);

const STRICT: VerifyOptions = VerifyOptions {
    require_root_plan: true,
};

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

/// A tagged function of one method of `arity`, whose body `body` writes from
/// the method block with its parameters.
fn generic(arity: Arity, body: impl FnOnce(&mut FunctionBuilder, Vec<ValueId>)) -> Function {
    let mut builder = FunctionBuilder::new("f");
    builder.add_entry_parameter(Representation::CallableTagged);
    let method = builder.create_method_block(arity);
    builder.terminate(Terminator::ArityDispatch(vec![MethodEntry::new(
        arity, method,
    )]));
    builder.switch_to_block(method);
    let parameters = builder.parameters(method);
    body(&mut builder, parameters);
    builder.finish()
}

/// The root stores of block `block`, as `(slow, value)`.
fn stores(function: &Function, block: usize) -> Vec<(bool, ValueId)> {
    function.blocks[block]
        .instructions
        .iter()
        .filter_map(|instruction| match instruction.kind {
            InstructionKind::RootStore { value, .. } => Some((false, value)),
            InstructionKind::SlowPathRootStore { value, .. } => Some((true, value)),
            _ => None,
        })
        .collect()
}

/// The fixed arguments, a block parameter that receives only them, and a copy
/// of one are rooted by the caller; `self` and a loop parameter that also
/// receives a new value are not.
#[test]
fn argv_arguments_and_values_that_only_hold_them_are_rooted_by_the_caller() {
    let mut loop_parameter = ValueId(0);
    let mut body_parameters = Vec::new();
    let mut copy = ValueId(0);
    let function = generic(Arity::fixed(2), |builder, parameters| {
        let body = builder.create_block(&[Representation::UnknownTagged; 2]);
        builder.terminate(Terminator::Branch {
            target: body,
            arguments: parameters.clone(),
        });
        builder.switch_to_block(body);
        body_parameters = builder.parameters(body);
        copy = builder.append(
            InstructionKind::Copy(body_parameters[0]),
            Representation::UnknownTagged,
            Effects::none(),
            None,
        );
        let header = builder.create_block(&[Representation::UnknownTagged]);
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![copy],
        });
        builder.switch_to_block(header);
        loop_parameter = builder.parameters(header)[0];
        let next = alloc(builder, vec![loop_parameter]);
        builder.terminate(Terminator::CondBranch {
            condition: body_parameters[1],
            then_target: header,
            then_arguments: vec![next],
            else_target: header,
            else_arguments: vec![body_parameters[1]],
        });
    });
    let rooted = argv_rooted(&function);
    let method = function.blocks[1].parameters.iter().map(|p| p.value);
    let expected: BTreeSet<ValueId> = method.chain(body_parameters).chain([copy]).collect();
    assert_eq!(rooted, expected);
    assert!(!rooted.contains(&loop_parameter) && !rooted.contains(&ValueId(0)));
}

/// A variadic method's rest list and every value of a private entry are not
/// rooted by the caller.
#[test]
fn a_rest_list_and_private_entry_values_are_not_rooted_by_the_caller() {
    let variadic = Arity {
        fixed: 1,
        variadic: true,
    };
    let mut function = generic(variadic, |builder, parameters| {
        builder.terminate(Terminator::Return(parameters[1]));
    });
    let fixed = function.blocks[1].parameters[0].value;
    assert_eq!(argv_rooted(&function), BTreeSet::from([fixed]));
    function.abi = FunctionAbi::Private { of: FunctionId(0) };
    assert!(argv_rooted(&function).is_empty());
}

/// `w` crosses only a checked addition: its one store is a slow-path store
/// right before it. When an allocation after it in the block needs `w` too,
/// the store is promoted to one full store, which both safepoints share.
#[test]
fn a_value_crossing_a_checked_operation_is_stored_on_its_slow_path_only() {
    let function = |then_allocate: bool| {
        generic(Arity::fixed(1), |builder, parameters| {
            let w = alloc(builder, Vec::new());
            let sum = checked_add(builder, parameters[0], parameters[0]);
            let result = if then_allocate {
                alloc(builder, vec![w, sum])
            } else {
                w
            };
            builder.terminate(Terminator::Return(result));
        })
    };
    let w = ValueId(2);
    let mut only = function(false);
    plan_roots(&mut only);
    verify_function(&only, STRICT).unwrap();
    assert_eq!(stores(&only, 1), vec![(true, w)]);

    let mut then = function(true);
    plan_roots(&mut then);
    verify_function(&then, STRICT).unwrap();
    // The tagged sum is an operand of the allocation, so it is stored too.
    let sum = ValueId(3);
    assert_eq!(stores(&then, 1), vec![(false, w), (false, sum)]);
}

/// A value defined before a loop and needed by an allocation inside it is
/// stored once, after its definition, not in the loop.
#[test]
fn a_value_needed_inside_a_loop_is_stored_before_it() {
    let mut function = generic(Arity::fixed(1), |builder, parameters| {
        let w = alloc(builder, Vec::new());
        let header = builder.create_block(&[]);
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: Vec::new(),
        });
        builder.switch_to_block(header);
        alloc(builder, vec![w]);
        let exit = builder.create_block(&[]);
        builder.terminate(Terminator::CondBranch {
            condition: parameters[0],
            then_target: header,
            then_arguments: Vec::new(),
            else_target: exit,
            else_arguments: Vec::new(),
        });
        builder.switch_to_block(exit);
        builder.terminate(Terminator::Return(w));
    });
    plan_roots(&mut function);
    verify_function(&function, STRICT).unwrap();
    assert_eq!(stores(&function, 1), vec![(false, ValueId(2))]);
    assert_eq!(stores(&function, 2), Vec::new());
}

/// The prover does not count a slow-path store at a later safepoint, and
/// rejects one that no checked operation follows.
#[test]
fn slow_path_stores_count_only_at_their_checked_operation() {
    let mut function = generic(Arity::fixed(1), |builder, parameters| {
        let w = alloc(builder, Vec::new());
        let sum = checked_add(builder, parameters[0], parameters[0]);
        let result = alloc(builder, vec![w, sum]);
        builder.terminate(Terminator::Return(result));
    });
    plan_roots(&mut function);
    verify_function(&function, STRICT).unwrap();
    // The promoted store of `w` is the first instruction after its definition.
    // INVARIANT: the planner stores `w`, live across both safepoints, at i1.
    let InstructionKind::RootStore { value, slot } = function.blocks[1].instructions[1].kind else {
        panic!("full store of w at b1 i1")
    };
    let mut later = function.clone();
    later.blocks[1].instructions[1].kind = InstructionKind::SlowPathRootStore { value, slot };
    let error = verify_function(&later, STRICT).unwrap_err().to_string();
    assert!(
        error.starts_with("v2 sem root inicializado no safepoint b1 i"),
        "{error}"
    );
    let mut stray = later;
    let slow = stray.blocks[1].instructions.remove(1);
    stray.blocks[1].instructions.insert(2, slow);
    let error = verify_function(&stray, STRICT).unwrap_err().to_string();
    assert!(error.contains("sem operação checked em seguida"), "{error}");
}

/// A static call's entry may release `argv` only when no argument the caller
/// roots is live at a safepoint (#1510).
#[test]
fn argv_is_released_only_when_no_caller_rooted_argument_crosses_a_safepoint() {
    let function = |return_argument: bool| {
        generic(Arity::fixed(1), |builder, parameters| {
            let fresh = alloc(builder, Vec::new());
            let result = if return_argument {
                parameters[0]
            } else {
                fresh
            };
            builder.terminate(Terminator::Return(result));
        })
    };
    let mut unused = function(false);
    plan_roots(&mut unused);
    assert!(unused.releases_argv);

    let mut crossing = function(true);
    plan_roots(&mut crossing);
    assert!(!crossing.releases_argv);
}
