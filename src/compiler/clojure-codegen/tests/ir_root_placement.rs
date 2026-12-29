//! Placement of the IR root stores (#510, D60 and D61), on functions lowered
//! from `.clj` source and planned by `plan_roots`:
//! - a path without a safepoint stores nothing;
//! - an argument loaded from `argv`, which the caller roots, gets no slot;
//! - a value live only across checked fixnum arithmetic (#1452), a core call
//!   with a fast path (#1455), or an inline primitive such as `max`, `count`
//!   or `nth` (#1456) is stored on its slow path, never on the fast path;
//! - a value dead before a loop that allocates has its slot cleared before the
//!   loop's safepoints, so the collector does not retain it (#1457);
//! - controls: a value live across an allocation, also inside a loop that does
//!   not contain its definition, keeps one store, outside the loop.
//!
//! The strict verifier proves every plan (`require_root_plan`).

use clojure_analyzer::analyze;
use clojure_ir::{
    plan_roots, verify_function, BinaryOp, CoreFastOp, Function, InstructionKind, ValueId,
    VerifyOptions,
};
use clojure_ir_lower::lower_program;

/// The planned function `user__{name}` of `source`, proven by the strict
/// verifier.
fn planned(source: &str, name: &str) -> Function {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    let program = analyze(&forms).unwrap_or_else(|errors| panic!("analyzer: {:?}", errors.items));
    let module = lower_program(&program).unwrap_or_else(|error| panic!("lowering: {error}"));
    let target = format!("user__{name}");
    let mut function = module
        .functions
        .into_iter()
        .find(|function| function.name == target)
        .unwrap_or_else(|| panic!("{target} not lowered"));
    plan_roots(&mut function);
    let strict = VerifyOptions {
        require_root_plan: true,
    };
    verify_function(&function, strict).unwrap_or_else(|error| panic!("{target}: {error}"));
    function
}

/// The blocks that hold a `RootStore`, one entry per store, in block order.
fn store_blocks(function: &Function) -> Vec<u32> {
    function
        .blocks
        .iter()
        .flat_map(|block| {
            block
                .instructions
                .iter()
                .filter(|instruction| matches!(instruction.kind, InstructionKind::RootStore { .. }))
                .map(move |_| block.id.0)
        })
        .collect()
}

/// The block that defines `value` as an instruction result.
fn definition_block(function: &Function, value: ValueId) -> u32 {
    function
        .blocks
        .iter()
        .find(|block| {
            block
                .instructions
                .iter()
                .any(|instruction| instruction.result == Some(value))
        })
        .map(|block| block.id.0)
        .unwrap_or_else(|| panic!("v{} undefined", value.0))
}

/// `nil?` has no safepoint: the argument crosses only `count`, as its operand,
/// and the caller's `argv` roots it, so the function stores nothing.
#[test]
fn an_argument_crossing_only_one_branch_is_never_stored() {
    let function = planned("(defn f [v] (if (nil? v) 0 (count v)))", "f");
    assert!(function.root_slots.is_empty(), "{:?}", function.root_slots);
    assert_eq!(store_blocks(&function), Vec::<u32>::new());
}

/// `w` crosses only the `conj` of the else branch: its store is there, not
/// after its definition, so the then branch runs without a store.
#[test]
fn a_store_sinks_into_the_only_branch_with_a_safepoint() {
    let function = planned(
        "(defn f [v x] (let [w (conj v 1)] (if (nil? x) 0 (count (conj w 2)))))",
        "f",
    );
    // `w`, the first slotted value, is stored in the else branch only; the
    // `conj` result that the inline `count` takes (#1456) is stored on the
    // slow path of `count` alone.
    let (&w, _) = function.root_slots.iter().next().expect("w has a slot");
    let stores = store_blocks(&function);
    assert_eq!(stores.len(), 1, "{stores:?}");
    assert_ne!(stores[0], definition_block(&function, w));
    let slow = function
        .blocks
        .iter()
        .flat_map(|block| block.instructions.iter())
        .filter(|instruction| is_slow_store(instruction))
        .count();
    assert_eq!(slow, 1, "{:?}", function.blocks);
}

/// Control: `w` is an operand of the `conj` that allocates and is returned
/// after it, so it keeps its one store, before that `conj`.
#[test]
fn a_value_live_across_an_allocation_keeps_its_store() {
    let function = planned("(defn f [v] (let [w (conj v 1)] (conj w 2) w))", "f");
    assert_eq!(store_blocks(&function).len(), 1);
}

/// Control: `w` crosses the `count` inside a loop that does not contain its
/// definition, so it is stored once, after its definition, not on every
/// iteration.
#[test]
fn a_value_used_in_a_loop_is_stored_once_outside_it() {
    let function = planned(
        "(defn f [v n] (let [w (conj v 1)] (loop [i 0] (if (< i n) (do (count w) (recur (inc i))) w))))",
        "f",
    );
    let w = function
        .root_slots
        .keys()
        .copied()
        .find(|value| {
            function.blocks.iter().flat_map(|block| &block.instructions).any(|instruction| {
                instruction.result == Some(*value)
                    && matches!(&instruction.kind, InstructionKind::RuntimeCall { symbol, .. } if symbol.contains("conj"))
            })
        })
        .expect("w has a slot");
    let stores: Vec<u32> = function
        .blocks
        .iter()
        .flat_map(|block| {
            block
                .instructions
                .iter()
                .filter_map(move |instruction| match instruction.kind {
                    InstructionKind::RootStore { value, .. } if value == w => Some(block.id.0),
                    _ => None,
                })
        })
        .collect();
    assert_eq!(stores, vec![definition_block(&function, w)]);
}

/// A variadic method's rest list is allocated by the callee, so it is no
/// `argv` argument: live across an allocation, it keeps its slot, while the
/// fixed argument `a` does not need one.
#[test]
fn a_rest_list_is_rooted_by_the_callee() {
    let function = planned("(defn f [a & xs] (conj [a] 1) xs)", "f");
    let parameters: Vec<ValueId> = function
        .blocks
        .iter()
        .flat_map(|block| block.parameters.iter().map(|parameter| parameter.value))
        .filter(|value| function.root_slots.contains_key(value))
        .collect();
    assert_eq!(parameters.len(), 1, "{:?}", function.root_slots);
}

/// `w` crosses only `(+ n 1)`, lowered as a checked `Binary` (#1452), and
/// then reaches `nil?`, which has no safepoint: its only store is the
/// `SlowPathRootStore` right before the addition, so the fast path stores
/// nothing.
#[test]
fn a_value_live_across_checked_arithmetic_is_stored_on_its_slow_path() {
    let function = planned(
        "(defn f [v n] (let [w (conj v n) m (+ n 1)] (if (nil? w) m 0)))",
        "f",
    );
    assert_eq!(store_blocks(&function), Vec::<u32>::new());
    let block = function
        .blocks
        .iter()
        .find(|block| block.instructions.iter().any(is_slow_store))
        .unwrap_or_else(|| panic!("no root.store.slow: {:?}", function.blocks));
    let index = block
        .instructions
        .iter()
        .position(is_slow_store)
        .unwrap_or_else(|| unreachable!("the block holds a slow store"));
    assert_eq!(
        block
            .instructions
            .iter()
            .filter(|i| is_slow_store(i))
            .count(),
        1
    );
    assert!(
        matches!(
            block.instructions[index + 1].kind,
            InstructionKind::Binary {
                op: BinaryOp::Add,
                ..
            }
        ),
        "{:?}",
        block.instructions
    );
}

/// Whether `instruction` is a `SlowPathRootStore`.
fn is_slow_store(instruction: &clojure_ir::Instruction) -> bool {
    matches!(instruction.kind, InstructionKind::SlowPathRootStore { .. })
}

/// `w` crosses only `(bit-and n 7)`, a direct call to the compiled core with
/// an inline fast path (#1455, D65): its only store is the
/// `SlowPathRootStore` right before that call, as for checked arithmetic.
#[test]
fn a_value_live_across_a_core_fast_call_is_stored_on_its_slow_path() {
    let function = planned(
        "(ns clojure.core) (defn bit-and [x y] (conj [] x y))
         (ns user) (defn f [v n] (let [w (conj v n) m (bit-and n 7)] (if (nil? w) m 0)))",
        "f",
    );
    assert_eq!(store_blocks(&function), Vec::<u32>::new());
    let instructions: Vec<_> = function
        .blocks
        .iter()
        .flat_map(|block| block.instructions.iter())
        .collect();
    let slow: Vec<_> = (0..instructions.len())
        .filter(|&index| is_slow_store(instructions[index]))
        .collect();
    assert_eq!(slow.len(), 1, "{:?}", function.blocks);
    assert!(
        matches!(
            instructions[slow[0] + 1].kind,
            InstructionKind::CoreFast {
                op: CoreFastOp::BitAnd,
                ..
            }
        ),
        "{:?}",
        function.blocks
    );
}

/// `w` is stored for the `conj` that reads it and is dead once `count`
/// returns; the loop then allocates at each `conj`. Its slot is cleared
/// before the loop's safepoints, so the collector does not retain `w` there
/// (#1457).
#[test]
fn a_value_dead_before_an_allocating_loop_is_cleared() {
    let function = planned(
        "(defn f [v n] (let [w (conj v n) c (count (conj w 1))] (loop [i 0 acc []] (if (< i c) (recur (inc i) (conj acc i)) acc))))",
        "f",
    );
    let w = function
        .blocks
        .iter()
        .flat_map(|block| block.instructions.iter())
        .find(|instruction| {
            matches!(&instruction.kind, InstructionKind::RuntimeCall { symbol, .. } if symbol == "cljn_conj")
        })
        .and_then(|instruction| instruction.result)
        .unwrap_or_else(|| panic!("no conj: {:?}", function.blocks));
    let slot = function.root_slots[&w];
    let cleared = function
        .blocks
        .iter()
        .flat_map(|block| block.instructions.iter())
        .any(|instruction| instruction.kind == InstructionKind::RootClear { slot });
    assert!(cleared, "{:?}", function.blocks);
}

/// `w` crosses `(max n 7)`, `(quot n 4)`, `(count v)` and `(nth v 0)`, inline
/// primitives with a fast path (#1456, D66): each is preceded by a
/// `SlowPathRootStore` of `w`, and no fast path stores anything.
#[test]
fn a_value_live_across_inline_primitives_is_stored_on_their_slow_paths() {
    let function = planned(
        "(defn f [v n] (let [w (conj v n) a (max n 7) b (quot n 4) c (count v) d (nth v 0)] (if (nil? w) d (+ a b c))))",
        "f",
    );
    assert_eq!(store_blocks(&function), Vec::<u32>::new());
    let w = function
        .blocks
        .iter()
        .flat_map(|block| block.instructions.iter())
        .find(|instruction| {
            matches!(&instruction.kind, InstructionKind::RuntimeCall { symbol, .. } if symbol == "cljn_conj")
        })
        .and_then(|instruction| instruction.result)
        .unwrap_or_else(|| panic!("no conj: {:?}", function.blocks));
    let mut inline_calls = 0;
    for block in &function.blocks {
        for (index, instruction) in block.instructions.iter().enumerate() {
            if !matches!(instruction.kind, InstructionKind::InlineCall { .. }) {
                continue;
            }
            inline_calls += 1;
            let run = block.instructions[..index]
                .iter()
                .rev()
                .take_while(|before| is_slow_store(before));
            let stores_w = run
                .into_iter()
                .any(|before| matches!(before.kind, InstructionKind::SlowPathRootStore { value, .. } if value == w));
            assert!(stores_w, "i{index}: {:?}", block.instructions);
        }
    }
    assert_eq!(inline_calls, 4, "{:?}", function.blocks);
}
