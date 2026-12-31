//! Unit tests for argv_clears.rs: where a dead argument's `argv` word is
//! cleared, where it is not, and what the strict verifier rejects (#1514).

use super::*;
use crate::{
    plan_roots, verify_function, Arity, BinaryOp, FunctionBuilder, FunctionId, MethodEntry,
    Representation, VerifyOptions,
};

/// Effects of an allocating runtime call.
const ALLOC: Effects = Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT);

/// Effects of a call that may run Clojure code: every effect.
const CALL: Effects = ALLOC
    .union(Effects::MAY_THROW)
    .union(Effects::READS_STATE)
    .union(Effects::WRITES_STATE)
    .union(Effects::MAY_PERFORM_IO);

const STRICT: VerifyOptions = VerifyOptions {
    require_root_plan: true,
};

/// Appends an allocating runtime call of `arguments`, a full safepoint.
fn alloc(builder: &mut FunctionBuilder, arguments: Vec<ValueId>) -> ValueId {
    runtime_call(builder, "cljn_alloc", ALLOC, arguments)
}

/// Appends a call of runtime `symbol` with `effects` and `arguments`.
fn runtime_call(
    builder: &mut FunctionBuilder,
    symbol: &str,
    effects: Effects,
    arguments: Vec<ValueId>,
) -> ValueId {
    builder.append(
        InstructionKind::RuntimeCall {
            symbol: symbol.into(),
            arguments,
        },
        Representation::HeapReference,
        effects,
        None,
    )
}

/// Appends a call of function `callee` with `arguments`, which may run user
/// code.
fn call(builder: &mut FunctionBuilder, callee: u32, arguments: Vec<ValueId>) -> ValueId {
    builder.append(
        InstructionKind::Call {
            callee: FunctionId(callee),
            arguments,
        },
        Representation::UnknownTagged,
        CALL,
        None,
    )
}

/// A tagged function of one method of `fixed` arguments, whose body `body`
/// writes from the method block with its parameters, after root planning.
fn planned(fixed: u32, body: impl FnOnce(&mut FunctionBuilder, Vec<ValueId>)) -> Function {
    let arity = Arity::fixed(fixed);
    let mut builder = FunctionBuilder::new("f");
    builder.add_entry_parameter(Representation::CallableTagged);
    let method = builder.create_method_block(arity);
    builder.terminate(Terminator::ArityDispatch(vec![MethodEntry::new(
        arity, method,
    )]));
    builder.switch_to_block(method);
    let parameters = builder.parameters(method);
    body(&mut builder, parameters);
    let mut function = builder.finish();
    function.own_id = Some(FunctionId(0));
    plan_roots(&mut function);
    function
}

/// The `argv` words that block `block` clears, in order.
fn clears(function: &Function, block: usize) -> Vec<u32> {
    function.blocks[block]
        .instructions
        .iter()
        .filter_map(|instruction| match instruction.kind {
            InstructionKind::ArgvClear { word } => Some(word),
            _ => None,
        })
        .collect()
}

/// `(defn f [s tag] (loop [x (seq s)] (if tag (recur (g x tag)) tag)))`: `s`
/// is an operand of the call before the loop and dead in it, so its word is
/// cleared at the loop entry; `tag`, read by the loop, keeps its word.
fn loop_after_a_call() -> Function {
    planned(2, |builder, parameters| {
        let (s, tag) = (parameters[0], parameters[1]);
        let seq = alloc(builder, vec![s]);
        let header = builder.create_block(&[Representation::UnknownTagged]);
        let exit = builder.create_block(&[]);
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![seq],
        });
        builder.switch_to_block(header);
        let x = builder.parameters(header)[0];
        let next = alloc(builder, vec![x, tag]);
        builder.terminate(Terminator::CondBranch {
            condition: tag,
            then_target: header,
            then_arguments: vec![next],
            else_target: exit,
            else_arguments: Vec::new(),
        });
        builder.switch_to_block(exit);
        builder.terminate(Terminator::Return(tag));
    })
}

#[test]
fn a_dead_argument_is_cleared_at_the_entry_of_a_loop() {
    let function = loop_after_a_call();
    assert!(!function.releases_argv);
    assert_eq!(clears(&function, 1), vec![0]);
    let last = function.blocks[1].instructions.last().map(|i| &i.kind);
    assert!(matches!(last, Some(InstructionKind::ArgvClear { word: 0 })));
    assert_eq!(clears(&function, 2), Vec::<u32>::new());
    verify_function(&function, STRICT).unwrap();
}

/// `(defn f [g coll] (h g (first coll) (rest coll)))`: `coll` dies at the call
/// before the tail call, so its word is cleared right before it; `g`, an
/// operand of the tail call, keeps its word.
#[test]
fn a_dead_argument_is_cleared_before_a_tail_call() {
    let function = planned(2, |builder, parameters| {
        let (g, coll) = (parameters[0], parameters[1]);
        let first = alloc(builder, vec![coll]);
        let rest = alloc(builder, vec![coll]);
        let result = call(builder, 1, vec![g, first, rest]);
        builder.terminate(Terminator::Return(result));
    });
    assert!(!function.releases_argv);
    let kinds: Vec<&InstructionKind> = function.blocks[1]
        .instructions
        .iter()
        .map(|instruction| &instruction.kind)
        .collect();
    let at = kinds
        .iter()
        .position(|kind| matches!(kind, InstructionKind::ArgvClear { word: 1 }))
        .expect("argv.clear a1");
    assert!(
        matches!(kinds[at + 1], InstructionKind::Call { arguments, .. } if arguments.len() == 3)
    );
    assert_eq!(clears(&function, 1), vec![1]);
    verify_function(&function, STRICT).unwrap();
}

/// `(defn f [n] (+ (g n) (h)))`: `n` dies before a call that is not in tail
/// position and outside any loop, which gets no clear: a recursive function
/// keeps its instructions.
#[test]
fn a_non_tail_call_outside_a_loop_gets_no_clear() {
    let function = planned(1, |builder, parameters| {
        let used = alloc(builder, vec![parameters[0]]);
        let other = alloc(builder, Vec::new());
        let sum = builder.append(
            InstructionKind::Binary {
                op: BinaryOp::Add,
                left: used,
                right: other,
            },
            Representation::UnknownTagged,
            ALLOC.union(Effects::MAY_THROW),
            None,
        );
        builder.terminate(Terminator::Return(sum));
    });
    assert!(!function.releases_argv);
    assert_eq!(clears(&function, 1), Vec::<u32>::new());
}

/// A clear of a word still read in the loop, or beyond the fixed arity, is
/// rejected by the strict verifier.
#[test]
fn the_verifier_rejects_a_clear_of_a_live_or_missing_word() {
    for (word, message) in [
        (1, "com a palavra a1 do argv liberada"),
        (2, "além da aridade fixa"),
    ] {
        let mut function = loop_after_a_call();
        function.blocks[1].instructions.push(clear(word));
        let error = verify_function(&function, STRICT).unwrap_err().to_string();
        assert!(error.contains(message), "{error}");
    }
}

/// Planning again changes nothing: the clears are stripped and placed anew.
#[test]
fn planning_the_clears_again_changes_nothing() {
    let once = loop_after_a_call();
    let mut twice = once.clone();
    plan_roots(&mut twice);
    assert_eq!(twice, once);
}

/// `(defn f [g coll] (cond … :else (h g (rest coll))))`: the call's block
/// passes its result to the join of the `cond`, which only returns it, so the
/// call is still a tail call and `coll`'s word is cleared before it.
#[test]
fn a_call_returned_through_a_join_block_is_a_tail_call() {
    let function = planned(2, |builder, parameters| {
        let (g, coll) = (parameters[0], parameters[1]);
        let join = builder.create_block(&[Representation::UnknownTagged]);
        let rest = alloc(builder, vec![coll]);
        let result = call(builder, 1, vec![g, rest]);
        builder.terminate(Terminator::Branch {
            target: join,
            arguments: vec![result],
        });
        builder.switch_to_block(join);
        let joined = builder.parameters(join)[0];
        builder.terminate(Terminator::Return(joined));
    });
    assert_eq!(clears(&function, 1), vec![1]);
    verify_function(&function, STRICT).unwrap();
}

/// `(defn f [g coll] (loop [c coll] (if c (recur (g c)) c)))`, as
/// `reduce-items`: `coll` is the initial value of a loop parameter that
/// `recur` also sets, which has a root slot of its own, so `coll`'s word is
/// cleared at the loop entry even though the edge passes it; `g`, read by the
/// loop, keeps its word.
#[test]
fn an_argument_passed_into_a_slotted_loop_parameter_is_cleared() {
    let function = planned(2, |builder, parameters| {
        let (g, coll) = (parameters[0], parameters[1]);
        let header = builder.create_block(&[Representation::UnknownTagged]);
        let exit = builder.create_block(&[]);
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![coll],
        });
        builder.switch_to_block(header);
        let c = builder.parameters(header)[0];
        let next = alloc(builder, vec![g, c]);
        builder.terminate(Terminator::CondBranch {
            condition: next,
            then_target: header,
            then_arguments: vec![next],
            else_target: exit,
            else_arguments: Vec::new(),
        });
        builder.switch_to_block(exit);
        builder.terminate(Terminator::Return(g));
    });
    assert!(!function.releases_argv);
    assert_eq!(clears(&function, 1), vec![1]);
    verify_function(&function, STRICT).unwrap();
}

/// `(defn f [x coll] (cons x (g (rest coll))))` and `(defn f [g coll] (f g
/// (rest coll)))`: a tail allocation runs no user code, and the native stack
/// keeps every frame of a tail call of the function itself, so neither gets a
/// clear and a recursive function such as `tak` keeps its instructions.
#[test]
fn a_tail_runtime_operation_or_call_of_itself_gets_no_clear() {
    for tail in ["alloc", "cons", "self"] {
        let function = planned(2, |builder, parameters| {
            let (x, coll) = (parameters[0], parameters[1]);
            let rest = alloc(builder, vec![coll]);
            let inner = call(builder, 1, vec![rest]);
            let result = match tail {
                "alloc" => alloc(builder, vec![x, inner]),
                "cons" => runtime_call(builder, "cljn_cons", CALL, vec![x, inner]),
                _ => call(builder, 0, vec![x, inner]),
            };
            builder.terminate(Terminator::Return(result));
        });
        assert!(!function.releases_argv);
        assert_eq!(clears(&function, 1), Vec::<u32>::new(), "{tail}");
    }
}
