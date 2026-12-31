//! Contract of exceptional control flow and runtime effects (#497): `Invoke`
//! with normal and unwind edges, `try` regions whose landing restores the saved
//! dynamic state, region boundaries, root liveness across an invoke, and the
//! injected runtime-effect table.

use clojure_ir::{
    plan_roots, print_module, run_safe_pipeline, verify_function, verify_runtime_calls, BlockId,
    Effects, Function, FunctionBuilder, GlobalId, InstructionKind, Invoke, Module, Region,
    RegionId, Representation, RuntimeDescriptor, RuntimeTable, Terminator, ValueId, VerifyOptions,
};
use std::collections::BTreeMap;

/// Effects of a call that may run arbitrary code.
fn call_effects() -> Effects {
    Effects::READS_STATE
        .union(Effects::WRITES_STATE)
        .union(Effects::MAY_ALLOCATE)
        .union(Effects::MAY_SAFEPOINT)
        .union(Effects::MAY_THROW)
        .union(Effects::MAY_PERFORM_IO)
}

/// An invoke of `call` that continues at `normal` or unwinds to `unwind`.
fn invoke(call: InstructionKind, normal: BlockId, unwind: BlockId) -> Terminator {
    Terminator::Invoke(Box::new(Invoke {
        call,
        representation: Representation::UnknownTagged,
        effects: call_effects(),
        span: None,
        normal,
        normal_arguments: Vec::new(),
        unwind,
        unwind_arguments: Vec::new(),
    }))
}

/// `(try (f) (catch Throwable e e))`, with `f` read from global g0 and a
/// heap value `kept` used only by the handler:
///
/// ```text
/// b0: v0 = state.save r0; v1 = global.read g0; v2 = global.read g0; br b1
/// b1 in r0: invoke call.value v1() -> b2 | unwind b3
/// b2(v3) in r0: br b4(v3)
/// b3(v4) landing of r0: state.restore r0, v0; call.value v2(v4) ...; br b4(v4)
/// b4(v5): return v5
/// ```
fn try_catch() -> Function {
    let mut builder = FunctionBuilder::new("main");
    let state = builder.append(
        InstructionKind::SaveState(RegionId(0)),
        Representation::State,
        Effects::READS_STATE,
        None,
    );
    let callee = builder.append(
        InstructionKind::GlobalRead(GlobalId(0)),
        Representation::UnknownTagged,
        Effects::READS_STATE,
        None,
    );
    let kept = builder.append(
        InstructionKind::GlobalRead(GlobalId(0)),
        Representation::UnknownTagged,
        Effects::READS_STATE,
        None,
    );
    let body = builder.create_block(&[]);
    let normal = builder.create_block(&[Representation::UnknownTagged]);
    let landing = builder.create_block(&[Representation::UnknownTagged]);
    let join = builder.create_block(&[Representation::UnknownTagged]);
    let region = builder.add_region(Region {
        parent: None,
        landing,
        state,
    });
    builder.set_block_region(body, Some(region));
    builder.set_block_region(normal, Some(region));
    builder.terminate(Terminator::Branch {
        target: body,
        arguments: Vec::new(),
    });

    builder.switch_to_block(body);
    builder.terminate(invoke(
        InstructionKind::CallValue {
            callee,
            arguments: Vec::new(),
        },
        normal,
        landing,
    ));

    builder.switch_to_block(normal);
    let result = builder.parameters(normal)[0];
    builder.terminate(Terminator::Branch {
        target: join,
        arguments: vec![result],
    });

    builder.switch_to_block(landing);
    let thrown = builder.parameters(landing)[0];
    builder.append_effect(
        InstructionKind::RestoreState { region, state },
        Effects::WRITES_STATE,
        None,
    );
    builder.append(
        InstructionKind::CallValue {
            callee: kept,
            arguments: vec![thrown],
        },
        Representation::UnknownTagged,
        call_effects(),
        None,
    );
    builder.terminate(Terminator::Branch {
        target: join,
        arguments: vec![thrown],
    });

    builder.switch_to_block(join);
    let value = builder.parameters(join)[0];
    builder.terminate(Terminator::Return(value));
    builder.finish()
}

/// The verifier message for `function`, which must be rejected.
fn rejection(function: &Function) -> String {
    verify_function(function, VerifyOptions::default())
        .expect_err("function must be rejected")
        .to_string()
}

#[test]
fn try_catch_with_invoke_verifies_and_prints() {
    let function = try_catch();
    verify_function(&function, VerifyOptions::default()).unwrap();
    let expected = "\
fn main {
  b0():
    v0:state = state.save r0 effects=0x01
    v1:tagged = global.read g0 effects=0x01
    v2:tagged = global.read g0 effects=0x01
    br b1()
  b1() in r0:
    invoke:tagged call.value v1() effects=0x3f -> b2() unwind b3()
  b2(v3:tagged) in r0:
    br b4(v3)
  b3(v4:tagged):
    state.restore r0, v0 effects=0x02
    v6:tagged = call.value v2(v4) effects=0x3f
    br b4(v4)
  b4(v5:tagged):
    return v5
  regions r0(landing=b3, state=v0)
}
";
    assert_eq!(
        print_module(&Module {
            functions: vec![function],
            ..Module::default()
        }),
        expected
    );
}

#[test]
fn values_live_across_an_invoke_need_roots() {
    let mut function = try_catch();
    plan_roots(&mut function);
    let strict = VerifyOptions {
        require_root_plan: true,
    };
    verify_function(&function, strict).unwrap();
    // The callee is an invoke operand; `kept` is live into the landing.
    assert!(function.root_slots.contains_key(&ValueId(1)));
    assert!(function.root_slots.contains_key(&ValueId(2)));
    function.root_slots.remove(&ValueId(2));
    assert_eq!(
        verify_function(&function, strict).unwrap_err().to_string(),
        "v2 vivo no safepoint de b1 (invoke) sem root"
    );
}

#[test]
fn invoke_must_unwind_to_its_region_landing() {
    let mut function = try_catch();
    let Terminator::Invoke(call) = &mut function.blocks[1].terminator else {
        panic!("b1 ends in an invoke");
    };
    call.unwind = BlockId(4);
    assert_eq!(
        rejection(&function),
        "invoke em b1 desvia para b4, que não é o landing b3 de r0"
    );

    let mut function = try_catch();
    function.blocks[1].region = None;
    assert_eq!(rejection(&function), "invoke em b1 fora de região de try");
}

#[test]
fn invoke_edges_and_effects_are_checked() {
    let mut function = try_catch();
    let Terminator::Invoke(call) = &mut function.blocks[1].terminator else {
        panic!("b1 ends in an invoke");
    };
    call.effects = Effects::READS_STATE;
    assert_eq!(rejection(&function), "invoke em b1 não declara MayThrow");

    let mut function = try_catch();
    let Terminator::Invoke(call) = &mut function.blocks[1].terminator else {
        panic!("b1 ends in an invoke");
    };
    call.representation = Representation::FixnumUnboxed;
    assert_eq!(
        rejection(&function),
        "aresta normal b1 -> b2 entrega FixnumUnboxed a UnknownTagged"
    );

    let mut function = try_catch();
    let Terminator::Invoke(call) = &mut function.blocks[1].terminator else {
        panic!("b1 ends in an invoke");
    };
    call.unwind_arguments.push(ValueId(1));
    assert_eq!(
        rejection(&function),
        "aresta de unwind b1 -> b3 passa 2 valores para 1 parâmetros"
    );

    let mut function = try_catch();
    let Terminator::Invoke(call) = &mut function.blocks[1].terminator else {
        panic!("b1 ends in an invoke");
    };
    call.call = InstructionKind::GlobalDefine {
        global: GlobalId(0),
        value: ValueId(1),
    };
    assert_eq!(
        rejection(&function),
        "invoke em b1 envolve uma operação sem resultado"
    );
}

#[test]
fn landing_must_restore_the_region_state_first() {
    let mut function = try_catch();
    function.blocks[3].instructions.remove(0);
    assert_eq!(
        rejection(&function),
        "landing b3 de r0 não começa com state.restore r0"
    );

    let mut function = try_catch();
    function.blocks[3].instructions[0].kind = InstructionKind::RestoreState {
        region: RegionId(0),
        state: ValueId(1),
    };
    assert_eq!(
        rejection(&function),
        "state.restore r0 usa v1, não o estado v0 da região"
    );

    let mut function = try_catch();
    function.blocks[3].region = Some(RegionId(0));
    assert_eq!(
        rejection(&function),
        "landing b3 de r0 precisa estar fora da região, na região pai"
    );
}

#[test]
fn region_state_must_come_from_its_save() {
    let mut function = try_catch();
    function.regions[0].state = ValueId(1);
    function.blocks[3].instructions[0].kind = InstructionKind::RestoreState {
        region: RegionId(0),
        state: ValueId(1),
    };
    assert_eq!(
        rejection(&function),
        "estado v1 de r0 não vem de state.save r0"
    );
}

#[test]
fn a_throwing_instruction_or_throw_inside_a_region_is_rejected() {
    let mut function = try_catch();
    let mut call = function.blocks[3].instructions[1].clone();
    call.result = None;
    call.representation = None;
    function.blocks[2].instructions.push(call);
    assert_eq!(
        rejection(&function),
        "b2 i0 pode lançar dentro de r0 sem aresta de unwind"
    );

    let mut function = try_catch();
    function.blocks[2].terminator = Terminator::Throw(ValueId(3));
    assert_eq!(
        rejection(&function),
        "throw em b2 dentro de r0: desvie para o landing b3"
    );
}

/// `(try (try (f) (finally (g))) (catch e e))`: the inner finally runs on the
/// exceptional path in the outer region, so its rethrow branches to the outer
/// landing instead of throwing.
fn nested_finally() -> Function {
    let mut builder = FunctionBuilder::new("nested");
    let outer_state = builder.append(
        InstructionKind::SaveState(RegionId(0)),
        Representation::State,
        Effects::READS_STATE,
        None,
    );
    let callee = builder.append(
        InstructionKind::GlobalRead(GlobalId(0)),
        Representation::UnknownTagged,
        Effects::READS_STATE,
        None,
    );
    let outer_body = builder.create_block(&[]);
    let inner_body = builder.create_block(&[]);
    let inner_normal = builder.create_block(&[Representation::UnknownTagged]);
    let inner_landing = builder.create_block(&[Representation::UnknownTagged]);
    let outer_landing = builder.create_block(&[Representation::UnknownTagged]);
    let outer = builder.add_region(Region {
        parent: None,
        landing: outer_landing,
        state: outer_state,
    });
    builder.terminate(Terminator::Branch {
        target: outer_body,
        arguments: Vec::new(),
    });

    builder.set_block_region(outer_body, Some(outer));
    builder.switch_to_block(outer_body);
    let inner_state = builder.append(
        InstructionKind::SaveState(RegionId(1)),
        Representation::State,
        Effects::READS_STATE,
        None,
    );
    let inner = builder.add_region(Region {
        parent: Some(outer),
        landing: inner_landing,
        state: inner_state,
    });
    builder.terminate(Terminator::Branch {
        target: inner_body,
        arguments: Vec::new(),
    });

    builder.set_block_region(inner_body, Some(inner));
    builder.switch_to_block(inner_body);
    builder.terminate(invoke(
        InstructionKind::CallValue {
            callee,
            arguments: Vec::new(),
        },
        inner_normal,
        inner_landing,
    ));

    builder.set_block_region(inner_normal, Some(outer));
    builder.switch_to_block(inner_normal);
    let value = builder.parameters(inner_normal)[0];
    builder.terminate(Terminator::Return(value));

    // The inner finally on the exceptional path: restore, then rethrow by
    // branching to the outer landing.
    builder.set_block_region(inner_landing, Some(outer));
    builder.switch_to_block(inner_landing);
    let thrown = builder.parameters(inner_landing)[0];
    builder.append_effect(
        InstructionKind::RestoreState {
            region: inner,
            state: inner_state,
        },
        Effects::WRITES_STATE,
        None,
    );
    builder.terminate(Terminator::Branch {
        target: outer_landing,
        arguments: vec![thrown],
    });

    builder.switch_to_block(outer_landing);
    let caught = builder.parameters(outer_landing)[0];
    builder.append_effect(
        InstructionKind::RestoreState {
            region: outer,
            state: outer_state,
        },
        Effects::WRITES_STATE,
        None,
    );
    builder.terminate(Terminator::Return(caught));
    builder.finish()
}

#[test]
fn nested_regions_and_rethrow_from_finally_verify() {
    let function = nested_finally();
    verify_function(&function, VerifyOptions::default()).unwrap();
    let text = print_module(&Module {
        functions: vec![function],
        ..Module::default()
    });
    assert!(
        text.ends_with(
            "  regions r0(landing=b5, state=v0) r1(parent=r0, landing=b4, state=v5)\n}\n"
        ),
        "{text}"
    );
}

#[test]
fn rethrow_from_a_nested_finally_must_use_the_outer_landing() {
    let mut function = nested_finally();
    function.blocks[4].terminator = Terminator::Throw(ValueId(3));
    assert_eq!(
        rejection(&function),
        "throw em b4 dentro de r0: desvie para o landing b5"
    );
}

#[test]
fn region_parents_and_boundaries_are_checked() {
    let mut function = nested_finally();
    function.regions[1].parent = Some(RegionId(1));
    assert_eq!(
        rejection(&function),
        "região r1 tem pai r1, que não a precede"
    );

    let mut function = nested_finally();
    function.blocks[1].region = Some(RegionId(3));
    assert_eq!(rejection(&function), "b1 está na região inexistente r3");

    // b0 is outside every region, so branching from it straight into the
    // inner region skips the outer one.
    let mut function = nested_finally();
    function.blocks[0].terminator = Terminator::Branch {
        target: BlockId(2),
        arguments: Vec::new(),
    };
    assert!(
        rejection(&function).starts_with("aresta b0 -> b2 entra em r1"),
        "{}",
        rejection(&function)
    );
}

/// Effects declared by a two-entry runtime table.
struct Table(BTreeMap<&'static str, RuntimeDescriptor>);

impl RuntimeTable for Table {
    fn descriptor(&self, symbol: &str) -> Option<RuntimeDescriptor> {
        self.0.get(symbol).copied()
    }
}

/// `cljn_vec_of` allocates; `cljn_truthy` takes one value and is pure.
fn table() -> Table {
    Table(BTreeMap::from([
        (
            "cljn_vec_of",
            RuntimeDescriptor {
                arity: 2,
                minimum: Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT),
            },
        ),
        (
            "cljn_truthy",
            RuntimeDescriptor {
                arity: 1,
                minimum: Effects::none(),
            },
        ),
    ]))
}

/// A function that calls runtime `symbol` with `arity` arguments and `effects`.
fn runtime_call(symbol: &str, arity: usize, effects: Effects) -> Function {
    let mut builder = FunctionBuilder::new("calls");
    let argument = builder.append(
        InstructionKind::GlobalRead(GlobalId(0)),
        Representation::UnknownTagged,
        Effects::READS_STATE,
        None,
    );
    let result = builder.append(
        InstructionKind::RuntimeCall {
            symbol: symbol.into(),
            arguments: vec![argument; arity],
        },
        Representation::UnknownTagged,
        effects,
        None,
    );
    builder.terminate(Terminator::Return(result));
    builder.finish()
}

#[test]
fn runtime_calls_follow_the_injected_effect_table() {
    let allocates = Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT);
    verify_runtime_calls(&runtime_call("cljn_vec_of", 2, allocates), &table()).unwrap();
    verify_runtime_calls(&runtime_call("cljn_truthy", 1, Effects::none()), &table()).unwrap();

    let error = |function: Function| {
        verify_runtime_calls(&function, &table())
            .unwrap_err()
            .to_string()
    };
    assert_eq!(
        error(runtime_call("cljn_vec_of", 2, Effects::none())),
        "cljn_vec_of declara efeitos 0x00 sem os mínimos 0x0c"
    );
    assert_eq!(
        error(runtime_call("cljn_vec_of", 1, allocates)),
        "cljn_vec_of recebe 1 argumentos, a ABI declara 2"
    );
    assert_eq!(
        error(runtime_call("cljn_nope", 0, Effects::none())),
        "símbolo de runtime desconhecido: cljn_nope"
    );
}

#[test]
fn runtime_call_inside_an_invoke_is_checked() {
    let mut function = try_catch();
    let Terminator::Invoke(call) = &mut function.blocks[1].terminator else {
        panic!("b1 ends in an invoke");
    };
    call.call = InstructionKind::RuntimeCall {
        symbol: "cljn_vec_of".into(),
        arguments: vec![ValueId(1)],
    };
    assert_eq!(
        verify_runtime_calls(&function, &table())
            .unwrap_err()
            .to_string(),
        "cljn_vec_of recebe 1 argumentos, a ABI declara 2"
    );
}

#[test]
fn a_try_made_dead_by_a_constant_branch_loses_its_region() {
    // `(if false (try (f) (catch e e)) nil)`: the entry branches on a constant
    // false, so the whole try becomes unreachable.
    let mut function = try_catch();
    let entry = function.blocks[0].clone();
    let mut builder = FunctionBuilder::new("dead_try");
    let condition = builder.append(
        InstructionKind::Constant(clojure_ir::Constant::Boolean(false)),
        Representation::BooleanImmediate,
        Effects::none(),
        None,
    );
    let nil = builder.append(
        InstructionKind::Constant(clojure_ir::Constant::Nil),
        Representation::NilImmediate,
        Effects::none(),
        None,
    );
    builder.terminate(Terminator::Return(nil));
    let prefix = builder.finish();
    // Prepend the constant test as a new entry block b5 that branches to the
    // old entry b0 only when true.
    let mut head = prefix.blocks[0].clone();
    head.id = BlockId(5);
    let exit = BlockId(6);
    head.terminator = Terminator::CondBranch {
        condition,
        then_target: entry.id,
        then_arguments: Vec::new(),
        else_target: exit,
        else_arguments: Vec::new(),
    };
    let mut tail = prefix.blocks[0].clone();
    tail.id = exit;
    tail.instructions.clear();
    tail.terminator = Terminator::Return(ValueId(8));
    let mut renamed = head.clone();
    for instruction in &mut renamed.instructions {
        instruction.result = instruction.result.map(|value| ValueId(value.0 + 7));
    }
    let Terminator::CondBranch { condition, .. } = &mut renamed.terminator else {
        panic!("head ends in a conditional branch");
    };
    *condition = ValueId(7);
    function
        .representations
        .insert(ValueId(7), Representation::BooleanImmediate);
    function
        .representations
        .insert(ValueId(8), Representation::NilImmediate);
    function.blocks.push(renamed);
    function.blocks.push(tail);
    function.entry = BlockId(5);
    verify_function(&function, VerifyOptions::default()).unwrap();

    run_safe_pipeline(&mut function).unwrap();
    assert!(function.regions.is_empty());
    let text = print_module(&Module {
        functions: vec![function],
        ..Module::default()
    });
    assert!(
        !text.contains("state.") && !text.contains("invoke"),
        "{text}"
    );
}

#[test]
fn an_outer_region_without_a_reachable_invoke_is_pruned_and_inner_renumbered() {
    // The inner finally rethrows to the outer landing b5 only under a constant
    // false test, so after branch simplification nothing reaches b5.
    let mut function = nested_finally();
    let never = ValueId(6);
    function.blocks[4]
        .instructions
        .push(clojure_ir::Instruction {
            result: Some(never),
            kind: InstructionKind::Constant(clojure_ir::Constant::Boolean(false)),
            representation: Some(Representation::BooleanImmediate),
            effects: Effects::none(),
            span: None,
        });
    function
        .representations
        .insert(never, Representation::BooleanImmediate);
    function.blocks[4].terminator = Terminator::CondBranch {
        condition: never,
        then_target: BlockId(5),
        then_arguments: vec![ValueId(3)],
        else_target: BlockId(3),
        else_arguments: vec![ValueId(3)],
    };
    verify_function(&function, VerifyOptions::default()).unwrap();

    run_safe_pipeline(&mut function).unwrap();
    assert_eq!(
        function.regions,
        vec![Region {
            parent: None,
            landing: BlockId(4),
            state: ValueId(5),
        }]
    );
    let text = print_module(&Module {
        functions: vec![function],
        ..Module::default()
    });
    assert!(text.contains("v5:state = state.save r0"), "{text}");
    assert!(text.contains("state.restore r0, v5"), "{text}");
    assert!(!text.contains("v0:state"), "{text}");
    assert!(text.contains("  b2() in r0:\n"), "{text}");
    assert!(text.contains("  b4(v3:tagged):\n"), "{text}");
    assert!(!text.contains("  b5("), "{text}");
}

#[test]
fn the_landing_stores_the_thrown_value_after_restoring_state() {
    let mut function = try_catch();
    plan_roots(&mut function);
    verify_function(
        &function,
        VerifyOptions {
            require_root_plan: true,
        },
    )
    .unwrap();
    let landing = &function.blocks[3].instructions;
    assert!(matches!(
        landing[0].kind,
        InstructionKind::RestoreState { .. }
    ));
    let slot = function.root_slots[&ValueId(4)];
    assert_eq!(
        landing[1].kind,
        InstructionKind::RootStore {
            value: ValueId(4),
            slot
        }
    );
}
