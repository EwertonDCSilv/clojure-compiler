//! Deterministic textual IR printer used by structural tests and diagnostics.

use crate::print_program::{
    print_arity_dispatch, print_call, print_forward_dispatch, print_header,
};
use crate::{
    BinaryOp, Constant, Function, FunctionAbi, InstructionKind, Invoke, Module, Representation,
    Terminator, UnaryOp,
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
        output.push(')');
        if let Some(region) = block.region {
            let _ = write!(output, " in r{}", region.0);
        }
        output.push_str(":\n");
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
    print_regions(output, function);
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
fn print_instruction(out: &mut String, instruction: &InstructionKind) {
    use InstructionKind as K;
    match instruction {
        K::Constant(Constant::Fixnum(value)) => emit(out, format_args!("const.fixnum {value}")),
        K::Constant(Constant::Boolean(value)) => emit(out, format_args!("const.bool {value}")),
        K::Constant(Constant::Nil) => out.push_str("const.nil"),
        K::Constant(Constant::Double(bits)) => {
            emit(out, format_args!("const.f64 {:?}", f64::from_bits(*bits)));
        }
        K::DoubleUnbox { op, value } => {
            emit(out, format_args!("unbox.f64[{}] v{}", op.symbol(), value.0));
        }
        K::DoubleBox(value) => emit(out, format_args!("box.f64 v{}", value.0)),
        K::DoubleArith { op, left, right } => {
            let name = op.mnemonic();
            emit(out, format_args!("{name} v{}, v{}", left.0, right.0));
        }
        K::DoubleCompare { op, left, right } => {
            let name = op.mnemonic();
            emit(out, format_args!("{name} v{}, v{}", left.0, right.0));
        }
        K::Copy(value) => emit(out, format_args!("copy v{}", value.0)),
        K::Unary { op, value } => emit(out, format_args!("{} v{}", unary_name(*op), value.0)),
        K::Binary { op, left, right } => {
            let name = binary_name(*op);
            emit(out, format_args!("{name} v{}, v{}", left.0, right.0));
        }
        K::Guard { kind, value } => emit(out, format_args!("guard.{kind:?} v{}", value.0)),
        K::TypeTest { kind, value } => emit(out, format_args!("type_test.{kind:?} v{}", value.0)),
        K::RuntimeCall { symbol, arguments } => {
            print_call(out, &format!("call {symbol}"), arguments, None);
        }
        K::RootStore { value, slot } => emit(out, format_args!("root.store r{slot}, v{}", value.0)),
        K::SlowPathRootStore { value, slot } => {
            emit(out, format_args!("root.store.slow r{slot}, v{}", value.0))
        }
        K::RootClear { slot } => emit(out, format_args!("root.clear r{slot}")),
        K::SlowPathRootClear { slot } => emit(out, format_args!("root.clear.slow r{slot}")),
        K::ArgvClear { word } => emit(out, format_args!("argv.clear a{word}")),
        K::LoadConstant(id) => emit(out, format_args!("const.load c{}", id.0)),
        K::GlobalRead(id) => emit(out, format_args!("global.read g{}", id.0)),
        K::GlobalDefine { global, value } => {
            emit(
                out,
                format_args!("global.define g{}, v{}", global.0, value.0),
            );
        }
        K::Capture { closure, index } => emit(out, format_args!("capture v{}[{index}]", closure.0)),
        K::FunctionRef(id) => emit(out, format_args!("fn.ref f{}", id.0)),
        K::Call { callee, arguments } => {
            print_call(out, &format!("call.direct f{}", callee.0), arguments, None);
        }
        K::VectorOf { items } => print_call(out, "vector.of", items, None),
        K::InlineCall { op, arguments } => {
            let head = format!("inline {} -> {}", op.mnemonic(), op.slow_symbol());
            print_call(out, &head, arguments, None);
        }
        K::CoreFast {
            op,
            callee,
            arguments,
        } => {
            let head = format!("core.fast {} f{}", op.core_name(), callee.0);
            print_call(out, &head, arguments, None);
        }
        K::CallValue { callee, arguments } => {
            print_call(out, &format!("call.value v{}", callee.0), arguments, None);
        }
        K::Apply {
            callee,
            fixed,
            sequence,
        } => print_call(out, &format!("apply v{}", callee.0), fixed, Some(*sequence)),
        K::MakeClosure { function, captures } => {
            print_call(out, &format!("closure f{}", function.0), captures, None);
        }
        K::SaveState(region) => emit(out, format_args!("state.save r{}", region.0)),
        K::RestoreState { region, state } => {
            emit(
                out,
                format_args!("state.restore r{}, v{}", region.0, state.0),
            );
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
        Terminator::Invoke(invoke) => print_invoke(output, invoke),
    }
}

/// Writes `invoke:repr <call> effects=0x.. -> bN(args) unwind bM(args)`; the
/// edge lists omit the result and the thrown value each successor receives
/// first.
fn print_invoke(output: &mut String, invoke: &Invoke) {
    let _ = write!(
        output,
        "invoke:{} ",
        representation_name(invoke.representation)
    );
    print_instruction(output, &invoke.call);
    if !invoke.effects.is_pure() {
        let _ = write!(output, " effects=0x{:02x}", invoke.effects.bits());
    }
    let _ = write!(output, " -> b{}(", invoke.normal.0);
    print_values(output, &invoke.normal_arguments);
    let _ = write!(output, ") unwind b{}(", invoke.unwind.0);
    print_values(output, &invoke.unwind_arguments);
    output.push(')');
}

/// Writes `  regions r0(landing=bN, state=vM) r1(parent=r0, ...)` when the
/// function has regions.
fn print_regions(output: &mut String, function: &Function) {
    if function.regions.is_empty() {
        return;
    }
    output.push_str("  regions");
    for (index, region) in function.regions.iter().enumerate() {
        let _ = write!(output, " r{index}(");
        if let Some(parent) = region.parent {
            let _ = write!(output, "parent=r{}, ", parent.0);
        }
        let _ = write!(
            output,
            "landing=b{}, state=v{})",
            region.landing.0, region.state.0
        );
    }
    output.push('\n');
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
        Representation::DoubleUnboxed => "f64",
        Representation::BooleanImmediate => "bool",
        Representation::NilImmediate => "nil",
        Representation::HeapReference => "heap",
        Representation::CallableTagged => "callable",
        Representation::State => "state",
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
