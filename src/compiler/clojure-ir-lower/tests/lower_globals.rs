//! Contract of the lowering of globals, records, method registration, and
//! dispatch stubs (#504): `def` globals initialize in source order and every
//! read is a state read, never a constant; a record is allocated with the
//! constant vector of its field keywords and filled field by field, as the
//! direct path does (ADR-0036); registrations keep their order
//! relative to the calls between them; and a protocol or multimethod stub
//! forwards its arguments to the runtime dispatcher.

use clojure_analyzer::{analyze, Ast, Program};
use clojure_ir::{
    print_module, verify_module, DispatchTarget, Effects, Function, GlobalId, InstructionKind,
    Module, Terminator, VerifyOptions,
};
use clojure_ir_lower::{lower_program, lowering_owner};

/// The program analyzed from `source`.
fn program(source: &str) -> Program {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    analyze(&forms).unwrap_or_else(|errors| panic!("analyzer: {:?}", errors.items))
}

/// The lowered module of `source`, which must lower and verify.
fn lowered(source: &str) -> Module {
    let module = lower_program(&program(source)).unwrap_or_else(|error| panic!("{error}"));
    verify_module(&module, VerifyOptions::default()).unwrap();
    module
}

/// The function named `name` of `module`.
fn function<'a>(module: &'a Module, name: &str) -> &'a Function {
    module
        .functions
        .iter()
        .find(|function| function.name == name)
        .unwrap_or_else(|| panic!("no function {name}"))
}

/// A short name of each global access, runtime call, and direct call of
/// `function`, in block order: `read N`, `define N`, the runtime symbol, or
/// `call`.
fn events(function: &Function) -> Vec<String> {
    function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .filter_map(|instruction| match &instruction.kind {
            InstructionKind::GlobalRead(GlobalId(index)) => Some(format!("read {index}")),
            InstructionKind::GlobalDefine {
                global: GlobalId(index),
                ..
            } => Some(format!("define {index}")),
            InstructionKind::RuntimeCall { symbol, .. } => Some(symbol.clone()),
            InstructionKind::Call { .. } => Some("call".to_owned()),
            _ => None,
        })
        .collect()
}

/// The effects of every instruction of `function` whose kind satisfies `wanted`.
fn effects_of(function: &Function, wanted: fn(&InstructionKind) -> bool) -> Vec<Effects> {
    function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .filter(|instruction| wanted(&instruction.kind))
        .map(|instruction| instruction.effects)
        .collect()
}

#[test]
fn globals_initialize_in_source_order_and_every_read_reads_state() {
    let module = lowered("(def a 1) (def b a) (defn f [] [a a b])");
    assert_eq!(
        events(function(&module, "main")),
        ["define 0", "read 0", "define 1"]
    );
    let f = function(&module, "user__f");
    let reads: Vec<_> = events(f)
        .into_iter()
        .filter(|event| event.starts_with("read"))
        .collect();
    assert_eq!(reads, ["read 0", "read 0", "read 1"]);
    let read = |kind: &InstructionKind| matches!(kind, InstructionKind::GlobalRead(_));
    assert!(effects_of(f, read)
        .iter()
        .all(|effects| *effects == Effects::READS_STATE));
    let define = |kind: &InstructionKind| matches!(kind, InstructionKind::GlobalDefine { .. });
    assert_eq!(
        effects_of(function(&module, "main"), define),
        [Effects::WRITES_STATE; 2]
    );
}

#[test]
fn a_record_is_allocated_with_its_constant_keys_then_filled() {
    let module = lowered("(defrecord R [a b]) (defn f [x] (->R x 2))");
    let constructor = function(&module, "->R");
    let built: Vec<_> = events(constructor)
        .into_iter()
        .skip_while(|event| event != "cljn_record_alloc")
        .collect();
    assert_eq!(
        built,
        [
            "cljn_record_alloc",
            "cljn_record_set_field",
            "cljn_record_set_field"
        ],
        "{}",
        print_module(&module)
    );
    let loads_keys = constructor
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .any(|instruction| matches!(instruction.kind, InstructionKind::LoadConstant(_)));
    assert!(loads_keys, "{}", print_module(&module));
    let stores = effects_of(
        constructor,
        |kind| matches!(kind, InstructionKind::RuntimeCall { symbol, .. } if symbol == "cljn_record_set_field"),
    );
    assert_eq!(stores, [Effects::WRITES_STATE; 2]);
}

#[test]
fn a_protocol_stub_forwards_to_the_protocol_dispatcher() {
    let module = lowered(
        "(defprotocol P (area [s])) \
         (extend-protocol P Long (area [s] s)) \
         (defn f [x] (area x))",
    );
    let stub = module
        .functions
        .iter()
        .find(|function| {
            matches!(
                function.blocks[0].terminator,
                Terminator::ForwardDispatch(DispatchTarget::Protocol { .. })
            )
        })
        .unwrap_or_else(|| panic!("no protocol stub\n{}", print_module(&module)));
    assert_eq!(stub.blocks.len(), 1);
    let main = events(function(&module, "main"));
    assert!(
        main.iter().any(|event| event == "cljn_register_method"),
        "{main:?}"
    );
}

#[test]
fn multimethod_registrations_keep_their_order_around_calls() {
    let module = lowered(
        "(defmulti m (fn [x] x)) \
         (defmethod m :a [x] 1) \
         (m :a) \
         (defmethod m :default [x] 2)",
    );
    let main: Vec<_> = events(function(&module, "main"))
        .into_iter()
        .filter(|event| event != "cljn_make_fn")
        .collect();
    assert_eq!(
        main,
        [
            "cljn_multi_register",
            "cljn_multi_record",
            "cljn_register_method",
            "call",
            "cljn_register_method"
        ],
        "{}",
        print_module(&module)
    );
    assert!(module.functions.iter().any(|function| matches!(
        function.blocks[0].terminator,
        Terminator::ForwardDispatch(DispatchTarget::Multi { .. })
    )));
}

#[test]
fn globals_records_and_registrations_are_lowered_by_this_crate() {
    let nil = || Box::new(Ast::Nil);
    for ast in [
        Ast::GlobalRef(0),
        Ast::DefGlobal {
            index: 0,
            value: nil(),
            span: None,
        },
        Ast::MakeRecord {
            type_name: "R".into(),
            fields: Vec::new(),
        },
        Ast::RegisterMethod {
            method_id: 0,
            key: nil(),
            impl_fn: nil(),
        },
        Ast::RegisterMulti {
            method_id: 0,
            dispatch_fn: nil(),
        },
    ] {
        assert_eq!(lowering_owner(&ast), None, "{ast:?}");
    }
}
