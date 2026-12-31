//! Unit tests for ir_adapter/scalar_lowering.rs.

use super::*;
use clojure_span::Span;

/// #493: the IR instruction lowered from a call carries the call's span, so a
/// dump or a later pass can attribute it to its form.
#[test]
fn lowered_primitive_carries_the_call_span() {
    let span = Span::new(2, 10, 17);
    let call = Ast::Call {
        callee: Callee::Prim(Prim::Add),
        args: vec![Ast::Int(1), Ast::Int(2)],
        span: Some(span),
    };
    let mut builder = FunctionBuilder::new("scalar");
    let result = lower_scalar(&call, &mut builder).expect("scalar call");
    builder.terminate(Terminator::Return(result));
    let function = builder.finish();
    let spans: Vec<_> = function.blocks[0]
        .instructions
        .iter()
        .filter(|instruction| matches!(instruction.kind, InstructionKind::Binary { .. }))
        .map(|instruction| instruction.span)
        .collect();
    assert_eq!(spans, [Some(span)]);
}
