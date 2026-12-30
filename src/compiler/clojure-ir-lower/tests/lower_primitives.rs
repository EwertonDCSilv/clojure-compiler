//! Contract of the lowering of primitive calls through the catalog (#1435,
//! D50): every operation lowers to runtime calls of its row's symbols, or is
//! an error naming the issue that owns it. Variadic arithmetic folds as the
//! direct path's slow path does, call sequences keep the direct path's order,
//! and computed collection literals build their collection.

use clojure_analyzer::{
    analyze, Ast, Callee, FnMethod, Function, HostObjectOp, Prim, Program, QueryOp,
};
use clojure_ir::{
    print_module, verify_module, Constant, Effects, InstructionKind, Module, Representation,
    TypeTestKind, VerifyOptions,
};
use clojure_ir_lower::{descriptor, lower_program, LowerErrorKind, PrimArity, PRIMITIVES};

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

/// The runtime symbols that function `name` of `module` calls, in order.
fn calls(module: &Module, name: &str) -> Vec<String> {
    let function = module
        .functions
        .iter()
        .find(|function| function.name == name)
        .unwrap_or_else(|| panic!("no function {name}"));
    function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .filter_map(|instruction| match &instruction.kind {
            InstructionKind::RuntimeCall { symbol, .. } => Some(symbol.clone()),
            _ => None,
        })
        .collect()
}

/// Argument counts that exercise each symbol of `arity`.
fn sample_counts(arity: PrimArity) -> Vec<usize> {
    match arity {
        PrimArity::Exact(n) => vec![usize::from(n)],
        PrimArity::Either(a, b) => vec![usize::from(a), usize::from(b)],
        PrimArity::AtLeast(n) => vec![usize::from(n), usize::from(n) + 2],
        PrimArity::Even => vec![0, 4],
        PrimArity::OddAtLeast3 => vec![3, 5],
        PrimArity::Any => vec![0, 3],
    }
}

/// `(defn user__f [a0 .. an] (prim a0 .. an))`, built without the analyzer so
/// that every operation is reachable.
fn calling(prim: Prim, count: usize) -> Program {
    let params = (0..count).map(|index| format!("a{index}")).collect();
    let args = (0..count as u32).map(Ast::Local).collect();
    let body = Ast::Call {
        callee: Callee::Prim(prim),
        args,
        span: None,
    };
    let function = Function::of_methods(
        "user__f".into(),
        vec![FnMethod::new(params, None, body, None)],
        count as u32,
        false,
        None,
    );
    Program {
        functions: vec![function],
        main_body: Vec::new(),
        main_local_count: 0,
        global_count: 0,
    }
}

#[test]
fn every_primitive_lowers_to_its_row_symbols_or_names_its_owner() {
    let mut unsupported = Vec::new();
    for prim in PRIMITIVES {
        let row = descriptor(prim);
        for count in sample_counts(row.arity) {
            match lower_program(&calling(prim, count)) {
                Ok(module) => {
                    for symbol in calls(&module, "user__f") {
                        assert!(
                            row.path.symbols().contains(&symbol.as_str()),
                            "{prim:?}/{count}: {symbol} is not in its row"
                        );
                    }
                }
                Err(error) => match error.kind {
                    LowerErrorKind::Unsupported { owner, .. } => unsupported.push((prim, owner)),
                    _ => panic!("{prim:?}/{count}: {error}"),
                },
            }
        }
    }
    assert!(unsupported.is_empty(), "{unsupported:?}");
}

#[test]
fn inline_type_tests_lower_to_a_pure_type_test() {
    let tests = [
        (
            Prim::Query(QueryOp::PersistentVectorP),
            TypeTestKind::PersistentVector,
        ),
        (
            Prim::HostObject(HostObjectOp::IsHost),
            TypeTestKind::HostObject,
        ),
        (Prim::MapP, TypeTestKind::Map),
    ];
    for (prim, expected) in tests {
        let module = lower_program(&calling(prim, 1)).unwrap_or_else(|error| panic!("{error}"));
        verify_module(&module, VerifyOptions::default()).unwrap();
        assert_eq!(calls(&module, "user__f"), Vec::<String>::new(), "{prim:?}");
        let function = &module.functions[0];
        let instructions: Vec<_> = function
            .blocks
            .iter()
            .flat_map(|block| &block.instructions)
            .collect();
        assert_eq!(instructions.len(), 1, "{prim:?}");
        let test = instructions[0];
        // The method block jumps to the body block, the target of `recur`.
        let parameter = function.blocks[2].parameters[0].value;
        assert_eq!(
            test.kind,
            InstructionKind::TypeTest {
                kind: expected,
                value: parameter,
            }
        );
        assert_eq!(test.representation, Some(Representation::BooleanImmediate));
        assert_eq!(test.effects, Effects::none());
    }
}

#[test]
fn a_type_test_prints_as_the_golden_ir() {
    let expected = "\
fn user__f @0:0..21 {
  b0(v0:callable):
    dispatch.arity [1 => b1]
  b1(v1:tagged):
    br b2(v1)
  b2(v2:tagged):
    v3:bool = type_test.Map v2 @0:12..20
    return v3
}
";
    let printed = print_module(&lowered("(defn f [x] (map? x))"));
    assert!(printed.contains(expected), "{printed}");
}

#[test]
fn variadic_arithmetic_folds_left_through_checked_binaries() {
    let expected = "\
    v5:tagged = add.checked v3, v4 effects=0x1c @0:14..23
    v6:tagged = add.checked v5, v4 effects=0x1c @0:14..23
";
    let module = lowered("(defn f [a b] (+ a b b))");
    let printed = print_module(&module);
    assert!(printed.contains(expected), "{printed}");
    // `(- a)` multiplies by -1, which keeps the sign of -0.0 (#1506).
    let negate = print_module(&lowered("(defn g [a] (- a))"));
    let negation = "\
    v3:fixnum = const.fixnum -1
    v4:tagged = mul.checked v3, v2 effects=0x1c @0:12..17
";
    assert!(negate.contains(negation), "{negate}");
}

/// The inline primitives with a fast path lower as `InlineCall` (#1456,
/// D66), naming their runtime slow path: a power-of-two literal divisor
/// selects the shift or mask, and `zero?` keeps the call's effects.
#[test]
fn inline_primitives_lower_as_inline_calls() {
    let module = lowered(
        "(defn f [v n] [(max n 7) (min n 1) (quot n 8) (mod n 3) (count v) (nth v 0) (zero? n) (unchecked-inc n)])",
    );
    let printed = print_module(&module);
    for line in [
        "v6:tagged = inline max -> cljn_max2(v4, v5) effects=0x1c",
        "v8:tagged = inline min -> cljn_min2(v4, v7) effects=0x1c",
        "v10:tagged = inline quot.pow2(8) -> cljn_quot(v4, v9) effects=0x1c",
        "v12:tagged = inline mod -> cljn_mod(v4, v11) effects=0x1c",
        "v13:fixnum = inline count -> cljn_count(v3) effects=0x3f",
        "v15:tagged = inline nth -> cljn_nth(v3, v14) effects=0x3f",
        "v16:tagged = inline zero? -> cljn_zerop(v4) effects=0x10",
        "v17:tagged = inline unchecked-inc -> cljn_unchecked_inc(v4) effects=0x1c",
    ] {
        assert!(printed.contains(line), "{line}\n{printed}");
    }
}

#[test]
fn println_evaluates_every_argument_before_printing() {
    let module = lowered("(defn f [a b] (println a b))");
    assert_eq!(
        calls(&module, "user__f"),
        [
            "cljn_print",
            "cljn_print_space",
            "cljn_print",
            "cljn_print_newline"
        ]
    );
    let readable = lowered("(defn g [a] (prn a))");
    assert_eq!(
        calls(&readable, "user__g"),
        ["cljn_out_check", "cljn_pr", "cljn_out_newline"]
    );
}

#[test]
fn str_and_list_follow_the_direct_path_sequence() {
    let module = lowered("(defn f [a b] (str a b \"!\")) (defn g [a b] (list a b))");
    assert_eq!(
        calls(&module, "user__f"),
        [
            "cljn_to_str",
            "cljn_to_str",
            "cljn_to_str",
            "cljn_str_concat3"
        ]
    );
    assert_eq!(
        calls(&module, "user__g"),
        ["cljn_empty", "cljn_cons", "cljn_cons"]
    );
}

/// A computed vector of at most 32 items, literal or `vector`, is one
/// `VectorOf` over its items, as the direct path's `cljn_vec_of` (#1458);
/// 33 items no longer fit in the tail node and keep the transient.
#[test]
fn a_computed_vector_of_the_tail_width_is_one_vector_of() {
    let wide: Vec<String> = (0..33).map(|index| format!("(inc {index})")).collect();
    let source = format!(
        "(defn v [a] [a 2]) (defn w [a b] (vector a b a)) (defn x [a] [{}])",
        wide.join(" ")
    );
    let module = lowered(&source);
    let printed = print_module(&module);
    for line in [
        "v4:tagged = vector.of(v2, v3) effects=0x3f",
        "v5:tagged = vector.of(v3, v4, v3) effects=0x3f",
    ] {
        assert!(printed.contains(line), "{line}\n{printed}");
    }
    assert!(calls(&module, "user__v").is_empty(), "{printed}");
    assert!(calls(&module, "user__w").is_empty(), "{printed}");
    assert_eq!(
        calls(&module, "user__x").last().map(String::as_str),
        Some("cljn_persistent_bang")
    );
}

#[test]
fn computed_collection_literals_build_their_collection() {
    let module = lowered("(defn v [a] [a 2]) (defn s [a] #{a 1}) (defn m [a] {:k a})");
    assert!(calls(&module, "user__v").is_empty());
    assert_eq!(
        calls(&module, "user__s"),
        [
            "cljn_set_alloc",
            "cljn_set_push",
            "cljn_set_push",
            "cljn_set_unique"
        ]
    );
    // One constant key is statically distinct, and a small literal stays an
    // array map, so no uniqueness pass runs.
    assert_eq!(
        calls(&module, "user__m"),
        ["cljn_map_alloc", "cljn_map_init"]
    );
}

/// The untagged constant that function `name` passes last to `symbol`.
fn last_untagged_argument(module: &Module, name: &str, symbol: &str) -> i64 {
    let function = module
        .functions
        .iter()
        .find(|function| function.name == name)
        .expect("function");
    let instructions: Vec<_> = function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .collect();
    let argument = instructions
        .iter()
        .find_map(|instruction| match &instruction.kind {
            InstructionKind::RuntimeCall {
                symbol: called,
                arguments,
            } if called == symbol => arguments.last().copied(),
            _ => None,
        })
        .expect("call");
    instructions
        .iter()
        .find_map(|instruction| match instruction.kind {
            InstructionKind::Constant(Constant::Fixnum(value))
                if instruction.result == Some(argument)
                    && instruction.representation == Some(Representation::FixnumUnboxed) =>
            {
                Some(value)
            }
            _ => None,
        })
        .expect("untagged constant")
}

#[test]
fn collection_flags_follow_the_runtime_contract() {
    let module = lowered("(defn s [a] #{a 1}) (defn h [a b] (hash-map :x a :y b))");
    // A set literal throws on a repeated member; a computed member is not
    // known distinct.
    assert_eq!(
        last_untagged_argument(&module, "user__s", "cljn_set_unique"),
        1
    );
    assert_eq!(
        last_untagged_argument(&module, "user__s", "cljn_set_alloc"),
        2
    );
    // `hash-map` keeps the last value, always hashes, and has distinct keys.
    assert_eq!(
        last_untagged_argument(&module, "user__h", "cljn_map_unique"),
        6
    );
    assert_eq!(
        last_untagged_argument(&module, "user__h", "cljn_map_alloc"),
        2
    );
}

#[test]
fn get_with_a_keyword_literal_uses_the_keyword_lookup() {
    let module = lowered("(defn f [m] (get m :k)) (defn g [m k] (get m k 0))");
    assert_eq!(calls(&module, "user__f"), ["cljn_get_keyword"]);
    assert_eq!(calls(&module, "user__g"), ["cljn_get_or"]);
}

#[test]
fn a_primitive_with_a_wrong_argument_count_is_rejected() {
    let error = lower_program(&calling(Prim::Inc, 2)).unwrap_err();
    assert_eq!(error.to_string(), "user__f: primitiva Inc com 2 argumentos");
}

#[test]
fn the_runtime_collection_flags_are_the_ones_lowered() {
    let hash = include_str!("../../clojure-codegen/runtime/40_hash_collections.c");
    for line in [
        "UNIQUE_THROW = 1,",
        "UNIQUE_DISTINCT = 2,",
        "UNIQUE_HASH = 4 ",
    ] {
        assert!(hash.contains(line), "{line}");
    }
    let types = include_str!("../../clojure-codegen/runtime/00_types.c");
    assert!(types.contains("#define MAP_ARRAY_MAX 8\n"));
}
