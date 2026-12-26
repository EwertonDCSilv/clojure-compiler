//! Unit tests for ir_adapter/dump.rs.

use super::*;
use clojure_ir::{
    BinaryOp, Constant, Effects, FunctionBuilder, InstructionKind, Representation, Terminator,
};

/// `(+ 1 2)` as a one-block IR function, the shape scalar folding builds.
fn addition() -> Function {
    let mut builder = FunctionBuilder::new("scalar");
    let constant = |builder: &mut FunctionBuilder, value| {
        builder.append(
            InstructionKind::Constant(Constant::Fixnum(value)),
            Representation::FixnumTagged,
            Effects::none(),
            None,
        )
    };
    let left = constant(&mut builder, 1);
    let right = constant(&mut builder, 2);
    let sum = builder.append(
        InstructionKind::Binary {
            op: BinaryOp::Add,
            left,
            right,
        },
        Representation::FixnumTagged,
        Effects::MAY_THROW,
        None,
    );
    builder.terminate(Terminator::Return(sum));
    builder.finish()
}

/// An unfiltered dump records every function and the top-level code; a
/// filter matches the linkage name or its `ns/name` form, never main.
#[test]
fn the_filter_selects_by_linkage_or_namespaced_name() {
    let all = IrDump::new(None);
    assert!(all.selects(Some("user__f")) && all.selects(None));
    let by_name = IrDump::new(Some("user/f"));
    assert!(by_name.selects(Some("user__f")));
    assert!(!by_name.selects(Some("user__g")));
    assert!(!by_name.selects(None));
    let by_linkage = IrDump::new(Some("user__g"));
    assert!(by_linkage.selects(Some("user__g")));
    assert!(!by_linkage.selects(Some("user__f")));
}

/// A record names its context, prints the input, prints the IR after a pass
/// that changed it, and only the header of a pass that did not.
#[test]
fn a_record_shows_the_input_and_every_pass() {
    let mut dump = IrDump::new(None);
    let mut function = addition();
    dump.run_pipeline("function user__f method 0", &mut function)
        .expect("valid IR");
    let text = dump.finish();
    let headers: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with(";;") || line.starts_with("=="))
        .collect();
    assert_eq!(
        headers,
        [
            ";; clojure-native ir-dump v1",
            ";; function user__f method 0",
            "== input",
            "== simplify-cfg (unchanged)",
            "== checked-constant-folding",
            "== copy-propagation (unchanged)",
            "== local-cse (unchanged)",
            "== branch-simplification (unchanged)",
            "== effect-aware-dce",
            "== root-planning (unchanged)",
        ]
    );
    let folded = text.split("== checked-constant-folding\n").nth(1).unwrap();
    assert!(folded.starts_with("fn scalar {\n"), "{text}");
    assert!(folded.contains("const.fixnum 3"), "{text}");
}
