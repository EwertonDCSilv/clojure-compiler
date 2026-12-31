//! Record factories (#1176): the functions that only build a record of their
//! parameters.
//!
//! `defrecord` defines `->R`, which the positional constructor `(R. …)` also
//! calls. Its lowering (ADR-0036) allocates the record with
//! `cljn_record_alloc` and the constant vector of its field keywords, fills
//! each field with `cljn_record_set_field`, in order, from the parameter of
//! the same position, and returns the record. A direct call of such a
//! function builds a fresh, immutable record whose field `i` is argument
//! `i`, with no other effect than the allocation. [`crate::replace_scalars`]
//! relies on that.
//!
//! A function is a factory only when its body has exactly that shape: one
//! fixed-arity method, whose parameters may first pass unchanged through
//! blocks of no instructions; then only constants, the allocation, one field
//! store per parameter in order, and the return of the record.

use crate::{
    Constant, Function, FunctionAbi, FunctionId, HeapConstant, InstructionKind, Module, PoolItem,
    Terminator, ValueId,
};
use std::collections::BTreeMap;

/// The runtime symbol that allocates a record.
const ALLOCATE: &str = "cljn_record_alloc";
/// The runtime symbol that fills a field of a fresh record.
const SET_FIELD: &str = "cljn_record_set_field";

/// The field keywords, by name and in field order, of every record factory
/// of `module`.
pub fn record_factories(module: &Module) -> BTreeMap<FunctionId, Vec<String>> {
    module
        .functions
        .iter()
        .enumerate()
        .filter_map(|(index, function)| {
            let fields = factory_fields(function, &module.constants)?;
            Some((FunctionId(index as u32), fields))
        })
        .collect()
}

/// The field keywords of `function` when it is a record factory, as the
/// module documentation defines one; `pool` holds its constants.
fn factory_fields(function: &Function, pool: &[HeapConstant]) -> Option<Vec<String>> {
    if function.abi != FunctionAbi::Tagged || !function.regions.is_empty() {
        return None;
    }
    let Terminator::ArityDispatch(methods) = &function.block(function.entry)?.terminator else {
        return None;
    };
    let [method] = &methods[..] else {
        return None;
    };
    if method.arity.variadic {
        return None;
    }
    let (body, parameters) = forwarded_body(function, method.target)?;
    let block = function.block(body)?;
    let mut loads: BTreeMap<ValueId, &InstructionKind> = BTreeMap::new();
    let mut record = None;
    let mut filled = 0;
    for instruction in &block.instructions {
        match (&instruction.kind, instruction.result) {
            (InstructionKind::LoadConstant(_) | InstructionKind::Constant(_), Some(value)) => {
                loads.insert(value, &instruction.kind);
            }
            (InstructionKind::RuntimeCall { symbol, arguments }, Some(value))
                if symbol == ALLOCATE && record.is_none() && arguments.len() == 2 =>
            {
                record = Some((value, arguments[1]));
            }
            (InstructionKind::RuntimeCall { symbol, arguments }, None) if symbol == SET_FIELD => {
                let (value, _) = record?;
                let expected = [value, *parameters.get(filled)?];
                let index = loads.get(arguments.get(1)?)?;
                let in_order = matches!(index, InstructionKind::Constant(Constant::Fixnum(i)) if *i == filled as i64);
                if arguments.len() != 3 || [arguments[0], arguments[2]] != expected || !in_order {
                    return None;
                }
                filled += 1;
            }
            _ => return None,
        }
    }
    let (value, keys) = record?;
    let returns = block.terminator == Terminator::Return(value);
    let fields = keyword_names(loads.get(&keys)?, pool)?;
    (returns && filled == parameters.len() && fields.len() == filled).then_some(fields)
}

/// The block where the method entered at `target` computes, after the
/// blocks without instructions that pass its parameters on unchanged, with
/// the parameters it receives.
fn forwarded_body(
    function: &Function,
    target: crate::BlockId,
) -> Option<(crate::BlockId, Vec<ValueId>)> {
    let mut block = function.block(target)?;
    let mut parameters: Vec<ValueId> = block.parameters.iter().map(|p| p.value).collect();
    while block.instructions.is_empty() {
        let Terminator::Branch { target, arguments } = &block.terminator else {
            break;
        };
        if *arguments != parameters {
            return None;
        }
        block = function.block(*target)?;
        parameters = block.parameters.iter().map(|p| p.value).collect();
    }
    Some((block.id, parameters))
}

/// The keyword names of the constant vector that `load` reads from `pool`.
fn keyword_names(load: &InstructionKind, pool: &[HeapConstant]) -> Option<Vec<String>> {
    let InstructionKind::LoadConstant(id) = load else {
        return None;
    };
    let HeapConstant::Vector(items) = pool.get(id.0 as usize)? else {
        return None;
    };
    items
        .iter()
        .map(|item| match item {
            PoolItem::Pooled(id) => match pool.get(id.0 as usize)? {
                HeapConstant::Keyword(name) => Some(name.clone()),
                _ => None,
            },
            PoolItem::Immediate(_) => None,
        })
        .collect()
}
