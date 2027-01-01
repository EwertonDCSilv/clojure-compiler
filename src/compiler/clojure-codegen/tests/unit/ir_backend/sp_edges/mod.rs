//! Unit tests for ir_backend/emit/sp_edges.rs.

use super::*;
use clojure_ir::{Effects, FunctionBuilder, Representation, Terminator};

/// `entry` branches to `then` and `else`, which both jump to `join`;
/// `join` loops to itself or returns.
fn diamond_with_a_loop() -> (Function, [BlockId; 4]) {
    let mut builder = FunctionBuilder::new("f");
    let condition = builder.add_entry_parameter(Representation::UnknownTagged);
    let entry = builder.entry();
    let then = builder.create_block(&[]);
    let otherwise = builder.create_block(&[]);
    let join = builder.create_block(&[]);
    builder.terminate(Terminator::CondBranch {
        condition,
        then_target: then,
        then_arguments: Vec::new(),
        else_target: otherwise,
        else_arguments: Vec::new(),
    });
    for block in [then, otherwise] {
        builder.switch_to_block(block);
        builder.terminate(Terminator::Branch {
            target: join,
            arguments: Vec::new(),
        });
    }
    builder.switch_to_block(join);
    builder.append_effect(
        clojure_ir::InstructionKind::Constant(clojure_ir::Constant::Nil),
        Effects::none(),
        None,
    );
    builder.terminate(Terminator::CondBranch {
        condition,
        then_target: join,
        then_arguments: Vec::new(),
        else_target: then,
        else_arguments: Vec::new(),
    });
    (builder.finish(), [entry, then, otherwise, join])
}

/// The edges into each block: two into `then` (from the entry and from
/// `join`), one into `else`, three into `join` (two branches and itself).
#[test]
fn incoming_edges_count_every_edge_from_a_reachable_block() {
    let (function, [entry, then, otherwise, join]) = diamond_with_a_loop();
    let counts = incoming_edges(&function);
    assert_eq!(counts.get(&entry), None);
    assert_eq!(counts.get(&then), Some(&2));
    assert_eq!(counts.get(&otherwise), Some(&1));
    assert_eq!(counts.get(&join), Some(&3));
}

/// A block inherits a value only when every incoming edge was emitted with
/// that same value.
#[test]
fn a_block_inherits_only_a_value_every_edge_carried() {
    let (function, [_, _, otherwise, join]) = diamond_with_a_loop();
    let mut edges = SpEdges::<u32>::default();
    edges.record(otherwise, Some(7));
    assert_eq!(edges.inherited(&function, otherwise), Some(7));
    edges.record(join, Some(7));
    edges.record(join, Some(7));
    assert_eq!(edges.inherited(&function, join), None, "back edge pending");
    edges.record(join, Some(7));
    assert_eq!(edges.inherited(&function, join), Some(7));
}

/// Rejection: different values, an unknown edge, or no recorded edge.
#[test]
fn different_or_unknown_edges_inherit_nothing() {
    let (function, [entry, then, otherwise, join]) = diamond_with_a_loop();
    let mut edges = SpEdges::<u32>::default();
    edges.record(then, Some(1));
    edges.record(then, Some(2));
    assert_eq!(edges.inherited(&function, then), None);
    edges.record(otherwise, None);
    assert_eq!(edges.inherited(&function, otherwise), None);
    assert_eq!(edges.inherited(&function, join), None);
    assert_eq!(edges.inherited(&function, entry), None);
}
