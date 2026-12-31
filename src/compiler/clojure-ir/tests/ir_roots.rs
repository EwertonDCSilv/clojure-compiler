//! Contract of root stores (#498, D40; #510, D60): root planning stores each
//! rooted value before the safepoints that need it, and the strict verifier
//! proves on every path that each slot holds its value at every safepoint the
//! value is live across. Since #1457, planning also clears a slot before a
//! safepoint where its value is dead, and the verifier proves that no
//! safepoint sees a slot that retains a dead value.

use clojure_ir::{
    plan_roots, print_module, verify_function, BinaryOp, Constant, Effects, Function,
    FunctionBuilder, InstructionKind, Module, Representation, Terminator, TypeTestKind, ValueId,
    VerifyOptions,
};

/// Effects of an allocating runtime call.
const ALLOC: Effects = Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT);

/// Options that require a complete, proven root plan.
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

/// Appends a boolean constant.
fn boolean(builder: &mut FunctionBuilder) -> ValueId {
    builder.append(
        InstructionKind::Constant(Constant::Boolean(true)),
        Representation::BooleanImmediate,
        Effects::none(),
        None,
    )
}

/// `v0 = alloc(); v1 = alloc(); return alloc(v0, v1)`: v0 is live across the
/// second allocation, and both are operands of the third.
fn straight_line() -> Function {
    let mut builder = FunctionBuilder::new("straight");
    let first = alloc(&mut builder, Vec::new());
    let second = alloc(&mut builder, Vec::new());
    let both = alloc(&mut builder, vec![first, second]);
    builder.terminate(Terminator::Return(both));
    builder.finish()
}

/// The verifier error of `function` under [`STRICT`].
fn strict_error(function: &Function) -> String {
    verify_function(function, STRICT).unwrap_err().to_string()
}

/// The printed form of `function`.
fn print(function: &Function) -> String {
    print_module(&Module {
        functions: vec![function.clone()],
        ..Module::default()
    })
}

/// Index of every `root.store` instruction of block `block`.
fn stores(function: &Function, block: usize) -> Vec<usize> {
    function.blocks[block]
        .instructions
        .iter()
        .enumerate()
        .filter(|(_, instruction)| matches!(instruction.kind, InstructionKind::RootStore { .. }))
        .map(|(index, _)| index)
        .collect()
}

#[test]
fn a_complete_slot_map_without_stores_is_rejected() {
    let mut function = straight_line();
    function.root_slots.insert(ValueId(0), 0);
    function.root_slots.insert(ValueId(1), 1);
    assert_eq!(
        strict_error(&function),
        "v0 sem root inicializado no safepoint b0 i1"
    );
}

#[test]
fn planning_stores_each_value_before_its_first_safepoint() {
    let mut function = straight_line();
    plan_roots(&mut function);
    verify_function(&function, STRICT).unwrap();
    // v2 exists only after its own safepoint, so it needs no root.
    let expected = "\
fn straight {
  b0():
    v0:heap = call cljn_alloc() effects=0x0c
    root.store r0, v0 effects=0x02
    v1:heap = call cljn_alloc() effects=0x0c
    root.store r1, v1 effects=0x02
    v2:heap = call cljn_alloc(v0, v1) effects=0x0c
    return v2
  roots v0=r0 v1=r1
}
";
    assert_eq!(print(&function), expected);
}

#[test]
fn planning_twice_keeps_one_store_per_value() {
    let mut function = straight_line();
    plan_roots(&mut function);
    let once = function.clone();
    plan_roots(&mut function);
    assert_eq!(function, once);
}

#[test]
fn a_store_of_another_value_is_rejected() {
    let mut function = straight_line();
    plan_roots(&mut function);
    function.blocks[0].instructions[3].kind = InstructionKind::RootStore {
        value: ValueId(0),
        slot: 1,
    };
    assert_eq!(
        strict_error(&function),
        "root.store r1 recebe v0, mas o slot de v0 é r0"
    );
}

#[test]
fn a_store_of_a_value_without_a_slot_is_rejected() {
    let mut builder = FunctionBuilder::new("unplanned");
    let value = alloc(&mut builder, Vec::new());
    builder.append_effect(
        InstructionKind::RootStore { value, slot: 0 },
        Effects::WRITES_STATE,
        None,
    );
    builder.terminate(Terminator::Return(value));
    assert_eq!(
        strict_error(&builder.finish()),
        "root.store r0 recebe v0, que não tem root slot"
    );
}

/// `v0 = alloc()`, then a branch whose `then` side holds the only store of v0,
/// and a join that allocates while v0 is still live.
fn store_on_one_branch() -> Function {
    let mut builder = FunctionBuilder::new("branches");
    let value = alloc(&mut builder, Vec::new());
    let condition = boolean(&mut builder);
    let then_block = builder.create_block(&[]);
    let else_block = builder.create_block(&[]);
    let join = builder.create_block(&[]);
    builder.terminate(Terminator::CondBranch {
        condition,
        then_target: then_block,
        then_arguments: Vec::new(),
        else_target: else_block,
        else_arguments: Vec::new(),
    });
    builder.switch_to_block(then_block);
    builder.append_effect(
        InstructionKind::RootStore { value, slot: 0 },
        Effects::WRITES_STATE,
        None,
    );
    builder.terminate(Terminator::Branch {
        target: join,
        arguments: Vec::new(),
    });
    builder.switch_to_block(else_block);
    builder.terminate(Terminator::Branch {
        target: join,
        arguments: Vec::new(),
    });
    builder.switch_to_block(join);
    let result = alloc(&mut builder, vec![value]);
    builder.terminate(Terminator::Return(result));
    let mut function = builder.finish();
    function.root_slots.insert(value, 0);
    function
}

#[test]
fn a_store_on_only_one_branch_is_rejected() {
    assert_eq!(
        strict_error(&store_on_one_branch()),
        "v0 sem root inicializado no safepoint b3 i0"
    );
}

#[test]
fn a_store_dominating_the_join_is_accepted() {
    let mut function = store_on_one_branch();
    let store = function.blocks[1].instructions.remove(0);
    function.blocks[0].instructions.insert(1, store);
    assert_eq!(stores(&function, 0), vec![1]);
    verify_function(&function, STRICT).unwrap();
}

#[test]
fn planning_sinks_a_store_to_the_only_safepoint_that_needs_it() {
    let mut function = store_on_one_branch();
    function.blocks[1].instructions.clear();
    plan_roots(&mut function);
    // v0 crosses only the join's allocation: neither branch stores it.
    assert_eq!(stores(&function, 0), Vec::<usize>::new());
    assert_eq!(stores(&function, 3), vec![0]);
    verify_function(&function, STRICT).unwrap();
}

/// `b1(p)` is a loop header: it allocates from `p`, then either loops with the
/// new value or exits with `p`, so `p` is live across the allocation.
fn loop_carried() -> Function {
    let mut builder = FunctionBuilder::new("loop");
    let initial = alloc(&mut builder, Vec::new());
    let header = builder.create_block(&[Representation::HeapReference]);
    let exit = builder.create_block(&[Representation::HeapReference]);
    builder.terminate(Terminator::Branch {
        target: header,
        arguments: vec![initial],
    });
    builder.switch_to_block(header);
    let carried = builder.parameters(header)[0];
    let next = alloc(&mut builder, vec![carried]);
    let condition = boolean(&mut builder);
    builder.terminate(Terminator::CondBranch {
        condition,
        then_target: header,
        then_arguments: vec![next],
        else_target: exit,
        else_arguments: vec![carried],
    });
    builder.switch_to_block(exit);
    let result = builder.parameters(exit)[0];
    builder.terminate(Terminator::Return(result));
    builder.finish()
}

#[test]
fn a_loop_carried_heap_value_is_stored_at_the_header() {
    let mut function = loop_carried();
    plan_roots(&mut function);
    verify_function(&function, STRICT).unwrap();
    assert_eq!(
        function.root_slots.keys().copied().collect::<Vec<_>>(),
        [ValueId(1)]
    );
    assert_eq!(stores(&function, 1), vec![0]);

    function.blocks[1].instructions.remove(0);
    assert_eq!(
        strict_error(&function),
        "v1 sem root inicializado no safepoint b1 i0"
    );
}

/// `v0` is an operand of the second allocation and dead after it, then a
/// checked addition follows, whose only safepoint is its slow path; with
/// `tail`, a third allocation of the sum follows it in the same block.
fn dies_before_allocations(tail: bool) -> Function {
    let mut builder = FunctionBuilder::new("dies");
    let first = alloc(&mut builder, Vec::new());
    alloc(&mut builder, vec![first]);
    let one = builder.append(
        InstructionKind::Constant(Constant::Fixnum(1)),
        Representation::FixnumTagged,
        Effects::none(),
        None,
    );
    let sum = builder.append(
        InstructionKind::Binary {
            op: BinaryOp::Add,
            left: one,
            right: one,
        },
        Representation::UnknownTagged,
        Effects::MAY_ALLOCATE
            .union(Effects::MAY_SAFEPOINT)
            .union(Effects::MAY_THROW),
        None,
    );
    let last = if tail {
        alloc(&mut builder, vec![sum])
    } else {
        sum
    };
    builder.terminate(Terminator::Return(last));
    builder.finish()
}

/// A dead slot is cleared before the next safepoint. At a checked operation
/// that is the last safepoint of its block, the clear is on the slow path
/// only; with a later safepoint in the block, it is one full clear there,
/// which the later safepoints need not repeat (#1465). The sum, whose life
/// starts after that of `v0`, then shares its slot.
#[test]
fn planning_clears_a_slot_before_safepoints_where_its_value_is_dead() {
    let mut function = straight_line();
    plan_roots(&mut function);
    assert!(
        !print(&function).contains("root.clear"),
        "{}",
        print(&function)
    );
    let mut slow = dies_before_allocations(false);
    plan_roots(&mut slow);
    verify_function(&slow, STRICT).unwrap();
    let expected = "\
fn dies {
  b0():
    v0:heap = call cljn_alloc() effects=0x0c
    root.store r0, v0 effects=0x02
    v1:heap = call cljn_alloc(v0) effects=0x0c
    v2:fixnum = const.fixnum 1
    root.clear.slow r0 effects=0x02
    v3:tagged = add.checked v2, v2 effects=0x1c
    return v3
  roots v0=r0
}
";
    assert_eq!(print(&slow), expected);
    let mut promoted = dies_before_allocations(true);
    plan_roots(&mut promoted);
    verify_function(&promoted, STRICT).unwrap();
    let expected = "\
fn dies {
  b0():
    v0:heap = call cljn_alloc() effects=0x0c
    root.store r0, v0 effects=0x02
    v1:heap = call cljn_alloc(v0) effects=0x0c
    v2:fixnum = const.fixnum 1
    root.clear r0 effects=0x02
    v3:tagged = add.checked v2, v2 effects=0x1c
    root.store r0, v3 effects=0x02
    v4:heap = call cljn_alloc(v3) effects=0x0c
    return v4
  roots v0=r0 v3=r0
}
";
    assert_eq!(print(&promoted), expected);
}

#[test]
fn a_slot_that_retains_a_dead_value_is_rejected() {
    let mut function = dies_before_allocations(true);
    plan_roots(&mut function);
    function.blocks[0]
        .instructions
        .retain(|instruction| !matches!(instruction.kind, InstructionKind::RootClear { .. }));
    assert_eq!(
        strict_error(&function),
        "r0 retém v0, morto no safepoint b0 i4"
    );
    let mut slow = dies_before_allocations(false);
    plan_roots(&mut slow);
    slow.blocks[0].instructions.retain(|instruction| {
        !matches!(instruction.kind, InstructionKind::SlowPathRootClear { .. })
    });
    assert_eq!(strict_error(&slow), "r0 retém v0, morto no safepoint b0 i4");
}

/// `v0` dies at the second allocation, whose result `v1` then crosses the
/// checked addition of itself. `v1` shares the slot of `v0` (#1465), and its
/// slow-path store there replaces the clear that `v0` would need: the slow
/// path that runs the store sees the slot hold `v1`.
#[test]
fn a_store_into_a_shared_slot_replaces_the_clear_of_its_dead_value() {
    let mut builder = FunctionBuilder::new("reuse");
    let first = alloc(&mut builder, Vec::new());
    let second = alloc(&mut builder, vec![first]);
    let sum = builder.append(
        InstructionKind::Binary {
            op: BinaryOp::Add,
            left: second,
            right: second,
        },
        Representation::UnknownTagged,
        ALLOC.union(Effects::MAY_THROW),
        None,
    );
    builder.terminate(Terminator::Return(sum));
    let mut function = builder.finish();
    plan_roots(&mut function);
    verify_function(&function, STRICT).unwrap();
    let expected = "\
fn reuse {
  b0():
    v0:heap = call cljn_alloc() effects=0x0c
    root.store r0, v0 effects=0x02
    v1:heap = call cljn_alloc(v0) effects=0x0c
    root.store.slow r0, v1 effects=0x02
    v2:tagged = add.checked v1, v1 effects=0x1c
    return v2
  roots v0=r0 v1=r0
}
";
    assert_eq!(print(&function), expected);
}

/// `count` heap values live across each other's allocations, then a chain of
/// cold checked additions, before the k-th of which the k-th value dies at a
/// pure use: the shape of `(+ (count x0) … (count xn))` (#1467).
fn dying_one_by_one(count: usize) -> Function {
    let mut builder = FunctionBuilder::new("chain");
    let values: Vec<ValueId> = (0..count)
        .map(|_| alloc(&mut builder, Vec::new()))
        .collect();
    let mut sum = builder.append(
        InstructionKind::Constant(Constant::Fixnum(0)),
        Representation::FixnumTagged,
        Effects::none(),
        None,
    );
    for value in values {
        builder.append(
            InstructionKind::TypeTest {
                kind: TypeTestKind::PersistentVector,
                value,
            },
            Representation::BooleanImmediate,
            Effects::none(),
            None,
        );
        sum = builder.append(
            InstructionKind::Binary {
                op: BinaryOp::Add,
                left: sum,
                right: sum,
            },
            Representation::UnknownTagged,
            Effects::MAY_ALLOCATE
                .union(Effects::MAY_SAFEPOINT)
                .union(Effects::MAY_THROW),
            None,
        );
    }
    builder.terminate(Terminator::Return(sum));
    builder.finish()
}

/// The number of root clears of `function`, full or on a slow path.
fn clear_count(function: &Function) -> usize {
    function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .filter(|instruction| {
            matches!(
                instruction.kind,
                InstructionKind::RootClear { .. } | InstructionKind::SlowPathRootClear { .. }
            )
        })
        .count()
}

/// Each slow path clears the slots dead at its safepoint, but a slow-path
/// clear leaves the slot as the fast path does, so the slow paths after it
/// would repeat it: O(values × safepoints) clears (#1467). Once a slow path
/// would repeat several clears, they become full clears there, so the count
/// grows linearly with the values.
#[test]
fn values_dying_one_by_one_before_cold_slow_paths_get_linear_clears() {
    for count in [16, 64] {
        let mut function = dying_one_by_one(count);
        plan_roots(&mut function);
        verify_function(&function, STRICT).unwrap();
        let clears = clear_count(&function);
        assert!(clears <= 6 * count, "{count} valores: {clears} clears");
    }
}

/// `(apply f s)` where `s` dies at the call: the generated code passes `s` to
/// `cljn_spread_args`, which needs no root for it, and pushes its items as
/// the arguments, so a root slot would keep the whole realized seq alive for
/// the call (#1469). The callee, pushed for the call, needs no slot either.
#[test]
fn the_sequence_of_an_apply_that_dies_there_gets_no_root_slot() {
    let mut builder = FunctionBuilder::new("spread");
    let callee = alloc(&mut builder, Vec::new());
    let sequence = alloc(&mut builder, vec![callee]);
    let result = builder.append(
        InstructionKind::Apply {
            callee,
            fixed: Vec::new(),
            sequence,
        },
        Representation::UnknownTagged,
        ALLOC
            .union(Effects::MAY_THROW)
            .union(Effects::READS_STATE)
            .union(Effects::WRITES_STATE)
            .union(Effects::MAY_PERFORM_IO),
        None,
    );
    builder.terminate(Terminator::Return(result));
    let mut function = builder.finish();
    plan_roots(&mut function);
    verify_function(&function, STRICT).unwrap();
    let stored = function.blocks.iter().flat_map(|block| &block.instructions).any(
        |instruction| matches!(instruction.kind, InstructionKind::RootStore { value, .. } if value == sequence),
    );
    assert!(!stored, "{}", print(&function));
}
