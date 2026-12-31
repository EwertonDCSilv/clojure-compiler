//! Printer of the whole-program entities: the module header (globals, entry,
//! constant pool), the argument lists of calls and closures, and the dispatch
//! terminators.

use crate::print::print_values;
use crate::verify_dispatch::arity_name;
use crate::{Constant, DispatchTarget, HeapConstant, MethodEntry, Module, PoolItem, ValueId};
use std::fmt::Write;

/// Writes `globals N` and `main fN` when present, then one `const cK = ...` line
/// per pool entry.
pub(crate) fn print_header(output: &mut String, module: &Module) {
    if module.global_count != 0 {
        let _ = writeln!(output, "globals {}", module.global_count);
    }
    if let Some(main) = module.main {
        let _ = writeln!(output, "main f{}", main.0);
    }
    for (index, constant) in module.constants.iter().enumerate() {
        let _ = write!(output, "const c{index} = ");
        print_heap_constant(output, constant);
        output.push('\n');
    }
}

/// Writes a pool entry; strings use Rust escapes, so the text is one line.
fn print_heap_constant(output: &mut String, constant: &HeapConstant) {
    match constant {
        HeapConstant::Float(bits) => {
            let _ = write!(output, "float {:?}", f64::from_bits(*bits));
        }
        HeapConstant::Str(text) => {
            let _ = write!(output, "str {text:?}");
        }
        HeapConstant::Keyword(name) => {
            let _ = write!(output, "keyword :{name}");
        }
        HeapConstant::Symbol(name) => {
            let _ = write!(output, "symbol {name}");
        }
        HeapConstant::Vector(items) => print_items(output, "vector [", items, "]"),
        HeapConstant::Set(items) => print_items(output, "set #{", items, "}"),
        HeapConstant::Map(entries) => {
            output.push_str("map {");
            for (index, (key, value)) in entries.iter().enumerate() {
                if index != 0 {
                    output.push_str(", ");
                }
                print_item(output, key);
                output.push(' ');
                print_item(output, value);
            }
            output.push('}');
        }
    }
}

/// Writes `items` between `open` and `close`, separated by commas.
fn print_items(output: &mut String, open: &str, items: &[PoolItem], close: &str) {
    output.push_str(open);
    for (index, item) in items.iter().enumerate() {
        if index != 0 {
            output.push_str(", ");
        }
        print_item(output, item);
    }
    output.push_str(close);
}

/// Writes an element: `cK` for a pool entry, the immediate otherwise.
fn print_item(output: &mut String, item: &PoolItem) {
    match item {
        PoolItem::Pooled(id) => {
            let _ = write!(output, "c{}", id.0);
        }
        PoolItem::Immediate(Constant::Fixnum(value)) => {
            let _ = write!(output, "fixnum {value}");
        }
        PoolItem::Immediate(Constant::Boolean(value)) => {
            let _ = write!(output, "bool {value}");
        }
        PoolItem::Immediate(Constant::Nil) => output.push_str("nil"),
        PoolItem::Immediate(Constant::Double(bits)) => {
            let _ = write!(output, "f64 {:?}", f64::from_bits(*bits));
        }
    }
}

/// Writes `head(values)`, or `head(values; vS)` when a spread `sequence`
/// follows, as `apply` takes it.
pub(crate) fn print_call(
    output: &mut String,
    head: &str,
    values: &[ValueId],
    sequence: Option<ValueId>,
) {
    output.push_str(head);
    output.push('(');
    print_values(output, values);
    if let Some(sequence) = sequence {
        let _ = write!(output, "; v{}", sequence.0);
    }
    output.push(')');
}

/// Writes `dispatch.arity [N => bK, M+ => bL]`.
pub(crate) fn print_arity_dispatch(output: &mut String, methods: &[MethodEntry]) {
    output.push_str("dispatch.arity [");
    for (index, method) in methods.iter().enumerate() {
        if index != 0 {
            output.push_str(", ");
        }
        let _ = write!(
            output,
            "{} => b{}",
            arity_name(method.arity),
            method.target.0
        );
    }
    output.push(']');
}

/// Writes `dispatch.protocol mid=N missing="..."` or `dispatch.multi mid=N`.
pub(crate) fn print_forward_dispatch(output: &mut String, target: &DispatchTarget) {
    let _ = match target {
        DispatchTarget::Protocol { method_id, missing } => {
            write!(
                output,
                "dispatch.protocol mid={method_id} missing={missing:?}"
            )
        }
        DispatchTarget::Multi { method_id } => write!(output, "dispatch.multi mid={method_id}"),
    };
}
