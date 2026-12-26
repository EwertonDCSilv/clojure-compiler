//! Deterministic textual IR printer used by structural tests and diagnostics.

use crate::print_program::{
    print_arity_dispatch, print_call, print_forward_dispatch, print_header,
};
use crate::{
    BinaryOp, Constant, Function, FunctionAbi, InstructionKind, Module, Representation, Terminator,
    UnaryOp,
};
use std::fmt::Write;

/// Prints a module without pointer addresses or host-specific paths: the
/// `globals`, `main`, and `const` header lines, then each function.
pub fn print_module(module: &Module) -> String {
    let mut output = String::new();
    print_header(&mut output, module);
    for function in &module.functions {
        print_function(&mut output, function);
    }
    output
}

/// Writes `function`: a `fn name private(fN) captures=K @source:start..end {`
/// header (each attribute only when present), then one `bN(params)` header per
/// block with its instructions and terminator.
fn print_function(output: &mut String, function: &Function) {
    let _ = write!(output, "fn {}", function.name);
    if let FunctionAbi::Private { of } = function.abi {
        let _ = write!(output, " private(f{})", of.0);
    }
    if function.captures != 0 {
        let _ = write!(output, " captures={}", function.captures);
    }
    if let Some(span) = function.span {
        let _ = write!(output, " @{}:{}..{}", span.source, span.start, span.end);
    }
    let _ = writeln!(output, " {{");
    for block in &function.blocks {
        let _ = write!(output, "  b{}(", block.id.0);
        for (index, parameter) in block.parameters.iter().enumerate() {
            if index != 0 {
                output.push_str(", ");
            }
            let _ = write!(
                output,
                "v{}:{}",
                parameter.value.0,
                representation_name(parameter.representation)
            );
        }
        output.push_str("):\n");
        for instruction in &block.instructions {
            output.push_str("    ");
            if let Some(result) = instruction.result {
                let _ = write!(
                    output,
                    "v{}:{} = ",
                    result.0,
                    representation_name(instruction.representation.expect("result repr"))
                );
            }
            print_instruction(output, &instruction.kind);
            if !instruction.effects.is_pure() {
                let _ = write!(output, " effects=0x{:02x}", instruction.effects.bits());
            }
            if let Some(span) = instruction.span {
                let _ = write!(output, " @{}:{}..{}", span.source, span.start, span.end);
            }
            output.push('\n');
        }
        output.push_str("    ");
        print_terminator(output, &block.terminator);
        output.push('\n');
    }
    if !function.root_slots.is_empty() {
        output.push_str("  roots");
        for (value, slot) in &function.root_slots {
            let _ = write!(output, " v{}=r{}", value.0, slot);
        }
        output.push('\n');
    }
    output.push_str("}\n");
}

/// Writes one instruction.
fn print_instruction(output: &mut String, instruction: &InstructionKind) {
    match instruction {
        InstructionKind::Constant(Constant::Fixnum(value)) => {
            emit(output, format_args!("const.fixnum {value}"));
        }
        InstructionKind::Constant(Constant::Boolean(value)) => {
            emit(output, format_args!("const.bool {value}"));
        }
        InstructionKind::Constant(Constant::Nil) => output.push_str("const.nil"),
        InstructionKind::Copy(value) => emit(output, format_args!("copy v{}", value.0)),
        InstructionKind::Unary { op, value } => {
            emit(output, format_args!("{} v{}", unary_name(*op), value.0));
        }
        InstructionKind::Binary { op, left, right } => {
            let name = binary_name(*op);
            emit(output, format_args!("{name} v{}, v{}", left.0, right.0));
        }
        InstructionKind::Guard { kind, value } => {
            emit(output, format_args!("guard.{kind:?} v{}", value.0));
        }
        InstructionKind::RuntimeCall { symbol, arguments } => {
            print_call(output, &format!("call {symbol}"), arguments, None);
        }
        InstructionKind::RootStore { value, slot } => {
            emit(output, format_args!("root.store r{slot}, v{}", value.0));
        }
        InstructionKind::LoadConstant(id) => emit(output, format_args!("const.load c{}", id.0)),
        InstructionKind::GlobalRead(id) => emit(output, format_args!("global.read g{}", id.0)),
        InstructionKind::GlobalDefine { global, value } => {
            emit(
                output,
                format_args!("global.define g{}, v{}", global.0, value.0),
            );
        }
        InstructionKind::Capture { closure, index } => {
            emit(output, format_args!("capture v{}[{index}]", closure.0));
        }
        InstructionKind::FunctionRef(id) => emit(output, format_args!("fn.ref f{}", id.0)),
        InstructionKind::Call { callee, arguments } => {
            print_call(
                output,
                &format!("call.direct f{}", callee.0),
                arguments,
                None,
            );
        }
        InstructionKind::CallValue { callee, arguments } => {
            print_call(
                output,
                &format!("call.value v{}", callee.0),
                arguments,
                None,
            );
        }
        InstructionKind::Apply {
            callee,
            fixed,
            sequence,
        } => print_call(
            output,
            &format!("apply v{}", callee.0),
            fixed,
            Some(*sequence),
        ),
        InstructionKind::MakeClosure { function, captures } => {
            print_call(output, &format!("closure f{}", function.0), captures, None);
        }
    }
}

/// Appends formatted text; writing to a `String` cannot fail.
fn emit(output: &mut String, text: std::fmt::Arguments<'_>) {
    let _ = output.write_fmt(text);
}

/// Writes one terminator.
fn print_terminator(output: &mut String, terminator: &Terminator) {
    match terminator {
        Terminator::Branch { target, arguments } => {
            let _ = write!(output, "br b{}(", target.0);
            print_values(output, arguments);
            output.push(')');
        }
        Terminator::CondBranch {
            condition,
            then_target,
            then_arguments,
            else_target,
            else_arguments,
        } => {
            let _ = write!(output, "brif v{} b{}(", condition.0, then_target.0);
            print_values(output, then_arguments);
            let _ = write!(output, ") b{}(", else_target.0);
            print_values(output, else_arguments);
            output.push(')');
        }
        Terminator::Return(value) => {
            let _ = write!(output, "return v{}", value.0);
        }
        Terminator::Throw(value) => {
            let _ = write!(output, "throw v{}", value.0);
        }
        Terminator::Unreachable => output.push_str("unreachable"),
        Terminator::ArityDispatch(methods) => print_arity_dispatch(output, methods),
        Terminator::ForwardDispatch(target) => print_forward_dispatch(output, target),
    }
}

/// Writes value ids as `vN`, separated by commas.
pub(crate) fn print_values(output: &mut String, values: &[crate::ValueId]) {
    for (index, value) in values.iter().enumerate() {
        if index != 0 {
            output.push_str(", ");
        }
        let _ = write!(output, "v{}", value.0);
    }
}

/// Short name of a representation.
fn representation_name(representation: Representation) -> &'static str {
    match representation {
        Representation::UnknownTagged => "tagged",
        Representation::FixnumTagged => "fixnum",
        Representation::FixnumUnboxed => "i63",
        Representation::BooleanImmediate => "bool",
        Representation::NilImmediate => "nil",
        Representation::HeapReference => "heap",
        Representation::CallableTagged => "callable",
    }
}

/// Mnemonic of a unary operation; `.checked` marks overflow checks.
fn unary_name(operation: UnaryOp) -> &'static str {
    match operation {
        UnaryOp::Inc => "inc.checked",
        UnaryOp::Dec => "dec.checked",
        UnaryOp::Not => "not",
    }
}

/// Mnemonic of a binary operation; `.checked` marks overflow checks.
fn binary_name(operation: BinaryOp) -> &'static str {
    match operation {
        BinaryOp::Add => "add.checked",
        BinaryOp::Sub => "sub.checked",
        BinaryOp::Mul => "mul.checked",
        BinaryOp::Equal => "eq",
        BinaryOp::LessThan => "lt",
        BinaryOp::LessThanOrEqual => "le",
        BinaryOp::GreaterThan => "gt",
        BinaryOp::GreaterThanOrEqual => "ge",
    }
}
