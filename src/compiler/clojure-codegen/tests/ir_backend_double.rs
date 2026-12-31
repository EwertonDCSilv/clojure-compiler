//! Contract of the IR backend for unboxed double division (#1473): a
//! division whose operands are statically doubles follows IEEE 754, so its
//! code divides on the FPU without testing the divisor for zero and calls
//! no runtime function for it.

#[allow(dead_code)]
mod ir_support;

use clojure_ir::FunctionBuilder;
use clojure_ir::{
    DoubleOp, Effects, InstructionKind, NumberOperator, Representation, Terminator, ValueId,
};
use ir_support::{clif_of, function, module, SLOW_PATH};

/// `value` converted to an unboxed double operand of `/`.
fn unbox(builder: &mut FunctionBuilder, value: ValueId) -> ValueId {
    builder.append(
        InstructionKind::DoubleUnbox {
            op: NumberOperator::Div,
            value,
        },
        Representation::DoubleUnboxed,
        SLOW_PATH,
        None,
    )
}

/// `(/ x y)` with `x` and `y` unboxed doubles, boxed for the return.
fn unboxed_division() -> clojure_ir::Function {
    function("ir_fdiv", 2, |builder, parameters| {
        let (x, y) = (unbox(builder, parameters[0]), unbox(builder, parameters[1]));
        let quotient = builder.append(
            InstructionKind::DoubleArith {
                op: DoubleOp::Div,
                left: x,
                right: y,
            },
            Representation::DoubleUnboxed,
            Effects::none(),
            None,
        );
        let boxed = builder.append(
            InstructionKind::DoubleBox(quotient),
            Representation::HeapReference,
            Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT),
            None,
        );
        builder.terminate(Terminator::Return(boxed));
    })
}

#[test]
fn an_unboxed_double_division_does_not_test_the_divisor() {
    let clif = clif_of(&module(vec![unboxed_division()]), "ir_fdiv");
    assert!(clif.contains("fdiv"), "{clif}");
    assert!(
        !clif.contains("fcmp"),
        "a zero test of the divisor:\n{clif}"
    );
}
