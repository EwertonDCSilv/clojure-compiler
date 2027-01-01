//! Contract of the whole-program model (#496): functions with arity dispatch,
//! calls, closures, captures, globals, and the module constant pool, with the
//! module verifier's positive and negative cases and the printer snapshot.

use clojure_ir::{
    plan_roots, print_module, run_safe_pipeline, verify_module, Arity, ConstId, Constant,
    CoreFastOp, DispatchTarget, Effects, FunctionAbi, FunctionBuilder, FunctionId, GlobalId,
    HeapConstant, InlineOp, InstructionKind, MethodEntry, Module, PoolItem, Representation,
    Terminator, ValueId, VerifyOptions, VECTOR_OF_MAX,
};

/// Effects of an operation that may run arbitrary Clojure code.
fn call_effects() -> Effects {
    Effects::READS_STATE
        .union(Effects::WRITES_STATE)
        .union(Effects::MAY_ALLOCATE)
        .union(Effects::MAY_SAFEPOINT)
        .union(Effects::MAY_THROW)
        .union(Effects::MAY_PERFORM_IO)
}

/// Effects of a cached constant or function value: the first evaluation builds it.
fn cache_effects() -> Effects {
    Effects::READS_STATE
        .union(Effects::MAY_ALLOCATE)
        .union(Effects::MAY_SAFEPOINT)
}

/// `(fn adder ([x] (f captured x)) ([x & more] (apply captured x more)))` with one
/// capture, where method 1 also reads global g1 and constant c0.
fn adder() -> clojure_ir::Function {
    let mut builder = FunctionBuilder::new("user__adder");
    builder.set_captures(1);
    let this = builder.add_entry_parameter(Representation::CallableTagged);
    let one = builder.create_method_block(Arity::fixed(1));
    let rest = builder.create_method_block(Arity::variadic(1));
    builder.terminate(Terminator::ArityDispatch(vec![
        MethodEntry::new(Arity::fixed(1), one),
        MethodEntry::new(Arity::variadic(1), rest),
    ]));

    builder.switch_to_block(one);
    let x = builder.parameters(one)[0];
    let captured = builder.append(
        InstructionKind::Capture {
            closure: this,
            index: 0,
        },
        Representation::UnknownTagged,
        Effects::none(),
        None,
    );
    let global = builder.append(
        InstructionKind::GlobalRead(GlobalId(1)),
        Representation::UnknownTagged,
        Effects::READS_STATE,
        None,
    );
    let keyword = builder.append(
        InstructionKind::LoadConstant(ConstId(0)),
        Representation::HeapReference,
        cache_effects(),
        None,
    );
    let result = builder.append(
        InstructionKind::CallValue {
            callee: captured,
            arguments: vec![x, global, keyword],
        },
        Representation::UnknownTagged,
        call_effects(),
        None,
    );
    builder.terminate(Terminator::Return(result));

    builder.switch_to_block(rest);
    let parameters = builder.parameters(rest);
    let captured = builder.append(
        InstructionKind::Capture {
            closure: this,
            index: 0,
        },
        Representation::UnknownTagged,
        Effects::none(),
        None,
    );
    let applied = builder.append(
        InstructionKind::Apply {
            callee: captured,
            fixed: vec![parameters[0]],
            sequence: parameters[1],
        },
        Representation::UnknownTagged,
        call_effects(),
        None,
    );
    builder.terminate(Terminator::Return(applied));
    builder.finish()
}

/// A protocol method stub that forwards its arguments to the runtime dispatcher.
fn protocol_stub() -> clojure_ir::Function {
    let mut builder = FunctionBuilder::new("user__area");
    builder.add_entry_parameter(Representation::CallableTagged);
    builder.terminate(Terminator::ForwardDispatch(DispatchTarget::Protocol {
        method_id: 3,
        missing: "No implementation of method: :area".into(),
    }));
    builder.finish()
}

/// A compiler-private raw-fixnum entry of `of`: `(inc n)` without retagging.
fn private_increment(of: FunctionId) -> clojure_ir::Function {
    let mut builder = FunctionBuilder::new("__cljn_adr15_0_0");
    builder.set_abi(FunctionAbi::Private { of });
    let n = builder.add_entry_parameter(Representation::FixnumUnboxed);
    let one = builder.append(
        InstructionKind::Constant(Constant::Fixnum(1)),
        Representation::FixnumUnboxed,
        Effects::none(),
        None,
    );
    let sum = builder.append(
        InstructionKind::Binary {
            op: clojure_ir::BinaryOp::Add,
            left: n,
            right: one,
        },
        Representation::FixnumUnboxed,
        Effects::MAY_THROW,
        None,
    );
    builder.terminate(Terminator::Return(sum));
    builder.finish()
}

/// The program body: defines g0 as a closure over c1, calls the adder directly,
/// takes the protocol stub as a value, and calls the private entry.
fn main_body(adder: FunctionId, stub: FunctionId, private: FunctionId) -> clojure_ir::Function {
    let mut builder = FunctionBuilder::new("main");
    let text = builder.append(
        InstructionKind::LoadConstant(ConstId(1)),
        Representation::HeapReference,
        cache_effects(),
        None,
    );
    let closure = builder.append(
        InstructionKind::MakeClosure {
            function: adder,
            captures: vec![text],
        },
        Representation::CallableTagged,
        Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT),
        None,
    );
    builder.append_effect(
        InstructionKind::GlobalDefine {
            global: GlobalId(0),
            value: closure,
        },
        Effects::WRITES_STATE,
        None,
    );
    let vector = builder.append(
        InstructionKind::LoadConstant(ConstId(3)),
        Representation::HeapReference,
        cache_effects(),
        None,
    );
    builder.append(
        InstructionKind::Call {
            callee: adder,
            arguments: vec![vector],
        },
        Representation::UnknownTagged,
        call_effects(),
        None,
    );
    builder.append(
        InstructionKind::FunctionRef(stub),
        Representation::CallableTagged,
        cache_effects(),
        None,
    );
    let raw = builder.append(
        InstructionKind::Constant(Constant::Fixnum(41)),
        Representation::FixnumUnboxed,
        Effects::none(),
        None,
    );
    builder.append(
        InstructionKind::Call {
            callee: private,
            arguments: vec![raw],
        },
        Representation::FixnumUnboxed,
        Effects::MAY_THROW,
        None,
    );
    let nil = builder.append(
        InstructionKind::Constant(Constant::Nil),
        Representation::NilImmediate,
        Effects::none(),
        None,
    );
    builder.terminate(Terminator::Return(nil));
    builder.finish()
}

/// The complete valid module the negative cases start from.
fn program() -> Module {
    let mut module = Module {
        global_count: 2,
        ..Module::default()
    };
    let keyword = module.intern_constant(HeapConstant::Keyword("a".into()));
    module.intern_constant(HeapConstant::Str("x\n".into()));
    module.intern_constant(HeapConstant::float(1.5));
    module.intern_constant(HeapConstant::Vector(vec![
        PoolItem::Immediate(Constant::Fixnum(1)),
        PoolItem::Pooled(keyword),
    ]));
    let adder = module.add_function(adder());
    let stub = module.add_function(protocol_stub());
    let private = module.add_function(private_increment(adder));
    let main = module.add_function(main_body(adder, stub, private));
    module.main = Some(main);
    module
}

/// The verifier message for `module`, which must be rejected.
fn rejection(module: &Module) -> String {
    verify_module(module, VerifyOptions::default())
        .expect_err("module must be rejected")
        .to_string()
}

/// Replaces the instruction of `function` whose result is `value`.
fn replace_kind(module: &mut Module, function: usize, value: u32, kind: InstructionKind) {
    let instruction = module.functions[function]
        .blocks
        .iter_mut()
        .flat_map(|block| block.instructions.iter_mut())
        .find(|instruction| instruction.result == Some(ValueId(value)))
        .expect("instruction exists");
    instruction.kind = kind;
}

#[test]
fn whole_program_module_verifies() {
    verify_module(&program(), VerifyOptions::default()).unwrap();
}

#[test]
fn interning_an_identical_constant_reuses_its_id() {
    let mut module = program();
    let before = module.constants.len();
    assert_eq!(
        module.intern_constant(HeapConstant::Keyword("a".into())),
        ConstId(0)
    );
    assert_eq!(module.intern_constant(HeapConstant::float(1.5)), ConstId(2));
    assert_eq!(module.constants.len(), before);
}

#[test]
fn printer_shows_the_pool_globals_abi_and_dispatch() {
    let expected = "\
globals 2
main f3
const c0 = keyword :a
const c1 = str \"x\\n\"
const c2 = float 1.5
const c3 = vector [fixnum 1, c0]
fn user__adder captures=1 {
  b0(v0:callable):
    dispatch.arity [1 => b1, 1+ => b2]
  b1(v1:tagged):
    v4:tagged = capture v0[0]
    v5:tagged = global.read g1 effects=0x01
    v6:heap = const.load c0 effects=0x0d
    v7:tagged = call.value v4(v1, v5, v6) effects=0x3f
    return v7
  b2(v2:tagged, v3:tagged):
    v8:tagged = capture v0[0]
    v9:tagged = apply v8(v2; v3) effects=0x3f
    return v9
}
fn user__area {
  b0(v0:callable):
    dispatch.protocol mid=3 missing=\"No implementation of method: :area\"
}
fn __cljn_adr15_0_0 private(f0) {
  b0(v0:i63):
    v1:i63 = const.fixnum 1
    v2:i63 = add.checked v0, v1 effects=0x10
    return v2
}
fn main {
  b0():
    v0:heap = const.load c1 effects=0x0d
    v1:callable = closure f0(v0) effects=0x0c
    global.define g0, v1 effects=0x02
    v2:heap = const.load c3 effects=0x0d
    v3:tagged = call.direct f0(v2) effects=0x3f
    v4:callable = fn.ref f1 effects=0x0d
    v5:i63 = const.fixnum 41
    v6:i63 = call.direct f2(v5) effects=0x10
    v7:nil = const.nil
    return v7
}
";
    assert_eq!(print_module(&program()), expected);
}

#[test]
fn liveness_roots_call_operands_but_not_argv_arguments_or_dead_self() {
    let mut module = program();
    for function in &mut module.functions {
        plan_roots(function);
    }
    verify_module(
        &module,
        VerifyOptions {
            require_root_plan: true,
        },
    )
    .unwrap();
    let roots = &module.functions[0].root_slots;
    // The captured callee (v4) is an operand of the call safepoint. x (v1) is
    // one too, but the arity dispatch loads it from `argv`, which the caller
    // roots (D61 of #510); self (v0) is dead after the capture read. Neither
    // needs a slot.
    assert!(roots.contains_key(&ValueId(4)));
    assert!(!roots.contains_key(&ValueId(1)) && !roots.contains_key(&ValueId(0)));
}

#[test]
fn unknown_constant_global_and_function_references_are_rejected() {
    let mut module = program();
    replace_kind(&mut module, 3, 0, InstructionKind::LoadConstant(ConstId(9)));
    assert_eq!(rejection(&module), "main: constante c9 inexistente");

    let mut module = program();
    replace_kind(&mut module, 0, 5, InstructionKind::GlobalRead(GlobalId(2)));
    assert_eq!(
        rejection(&module),
        "user__adder: global g2 fora da tabela de 2 globais"
    );

    let mut module = program();
    replace_kind(
        &mut module,
        3,
        4,
        InstructionKind::FunctionRef(FunctionId(7)),
    );
    assert_eq!(rejection(&module), "main: função f7 inexistente");
}

/// A `CoreFast` must call, on its slow path, the compiled-core function of
/// its operation with that arity (#1455); `user__adder` is neither.
#[test]
fn a_core_fast_call_of_another_function_is_rejected() {
    let mut module = program();
    let kind = InstructionKind::CoreFast {
        op: CoreFastOp::BitNot,
        callee: FunctionId(0),
        arguments: vec![ValueId(2)],
    };
    replace_kind(&mut module, 3, 3, kind);
    assert_eq!(
        rejection(&module),
        "main: core.fast bit-not com 1 argumentos não corresponde a f0 (user__adder)"
    );
}

/// An `InlineCall` takes exactly the arguments of its operation (#1456,
/// D66): `nth` with one is rejected.
#[test]
fn an_inline_call_with_a_wrong_argument_count_is_rejected() {
    let mut module = program();
    let kind = InstructionKind::InlineCall {
        op: InlineOp::Nth,
        arguments: vec![ValueId(2)],
    };
    replace_kind(&mut module, 3, 3, kind);
    assert_eq!(
        rejection(&module),
        "main: inline nth recebe 1 argumentos, exige 2"
    );
}

/// A `VectorOf` holds one to `VECTOR_OF_MAX` items (#1458), the tail node
/// that `cljn_vec_of` fills: none, or one more, is rejected.
#[test]
fn a_vector_of_outside_the_tail_width_is_rejected() {
    for count in [0, VECTOR_OF_MAX + 1] {
        let mut module = program();
        let kind = InstructionKind::VectorOf {
            items: vec![ValueId(2); count],
        };
        replace_kind(&mut module, 3, 3, kind);
        assert_eq!(
            rejection(&module),
            format!("main: vector.of com {count} itens, exige de 1 a 32")
        );
    }
}

/// `argv_callees` lists the direct callees with the generic tagged entry
/// (#1464): `main` calls the tagged adder and the private entry, so only the
/// adder; listing the private entry, whose words no `argv` roots, is
/// rejected.
#[test]
fn argv_callees_are_the_tagged_direct_callees() {
    let mut module = program();
    let main = module.main.expect("main");
    let callees = module.argv_callees(&module.functions[main.0 as usize]);
    assert_eq!(callees.into_iter().collect::<Vec<_>>(), [FunctionId(0)]);
    module.functions[main.0 as usize].argv_callees = [FunctionId(2)].into();
    assert_eq!(
        rejection(&module),
        "main: f2 em argv_callees não tem entrada tagged"
    );
}

/// `private_callees` lists the direct callees with a private entry (#512):
/// `main` calls the tagged adder and the private entry, so only the private
/// entry; listing the adder, whose arguments `argv` roots, is rejected.
#[test]
fn private_callees_are_the_private_direct_callees() {
    let mut module = program();
    let main = module.main.expect("main");
    let callees = module.private_callees(&module.functions[main.0 as usize]);
    assert_eq!(callees.into_iter().collect::<Vec<_>>(), [FunctionId(2)]);
    module.functions[main.0 as usize].private_callees = [FunctionId(0)].into();
    assert_eq!(
        rejection(&module),
        "main: f0 em private_callees não tem entrada privada"
    );
}

/// A function that allocates a value and passes it to a call of `callee`,
/// where it dies, and returns the call's result.
fn passes_fresh_value(callee: FunctionId) -> clojure_ir::Function {
    let mut builder = FunctionBuilder::new("caller");
    let fresh = builder.append(
        InstructionKind::RuntimeCall {
            symbol: "cljn_vec_empty".into(),
            arguments: Vec::new(),
        },
        Representation::HeapReference,
        Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT),
        None,
    );
    let result = builder.append(
        InstructionKind::Call {
            callee,
            arguments: vec![fresh],
        },
        Representation::UnknownTagged,
        call_effects(),
        None,
    );
    builder.terminate(Terminator::Return(result));
    builder.finish()
}

/// An argument that dies at a call of a private entry gets no root slot, as
/// one of a generic entry's call does: the private entry roots its parameter
/// itself (#512). Rejection: a callee in neither list keeps the slot.
#[test]
fn an_argument_dying_at_a_private_call_gets_no_root_slot() {
    let callee = FunctionId(7);
    let mut unknown = passes_fresh_value(callee);
    plan_roots(&mut unknown);
    assert_eq!(unknown.root_slots.len(), 1);
    let mut private = passes_fresh_value(callee);
    private.private_callees = [callee].into();
    plan_roots(&mut private);
    assert!(private.root_slots.is_empty());
}

#[test]
fn capture_outside_the_function_captures_is_rejected() {
    let mut module = program();
    replace_kind(
        &mut module,
        0,
        4,
        InstructionKind::Capture {
            closure: ValueId(0),
            index: 1,
        },
    );
    assert_eq!(
        rejection(&module),
        "user__adder: captura 1 fora das 1 capturas da função"
    );
}

#[test]
fn closure_capture_count_must_match_the_function() {
    let mut module = program();
    replace_kind(
        &mut module,
        3,
        1,
        InstructionKind::MakeClosure {
            function: FunctionId(0),
            captures: Vec::new(),
        },
    );
    assert_eq!(
        rejection(&module),
        "main: closure de f0 recebe 0 capturas, a função declara 1"
    );
}

#[test]
fn function_value_of_a_capturing_or_private_function_is_rejected() {
    let mut module = program();
    replace_kind(
        &mut module,
        3,
        4,
        InstructionKind::FunctionRef(FunctionId(0)),
    );
    assert_eq!(
        rejection(&module),
        "main: fn.ref de f0, que tem capturas, exige closure"
    );

    let mut module = program();
    replace_kind(
        &mut module,
        3,
        4,
        InstructionKind::FunctionRef(FunctionId(2)),
    );
    assert_eq!(
        rejection(&module),
        "main: f2 é uma entrada privada e não é um valor de função"
    );
}

#[test]
fn private_entry_call_must_match_its_parameters() {
    let mut module = program();
    replace_kind(
        &mut module,
        3,
        6,
        InstructionKind::Call {
            callee: FunctionId(2),
            arguments: Vec::new(),
        },
    );
    assert_eq!(
        rejection(&module),
        "main: chamada de f2 passa 0 argumentos para 1 parâmetros"
    );

    let mut module = program();
    replace_kind(
        &mut module,
        3,
        6,
        InstructionKind::Call {
            callee: FunctionId(2),
            arguments: vec![ValueId(2)],
        },
    );
    assert_eq!(
        rejection(&module),
        "main: chamada de f2 mistura HeapReference com FixnumUnboxed"
    );
}

#[test]
fn unboxed_value_at_a_tagged_call_boundary_is_rejected() {
    let mut module = program();
    replace_kind(
        &mut module,
        3,
        3,
        InstructionKind::Call {
            callee: FunctionId(0),
            arguments: vec![ValueId(5)],
        },
    );
    // v5 is defined after v3 in the same block, so move the raw value first.
    module.functions[3].blocks[0].instructions.swap(4, 6);
    assert_eq!(
        rejection(&module),
        "main: v5 cruza ABI tagged ainda unboxed"
    );
}

#[test]
fn arity_dispatch_rules_are_enforced() {
    let cases = [
        (
            vec![(Arity::fixed(1), 1), (Arity::fixed(1), 2)],
            "user__adder: aridade 1 declarada mais de uma vez",
        ),
        (
            vec![(Arity::variadic(1), 1), (Arity::variadic(0), 2)],
            "user__adder: mais de um método variádico",
        ),
        (
            vec![(Arity::fixed(3), 1), (Arity::variadic(1), 2)],
            "user__adder: aridade fixa 3 maior que a variádica 1+",
        ),
        (
            vec![(Arity::fixed(0), 1), (Arity::variadic(1), 2)],
            "user__adder: método de aridade 0 em b1 recebe 1 parâmetros",
        ),
    ];
    for (entries, message) in cases {
        let mut module = program();
        let entries = entries
            .into_iter()
            .map(|(arity, block)| MethodEntry::new(arity, clojure_ir::BlockId(block)))
            .collect();
        module.functions[0].blocks[0].terminator = Terminator::ArityDispatch(entries);
        assert_eq!(rejection(&module), message);
    }
}

#[test]
fn dispatch_outside_a_tagged_entry_is_rejected() {
    let mut module = program();
    module.functions[0].blocks[1].terminator =
        Terminator::ForwardDispatch(DispatchTarget::Multi { method_id: 4 });
    assert_eq!(
        rejection(&module),
        "user__adder: dispatch fora do bloco de entrada (b1)"
    );

    let mut module = program();
    module.functions[1].blocks[0].parameters.clear();
    module.functions[1].representations.clear();
    assert_eq!(
        rejection(&module),
        "user__area: entrada com dispatch exige o parâmetro self callable"
    );
}

#[test]
fn tagged_entry_parameters_cannot_be_unboxed() {
    let mut module = program();
    let mut stub = FunctionBuilder::new("user__raw");
    let value = stub.add_entry_parameter(Representation::FixnumUnboxed);
    let tagged = stub.append(
        InstructionKind::Constant(Constant::Nil),
        Representation::NilImmediate,
        Effects::none(),
        None,
    );
    let _ = value;
    stub.terminate(Terminator::Return(tagged));
    module.add_function(stub.finish());
    assert_eq!(
        rejection(&module),
        "user__raw: v0 cruza ABI tagged ainda unboxed"
    );
}

#[test]
fn main_must_be_a_tagged_function_without_parameters() {
    let mut module = program();
    module.main = Some(FunctionId(0));
    assert_eq!(
        rejection(&module),
        "main f0 precisa ser tagged, sem parâmetros e sem capturas"
    );

    let mut module = program();
    module.main = Some(FunctionId(9));
    assert_eq!(rejection(&module), "main: função f9 inexistente");
}

#[test]
fn private_entry_must_specialize_a_tagged_function() {
    let mut module = program();
    module.functions[2].abi = FunctionAbi::Private { of: FunctionId(2) };
    assert_eq!(
        rejection(&module),
        "__cljn_adr15_0_0: entrada privada de f2, que não é uma função tagged"
    );
}

#[test]
fn malformed_constant_pool_and_duplicate_names_are_rejected() {
    let mut module = program();
    module.constants[3] = HeapConstant::Vector(vec![PoolItem::Pooled(ConstId(3))]);
    assert_eq!(
        rejection(&module),
        "constante c3 referencia c3, que não a precede"
    );

    let mut module = program();
    module.constants[0] = HeapConstant::Map(vec![(
        PoolItem::Immediate(Constant::Nil),
        PoolItem::Pooled(ConstId(5)),
    )]);
    assert_eq!(
        rejection(&module),
        "constante c0 referencia c5, que não a precede"
    );

    let mut module = program();
    module.functions[1].name = "user__adder".into();
    assert_eq!(
        rejection(&module),
        "função user__adder definida mais de uma vez"
    );
}

#[test]
fn copy_propagation_rewrites_call_closure_and_global_operands() {
    let mut builder = FunctionBuilder::new("main");
    let text = builder.append(
        InstructionKind::LoadConstant(ConstId(1)),
        Representation::HeapReference,
        cache_effects(),
        None,
    );
    let copy = builder.append(
        InstructionKind::Copy(text),
        Representation::HeapReference,
        Effects::none(),
        None,
    );
    let closure = builder.append(
        InstructionKind::MakeClosure {
            function: FunctionId(0),
            captures: vec![copy],
        },
        Representation::CallableTagged,
        Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT),
        None,
    );
    let alias = builder.append(
        InstructionKind::Copy(closure),
        Representation::CallableTagged,
        Effects::none(),
        None,
    );
    builder.append_effect(
        InstructionKind::GlobalDefine {
            global: GlobalId(0),
            value: alias,
        },
        Effects::WRITES_STATE,
        None,
    );
    let result = builder.append(
        InstructionKind::Apply {
            callee: alias,
            fixed: vec![copy],
            sequence: copy,
        },
        Representation::UnknownTagged,
        call_effects(),
        None,
    );
    builder.terminate(Terminator::Return(result));
    let mut function = builder.finish();
    run_safe_pipeline(&mut function).unwrap();
    let mut module = program();
    let main = module.main.unwrap().0 as usize;
    module.functions[main] = function;
    let text = print_module(&module);
    assert!(text.contains("closure f0(v0)"), "{text}");
    assert!(text.contains("global.define g0, v2"), "{text}");
    assert!(text.contains("apply v2(v0; v0)"), "{text}");
    assert!(!text.contains("copy"), "{text}");
}

#[test]
fn safe_pipeline_keeps_dispatch_and_effectful_operations() {
    let mut function = adder();
    let report = run_safe_pipeline(&mut function).unwrap();
    assert_eq!(report.removed_blocks, 0);
    let mut module = program();
    module.functions[0] = function;
    let text = print_module(&module);
    for expected in [
        "dispatch.arity [1 => b1, 1+ => b2]",
        "v7:tagged = call.value v4(v1, v5, v6) effects=0x3f",
        "v9:tagged = apply v8(v2; v3) effects=0x3f",
    ] {
        assert!(text.contains(expected), "{expected} in {text}");
    }
    verify_module(
        &module,
        VerifyOptions {
            require_root_plan: false,
        },
    )
    .unwrap();
}
