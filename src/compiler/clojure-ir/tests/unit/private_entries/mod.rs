//! Unit tests for private_entries.rs: which functions get a private entry,
//! which calls reach it, and what the copy looks like (#512).

use super::*;
use crate::{
    verify_function, verify_module, Arity, Constant, Effects, FunctionBuilder, MethodEntry,
    Representation, VerifyOptions,
};

/// Effects of a call that may run Clojure code: every effect.
const CALL: Effects = Effects::MAY_ALLOCATE
    .union(Effects::MAY_SAFEPOINT)
    .union(Effects::MAY_THROW)
    .union(Effects::READS_STATE)
    .union(Effects::WRITES_STATE)
    .union(Effects::MAY_PERFORM_IO);

/// The helper's identifier in [`module`].
const HELPER: FunctionId = FunctionId(1);

/// Appends a call of `callee` with `arguments`.
fn call(builder: &mut FunctionBuilder, callee: FunctionId, arguments: Vec<ValueId>) -> ValueId {
    builder.append(
        InstructionKind::Call { callee, arguments },
        Representation::UnknownTagged,
        CALL,
        None,
    )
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

/// The program entry: calls the helper with `arguments` fixnums.
fn main_calling(arguments: usize) -> Function {
    let mut builder = FunctionBuilder::new("main");
    let values = (0..arguments)
        .map(|index| fixnum(&mut builder, index as i64))
        .collect();
    let result = call(&mut builder, HELPER, values);
    builder.terminate(Terminator::Return(result));
    builder.finish()
}

/// A tagged helper of the methods `arities`; each method calls the helper with
/// its own parameters, and the first returns `self` when `returns_self`.
fn helper(arities: &[Arity], returns_self: bool) -> Function {
    let mut builder = FunctionBuilder::new("helper");
    let this = builder.add_entry_parameter(Representation::CallableTagged);
    let methods: Vec<MethodEntry> = arities
        .iter()
        .map(|arity| MethodEntry::new(*arity, builder.create_method_block(*arity)))
        .collect();
    builder.terminate(Terminator::ArityDispatch(methods.clone()));
    for method in &methods {
        builder.switch_to_block(method.target);
        let parameters = builder.parameters(method.target);
        let result = call(&mut builder, HELPER, parameters);
        let returned = if returns_self { this } else { result };
        builder.terminate(Terminator::Return(returned));
    }
    builder.finish()
}

/// A program whose `main` calls `helper` with `arguments` values.
fn module(helper: Function, arguments: usize) -> Module {
    Module {
        functions: vec![main_calling(arguments), helper],
        constants: Vec::new(),
        global_count: 0,
        main: Some(FunctionId(0)),
    }
}

/// The callees of the direct calls of `function`, in order.
fn callees(function: &Function) -> Vec<FunctionId> {
    function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .filter_map(|instruction| match instruction.kind {
            InstructionKind::Call { callee, .. } => Some(callee),
            _ => None,
        })
        .collect()
}

#[test]
fn fixed_arity_helper_gets_a_private_entry_that_every_direct_call_reaches() {
    let mut module = module(helper(&[Arity::fixed(2)], false), 2);
    let privates = add_private_entries(&mut module);
    let private = FunctionId(2);
    assert_eq!(privates, BTreeMap::from([(HELPER, private)]));
    let copy = &module.functions[2];
    assert_eq!(copy.abi, FunctionAbi::Private { of: HELPER });
    assert_eq!(copy.name, "helper.private");
    let entry = copy.block(copy.entry).expect("entry");
    assert_eq!(entry.parameters.len(), 2);
    assert!(matches!(entry.terminator, Terminator::Branch { .. }));
    for function in &module.functions {
        assert_eq!(callees(function), vec![private]);
    }
    verify_module(&module, VerifyOptions::default()).expect("module verifies");
    for function in &module.functions {
        verify_function(function, VerifyOptions::default()).expect("function verifies");
    }
}

#[test]
fn tagged_helper_keeps_its_generic_entry() {
    let mut module = module(helper(&[Arity::fixed(1)], false), 1);
    add_private_entries(&mut module);
    let tagged = &module.functions[HELPER.0 as usize];
    assert_eq!(tagged.abi, FunctionAbi::Tagged);
    let entry = tagged.block(tagged.entry).expect("entry");
    assert!(matches!(entry.terminator, Terminator::ArityDispatch(_)));
}

#[test]
fn call_of_another_argument_count_keeps_the_generic_entry() {
    let mut module = module(helper(&[Arity::fixed(1)], false), 3);
    add_private_entries(&mut module);
    assert_eq!(callees(&module.functions[0]), vec![HELPER]);
    assert_eq!(callees(&module.functions[2]), vec![FunctionId(2)]);
}

#[test]
fn rejected_helpers_keep_every_call_generic() {
    let cases = [
        ("self", helper(&[Arity::fixed(1)], true), 1),
        ("variadic", helper(&[Arity::variadic(1)], false), 2),
        (
            "multi",
            helper(&[Arity::fixed(1), Arity::fixed(2)], false),
            1,
        ),
        (
            "captures",
            with_captures(helper(&[Arity::fixed(1)], false)),
            1,
        ),
    ];
    for (name, helper, arguments) in cases {
        let mut module = module(helper, arguments);
        assert!(add_private_entries(&mut module).is_empty(), "{name}");
        assert_eq!(module.functions.len(), 2, "{name}");
        assert_eq!(callees(&module.functions[0]), vec![HELPER], "{name}");
    }
}

#[test]
fn helper_without_direct_calls_and_the_program_entry_get_none() {
    let mut module = module(helper(&[Arity::fixed(1)], false), 1);
    let main = &mut module.functions[0];
    let body = main
        .blocks
        .iter_mut()
        .flat_map(|block| &mut block.instructions);
    for instruction in body {
        if let InstructionKind::Call { .. } = instruction.kind {
            instruction.kind = InstructionKind::FunctionRef(HELPER);
        }
    }
    module.functions[HELPER.0 as usize] = without_calls(helper(&[Arity::fixed(1)], false));
    assert!(add_private_entries(&mut module).is_empty());
}

/// `function` with one capture.
fn with_captures(mut function: Function) -> Function {
    function.captures = 1;
    function
}

/// `function` whose calls of itself became constants.
fn without_calls(mut function: Function) -> Function {
    let body = function
        .blocks
        .iter_mut()
        .flat_map(|block| &mut block.instructions);
    for instruction in body {
        if let InstructionKind::Call { .. } = instruction.kind {
            instruction.kind = InstructionKind::Constant(Constant::Nil);
            instruction.effects = Effects::none();
        }
    }
    function
}
