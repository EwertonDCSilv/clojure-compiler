//! Contract of the `TypeTest` instruction (#1441): a pure test of a tagged
//! value's object type whose result is an immediate boolean. The verifier
//! rejects an operand that is not a tagged value and any other result, and
//! the safe passes share and drop it like any other pure instruction.

use clojure_ir::{
    print_module, run_safe_pipeline, verify_function, Constant, Effects, Function, FunctionBuilder,
    InstructionKind, Module, Representation, Terminator, TypeTestKind, ValueId, VerifyOptions,
};

/// `kind` applied to `value` with a `result` representation.
fn type_test(
    builder: &mut FunctionBuilder,
    kind: TypeTestKind,
    value: ValueId,
    result: Representation,
) -> ValueId {
    builder.append(
        InstructionKind::TypeTest { kind, value },
        result,
        Effects::none(),
        None,
    )
}

/// A function that returns the map test of its tagged parameter.
fn map_test(result: Representation) -> Function {
    let mut builder = FunctionBuilder::new("f");
    let value = builder.add_entry_parameter(Representation::UnknownTagged);
    let test = type_test(&mut builder, TypeTestKind::Map, value, result);
    builder.terminate(Terminator::Return(test));
    builder.finish()
}

/// The verifier's message for `function`.
fn rejection(function: &Function) -> String {
    verify_function(function, VerifyOptions::default())
        .expect_err("the function must be rejected")
        .to_string()
}

#[test]
fn a_type_test_of_a_tagged_value_verifies_and_prints() {
    let function = map_test(Representation::BooleanImmediate);
    verify_function(&function, VerifyOptions::default()).expect("valid type test");
    let mut module = Module::default();
    module.add_function(function);
    let printed = print_module(&module);
    assert!(
        printed.contains("v1:bool = type_test.Map v0\n"),
        "{printed}"
    );
}

#[test]
fn an_unboxed_operand_is_rejected() {
    let mut builder = FunctionBuilder::new("f");
    let raw = builder.append(
        InstructionKind::Constant(Constant::Fixnum(1)),
        Representation::FixnumUnboxed,
        Effects::none(),
        None,
    );
    let test = type_test(
        &mut builder,
        TypeTestKind::PersistentVector,
        raw,
        Representation::BooleanImmediate,
    );
    builder.terminate(Terminator::Return(test));
    assert_eq!(
        rejection(&builder.finish()),
        "v0 cruza ABI tagged ainda unboxed"
    );
}

#[test]
fn the_result_is_an_immediate_boolean() {
    assert_eq!(
        rejection(&map_test(Representation::UnknownTagged)),
        "teste de tipo v1 precisa de resultado BooleanImmediate"
    );
}

#[test]
fn the_safe_passes_share_and_drop_pure_tests() {
    let mut builder = FunctionBuilder::new("f");
    let value = builder.add_entry_parameter(Representation::UnknownTagged);
    let boolean = Representation::BooleanImmediate;
    let first = type_test(&mut builder, TypeTestKind::Map, value, boolean);
    let second = type_test(&mut builder, TypeTestKind::Map, value, boolean);
    type_test(&mut builder, TypeTestKind::HostObject, value, boolean);
    let join = builder.create_block(&[boolean]);
    builder.terminate(Terminator::CondBranch {
        condition: first,
        then_target: join,
        then_arguments: vec![second],
        else_target: join,
        else_arguments: vec![first],
    });
    builder.switch_to_block(join);
    let result = builder.parameters(join)[0];
    builder.terminate(Terminator::Return(result));
    let mut function = builder.finish();
    run_safe_pipeline(&mut function).expect("the pipeline verifies");
    let tests: Vec<_> = function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .filter(|instruction| matches!(instruction.kind, InstructionKind::TypeTest { .. }))
        .collect();
    assert_eq!(tests.len(), 1, "{function:?}");
}
