//! Contract of whole programs through the IR backend (#1446): a `.clj`
//! program read, analyzed, lowered by `clojure-ir-lower`, and compiled by
//! `compile_ir_program`, without the AST emitter, runs as the direct path's
//! `compile_program` does. Each program is linked with the runtime alone, and
//! both executables must agree on stdout, stderr, and exit status, normally
//! and under GC stress. Variadic methods, multiple arities, closures,
//! protocols, multimethods, records, and globals run; an arity error, a
//! missing protocol implementation, and a missing multimethod method fail as
//! on the direct path. A private entry, which only hand-built IR has, is
//! called with an unboxed and a tagged argument.

#[allow(dead_code)]
mod ir_support;

use clojure_analyzer::{analyze, Program};
use clojure_codegen::{compile_ir_program, compile_program, CodegenOptions};
use clojure_ir::{
    BinaryOp, Constant, Effects, FunctionAbi, FunctionBuilder, FunctionId, InstructionKind, Module,
    Representation, Terminator, ValueId,
};
use clojure_ir_lower::lower_program;
use ir_support::{checked, fixnum, function, Harness};
use std::process::Output;

/// The program analyzed from `source`.
fn program(source: &str) -> Program {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    analyze(&forms).unwrap_or_else(|errors| panic!("analyzer: {:?}", errors.items))
}

/// The executables of `source` through the direct path and the IR backend.
fn both(source: &str, name: &str) -> (Harness, Harness) {
    let program = program(source);
    let direct = compile_program(&program, CodegenOptions::default())
        .unwrap_or_else(|errors| panic!("direct: {:?}", errors.items));
    let module = lower_program(&program).unwrap_or_else(|error| panic!("lowering: {error}"));
    let ir = compile_ir_program(&module, CodegenOptions::default())
        .unwrap_or_else(|errors| panic!("IR: {:?}", errors.items));
    (
        Harness::program(&direct.object, &format!("{name}-direct")),
        Harness::program(&ir.object.object, &format!("{name}-ir")),
    )
}

/// The observable result of `run`: exit status, stdout, and stderr.
fn observed(run: &Output) -> (Option<i32>, String, String) {
    (
        run.status.code(),
        String::from_utf8_lossy(&run.stdout).into_owned(),
        String::from_utf8_lossy(&run.stderr).into_owned(),
    )
}

/// Runs `source` through both paths, normally and under GC stress, requires
/// them to agree, and returns the direct path's result.
fn agree(source: &str, name: &str) -> (Option<i32>, String, String) {
    let (direct, ir) = both(source, name);
    let expected = observed(&direct.run(&[], false));
    for stress in [false, true] {
        assert_eq!(
            observed(&ir.run(&[], stress)),
            expected,
            "{name}: IR backend, stress={stress}"
        );
    }
    expected
}

const PROGRAM: &str = r#"
(defprotocol Shape (area [s]))
(defrecord Square [side])
(extend-protocol Shape
  Square (area [s] (* (:side s) (:side s)))
  Long (area [n] n))
(defmulti kind (fn [x] (:k x)))
(defmethod kind :a [x] "a")
(defmethod kind :default [x] "outro")
(def base 40)
(defn adder [n] (fn [x] (+ x n)))
(defn arities
  ([] 0)
  ([a] a)
  ([a b] (+ a b))
  ([a b & more] (+ a b (count more))))
(defn tail [& xs] xs)
(println (area (->Square 3)) (area 7))
(println (kind {:k :a}) (kind {:k :b}))
(println ((adder 2) base))
(println (arities) (arities 5) (arities 1 2) (arities 1 2 3 4))
(println (tail) (tail 1 2 3))
"#;

#[test]
fn a_whole_program_runs_as_on_the_direct_path() {
    let (status, stdout, stderr) = agree(PROGRAM, "program");
    assert_eq!(status, Some(0), "{stderr}");
    assert_eq!(stdout, "9 7\na outro\n42\n0 5 3 5\nnil (1 2 3)\n");
}

#[test]
fn arity_and_dispatch_errors_are_the_direct_paths() {
    let cases = [
        (
            "arity",
            "(defn two [a b] a) (println ((first [two]) 1 2 3))",
        ),
        (
            "protocol",
            "(defprotocol Shape (area [s])) (println (area \"s\"))",
        ),
        (
            "multimethod",
            "(defmulti kind (fn [x] x)) (defmethod kind :a [x] 1) (println (kind :b))",
        ),
    ];
    for (name, source) in cases {
        let (status, _, stderr) = agree(source, name);
        assert_ne!(status, Some(0), "{name}: the call fails");
        assert!(!stderr.is_empty(), "{name}: a message");
    }
}

/// Every effect a call may declare.
const EVERY_EFFECT: Effects = Effects::READS_STATE
    .union(Effects::WRITES_STATE)
    .union(Effects::MAY_ALLOCATE)
    .union(Effects::MAY_SAFEPOINT)
    .union(Effects::MAY_THROW)
    .union(Effects::MAY_PERFORM_IO);

/// The private entry of `of`: `(fn [n t] n)` over an unboxed fixnum `n` and
/// a tagged `t`, returning `n` unboxed.
fn private_entry(of: FunctionId) -> clojure_ir::Function {
    let mut builder = FunctionBuilder::new("ir_first_private");
    let n = builder.add_entry_parameter(Representation::FixnumUnboxed);
    builder.add_entry_parameter(Representation::UnknownTagged);
    builder.terminate(Terminator::Return(n));
    let mut function = builder.finish();
    function.abi = FunctionAbi::Private { of };
    function
}

/// Appends the instruction `kind` of `representation` with every effect.
fn effectful(
    builder: &mut FunctionBuilder,
    kind: InstructionKind,
    representation: Representation,
) -> ValueId {
    builder.append(kind, representation, EVERY_EFFECT, None)
}

/// A program whose `ir_caller` calls the private entry with the unboxed 41
/// and its argument, retags the result, and adds 1; `main` prints
/// `(ir_caller nil)`.
fn private_module() -> Module {
    const PRIVATE: FunctionId = FunctionId(0);
    const CALLER: FunctionId = FunctionId(1);
    let caller = function("ir_caller", 1, |builder, parameters| {
        let unboxed = builder.append(
            InstructionKind::Constant(Constant::Fixnum(41)),
            Representation::FixnumUnboxed,
            Effects::none(),
            None,
        );
        let call = InstructionKind::Call {
            callee: PRIVATE,
            arguments: vec![unboxed, parameters[0]],
        };
        let result = effectful(builder, call, Representation::FixnumUnboxed);
        let tagged = builder.append(
            InstructionKind::Copy(result),
            Representation::FixnumTagged,
            Effects::none(),
            None,
        );
        let one = fixnum(builder, 1);
        let sum = checked(builder, BinaryOp::Add, tagged, one);
        builder.terminate(Terminator::Return(sum));
    });
    let mut main = FunctionBuilder::new("main");
    let nil = main.append(
        InstructionKind::Constant(Constant::Nil),
        Representation::NilImmediate,
        Effects::none(),
        None,
    );
    let call = InstructionKind::Call {
        callee: CALLER,
        arguments: vec![nil],
    };
    let value = effectful(&mut main, call, Representation::UnknownTagged);
    for (symbol, arguments) in [("cljn_print", vec![value]), ("cljn_print_newline", vec![])] {
        let kind = InstructionKind::RuntimeCall {
            symbol: symbol.to_owned(),
            arguments,
        };
        main.append_effect(kind, EVERY_EFFECT, None);
    }
    main.terminate(Terminator::Return(nil));
    let mut module = Module::default();
    module.add_function(private_entry(CALLER));
    module.add_function(caller);
    module.main = Some(module.add_function(main.finish()));
    module
}

/// `cons` and float literals allocate inline on both paths (#1172): cells on
/// a nil, empty-list or cons tail take the fast path, a vector tail the
/// runtime's slow path, and thousands of cells and boxed doubles across
/// collections print as on the direct path,
/// normally and under GC stress, where every allocation takes the slow path.
#[test]
fn inline_cons_cells_survive_collections() {
    let source = "(defn build [n acc] (if (= n 0) acc (recur (dec n) (cons n acc))))\n\
                  (defn total [s acc] (if (seq s) (recur (rest s) (+ acc (first s))) acc))\n\
                  (defn halves [n acc] (if (= n 0) acc (recur (dec n) (+ acc 0.5))))\n\
                  (println (count (build 5000 nil)) (first (build 3 '())) \
                  (cons 0 [1 2]) (cons 1 (cons 2 nil)) (total (build 5000 nil) 0) (halves 5000 0.25))";
    let (status, stdout, stderr) = agree(source, "inline-cons");
    assert_eq!(
        (status, stdout.as_str(), stderr.as_str()),
        (Some(0), "5000 1 (0 1 2) (1 2) 12502500 2500.25\n", "")
    );
    let program = program(source);
    let direct = compile_program(&program, CodegenOptions::default()).expect("direct");
    let module = lower_program(&program).expect("lowering");
    let ir = compile_ir_program(&module, CodegenOptions::default()).expect("IR");
    assert!(direct.stats.inline_allocations > 0);
    assert!(ir.object.stats.inline_allocations > 0);
}

/// `+`, `-`, `*`, `/` and the ordering comparisons of doubles and of a double
/// and a fixnum compute inline on both paths: through the checked double path
/// on the direct one (#1181), on unboxed doubles in the IR backend (#1488),
/// with the runtime's
/// results: fixnum operands promote to double, `-0.0`, NaN and infinities
/// behave as on the JVM, two fixnums keep the exact path (`3/4`, promotion on
/// overflow), and `=` keeps its category rule (`(= 1 1.0)` is false). The
/// loops box thousands of results across collections, normally and under
/// GC stress, where every box collects while a list stays live across it.
#[test]
fn inline_double_arithmetic_matches_the_runtime() {
    let source = "(defn halves [n x] (if (= n 0) x (recur (dec n) (+ x 0.5))))\n\
                  (defn build [n acc] (if (= n 0) acc (recur (dec n) (cons n acc))))\n\
                  (defn held [n y0] (loop [y y0 l nil i n] (let [z (+ y y0)] \
                  (if (= i 0) (list z (first l) (count l)) (recur z (cons i nil) (dec i))))))\n\
                  (defn fact [i x] (if (< i 20) (recur (inc i) (* x i)) x))\n\
                  (def nan (- ##Inf ##Inf))\n\
                  (println (+ 1.5 2) (+ 2 1.5) (- 1.0 0.25) (- 3 0.5) (* 2.0 3) (* -0.0 1) \
                  (/ 1.0 4) (/ 7 2.0) (/ 3 4) (/ -1.0 ##Inf) (* 4611686018427387903 2))\n\
                  (println (< 1 1.5) (> 1 1.5) (<= 2.0 2) (>= 1.5 2) (< nan 1.0) (> nan 1.0) \
                  (>= nan nan) (+ nan 1) (= 1 1.0) (= 0.5 0.5))\n\
                  (println (halves 100000 0.0) (fact 1 1.0) (held 3000 1.5))";
    let (status, stdout, stderr) = agree(source, "inline-double");
    assert_eq!(
        (status, stdout.as_str(), stderr.as_str()),
        (
            Some(0),
            "3.5 3.5 0.75 2.5 6.0 -0.0 0.25 3.5 3/4 -0.0 9223372036854775806\n\
             true false true false false false false ##NaN false true\n\
             50000.0 1.21645100408832E17 (4503.0 1 1)\n",
            ""
        )
    );
    let program = program(source);
    let direct = compile_program(&program, CodegenOptions::default()).expect("direct");
    let module = lower_program(&program).expect("lowering");
    let ir = compile_ir_program(&module, CodegenOptions::default()).expect("IR");
    assert!(direct.stats.inline_double_operations > 0);
    // The IR backend computes the double loops on unboxed doubles (#1488).
    assert!(ir.object.stats.unboxed_double_operations > 0);
}

#[test]
fn a_private_entry_takes_unboxed_and_tagged_words() {
    let compiled = compile_ir_program(&private_module(), CodegenOptions::default())
        .unwrap_or_else(|errors| panic!("{:?}", errors.items));
    let program = Harness::program(&compiled.object.object, "private");
    for stress in [false, true] {
        let run = program.run(&[], stress);
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(String::from_utf8_lossy(&run.stdout), "42\n");
    }
    let clif = compiled
        .clif
        .iter()
        .find(|(symbol, _)| symbol == "ir_first_private")
        .map(|(_, clif)| clif.as_str())
        .unwrap_or_default();
    assert!(clif.starts_with("function u0:0(i64, i64) -> i64"), "{clif}");
}

#[test]
fn a_program_without_main_is_a_diagnostic() {
    let mut module = private_module();
    module.main = None;
    let errors = compile_ir_program(&module, CodegenOptions::default())
        .err()
        .expect("rejected");
    assert_eq!(errors.items[0].message, "programa IR sem main");
}
