//! Contract of the AST → IR lowering of values and control flow (#499):
//! goldens per construct family, the simultaneous `recur` exchange, method
//! parameters and `recur`, the constant pool, `throw`, the coverage map of
//! [`Ast`], and the errors for unsupported constructs and invalid input.

use clojure_analyzer::{analyze, Ast, Callee, Function, Prim, Program};
use clojure_ir::{
    print_module, verify_module, InstructionKind, Module, Representation, Terminator, VerifyOptions,
};
use clojure_ir_lower::{lower_program, lowering_owner, LowerErrorKind};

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

/// The lowering error message of `source`.
fn error(source: &str) -> String {
    lower_program(&program(source)).unwrap_err().to_string()
}

/// The function named `name` of `module`.
fn function<'a>(module: &'a Module, name: &str) -> &'a clojure_ir::Function {
    module
        .functions
        .iter()
        .find(|function| function.name == name)
        .unwrap_or_else(|| panic!("no function {name}"))
}

#[test]
fn let_and_if_lower_to_blocks_and_a_join() {
    let expected = "\
main f0
const c0 = keyword :k
fn main {
  b0():
    v0:fixnum = const.fixnum 1
    v1:heap = const.load c0 effects=0x0d
    brif v0 b1() b2()
  b1():
    br b3(v1)
  b2():
    v3:nil = const.nil
    br b3(v3)
  b3(v2:tagged):
    v4:nil = const.nil
    return v4
}
";
    assert_eq!(
        print_module(&lowered("(let [a 1 b :k] (if a b nil))")),
        expected
    );
}

#[test]
fn do_evaluates_every_form_and_keeps_the_last() {
    let module = lowered("(do 1 :a (do) \"s\")");
    let main = function(&module, "main");
    let loads = main.blocks[0]
        .instructions
        .iter()
        .filter(|instruction| matches!(instruction.kind, InstructionKind::LoadConstant(_)))
        .count();
    assert_eq!(loads, 2);
}

#[test]
fn recur_exchanges_loop_values_without_overwriting_them() {
    let module = lowered("(loop [a :x b :y] (if a (recur b a) b))");
    let main = function(&module, "main");
    // b1 is the loop header; its parameters are a and b.
    let header = &main.blocks[1];
    let [a, b] = [header.parameters[0].value, header.parameters[1].value];
    let back_edge = main
        .blocks
        .iter()
        .find_map(|block| match &block.terminator {
            Terminator::Branch { target, arguments } if *target == header.id => {
                (block.id != main.entry).then_some(arguments.clone())
            }
            _ => None,
        })
        .expect("recur branches back to the header");
    assert_eq!(back_edge, vec![b, a]);
}

#[test]
fn a_function_dispatches_to_one_header_per_method() {
    let module = lowered("(defn f ([] nil) ([x] x) ([x & more] (if x more x)))");
    let expected_entry = "dispatch.arity [0 => b1, 1 => b2, 1+ => b3]";
    let printed = print_module(&module);
    assert!(printed.contains(expected_entry), "{printed}");
    let f = &module.functions[0];
    assert_eq!(
        f.blocks[0].parameters[0].representation,
        Representation::CallableTagged
    );
}

#[test]
fn method_recur_rebinds_the_parameters() {
    let module = lowered("(defn f [x y] (if x (recur y x) y))");
    let f = &module.functions[0];
    // b1 is the method block, b2 its header: recur targets the header.
    let header = &f.blocks[2];
    let [x, y] = [header.parameters[0].value, header.parameters[1].value];
    let recurs = f
        .blocks
        .iter()
        .filter_map(|block| match &block.terminator {
            Terminator::Branch { target, arguments } if *target == header.id => {
                Some(arguments.clone())
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(recurs.len(), 2, "entry edge and recur");
    assert_eq!(recurs[1], vec![y, x]);
}

#[test]
fn constant_literals_share_the_module_pool() {
    let module = lowered("(do [1 :k \"s\" 'sym 2.5] #{nil} {:k [true]} :k)");
    let printed = print_module(&module);
    for line in [
        "const c0 = keyword :k",
        "const c1 = str \"s\"",
        "const c2 = symbol sym",
        "const c3 = float 2.5",
        "const c4 = vector [fixnum 1, c0, c1, c2, c3]",
        "const c5 = set #{nil}",
        "const c6 = vector [bool true]",
        "const c7 = map {c0 c6}",
    ] {
        assert!(printed.contains(line), "{line}\n{printed}");
    }
    assert!(!printed.contains("const c8"), "{printed}");
}

#[test]
fn throw_ends_the_block() {
    let module = lowered("(defn f [x] (throw x))");
    let f = &module.functions[0];
    assert!(f
        .blocks
        .iter()
        .any(|block| matches!(block.terminator, Terminator::Throw(_))));
}

#[test]
fn a_join_reached_only_by_recur_or_throw_is_not_created() {
    let module = lowered("(defn f [x] (if x (throw x) (recur x)))");
    let f = &module.functions[0];
    // Entry, method block, header, then, else: no join block.
    assert_eq!(f.blocks.len(), 5);
}

#[test]
fn unsupported_constructs_name_their_owner() {
    for (source, message) in [
        (
            "(+ 1 2)",
            "main: Call de primitiva ainda não tem lowering para o IR (#1435)",
        ),
        // Functions lower before main, so the lambda body fails first.
        (
            "(fn [] (+ 1 2))",
            "__lambda_0: Call de primitiva ainda não tem lowering para o IR (#1435)",
        ),
        (
            "(def x 1)",
            "main: DefGlobal ainda não tem lowering para o IR (#504)",
        ),
        (
            "(let [a 1] [a])",
            "main: VecLit com item não constante ainda não tem lowering para o IR (#1435)",
        ),
    ] {
        assert_eq!(error(source), message, "{source}");
    }
}

/// A program whose main is `body`.
fn main_only(body: Ast) -> Program {
    Program {
        functions: Vec::new(),
        main_body: vec![body],
        main_local_count: 4,
        global_count: 0,
    }
}

#[test]
fn invalid_input_is_an_error() {
    let cases = [
        (
            Ast::Loop {
                slots: vec![(0, Ast::Int(1))],
                body: Box::new(Ast::Recur(Vec::new())),
            },
            LowerErrorKind::RecurArity {
                expected: 1,
                actual: 0,
            },
        ),
        (Ast::Recur(Vec::new()), LowerErrorKind::RecurWithoutTarget),
        (Ast::Local(3), LowerErrorKind::UnboundLocal(3)),
        (
            Ast::Call {
                callee: Callee::Prim(Prim::Throw),
                args: Vec::new(),
                span: None,
            },
            LowerErrorKind::ThrowArity(0),
        ),
    ];
    for (body, kind) in cases {
        let error = lower_program(&main_only(body)).unwrap_err();
        assert_eq!(error.kind, kind);
        assert_eq!(error.function, "main");
    }
}

#[test]
fn a_dispatch_stub_is_not_lowered_yet() {
    let protocol = clojure_analyzer::Dispatch::Protocol {
        mid: 1,
        missing: String::new(),
    };
    for (dispatch, message) in [
        (
            protocol,
            "user__m: stub de protocolo ainda não tem lowering para o IR (#504)",
        ),
        (
            clojure_analyzer::Dispatch::Multi(1),
            "user__m: stub de multimétodo ainda não tem lowering para o IR (#504)",
        ),
    ] {
        let mut program = main_only(Ast::Nil);
        program
            .functions
            .push(Function::stub("user__m".into(), dispatch, None));
        assert_eq!(lower_program(&program).unwrap_err().to_string(), message);
    }
}

#[test]
fn the_coverage_map_names_every_ast_family() {
    let constant = Ast::VecLit(vec![Ast::Int(1)]);
    let computed = Ast::VecLit(vec![Ast::Local(0)]);
    let throw = Ast::Call {
        callee: Callee::Prim(Prim::Throw),
        args: vec![Ast::Nil],
        span: None,
    };
    let call = Ast::Call {
        callee: Callee::Fn("user__f".into()),
        args: Vec::new(),
        span: None,
    };
    let try_call = Ast::Call {
        callee: Callee::Prim(Prim::Try),
        args: Vec::new(),
        span: None,
    };
    let cases = [
        (Ast::Int(1), None),
        (Ast::Str("s".into()), None),
        (constant, None),
        (computed, Some(1435)),
        (Ast::Local(0), None),
        (Ast::Recur(Vec::new()), None),
        (throw, None),
        (try_call, Some(503)),
        (call, None),
        (Ast::Capture(0), None),
        (Ast::GlobalRef(0), Some(504)),
    ];
    for (ast, owner) in cases {
        assert_eq!(lowering_owner(&ast), owner, "{ast:?}");
    }
}

#[test]
fn the_verifier_rejects_an_incompatible_merge_in_lowered_ir() {
    let mut module = lowered("(let [a 1 b :k] (if a b nil))");
    let main = module.functions.last_mut().expect("main");
    // b3 joins a heap constant and nil; an unboxed fixnum parameter cannot.
    main.blocks[3].parameters[0].representation = Representation::FixnumUnboxed;
    main.representations.insert(
        main.blocks[3].parameters[0].value,
        Representation::FixnumUnboxed,
    );
    let error = verify_module(&module, VerifyOptions::default()).unwrap_err();
    assert_eq!(
        error.to_string(),
        "main: aresta b1 -> b3 mistura HeapReference com FixnumUnboxed"
    );
}

#[test]
fn a_function_keeps_its_source_span() {
    let module = lowered("(defn f [x] x)");
    assert!(module.functions[0].span.is_some());
}
