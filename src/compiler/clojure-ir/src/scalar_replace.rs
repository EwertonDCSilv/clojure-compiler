//! Escape analysis and scalar replacement of fresh tuples and records
//! (#1176).
//!
//! Two instructions build a fresh, immutable object of known contents:
//! - `VectorOf`, a vector of its items;
//! - a direct call of a record factory ([`crate::record_factories`]), a
//!   record whose field `i` is argument `i`.
//!
//! A use of such an object *reads* it when it is:
//! - `nth` (inline, `cljn_nth`, or the vector called as a function) at a
//!   constant index within the vector, which is that item;
//! - `cljn_nth_or` at a constant index, which is the item or, past the end,
//!   the default;
//! - `count` (inline or `cljn_count`), which is the number of items;
//! - `cljn_get_keyword` of a record with the constant keyword of a field,
//!   which is that field's value.
//!
//! The object must appear only in the object position of a read. Every other
//! use *escapes*: an argument of any other call, an item of a collection, a
//! capture of a closure, a `def`, a returned or thrown value, or an argument
//! of a branch edge.
//!
//! Because the object is immutable, every read is replaced by its value,
//! whether the object escapes or not. Then:
//! - an object without escaping uses is not built at all;
//! - an object whose escaping uses all lie in one later block, outside any
//!   loop that excludes its definition, is built there instead, right before
//!   the first of them, so that the other paths do not allocate it.
//!
//! The pass runs before the root plan. A function with exception regions is
//! left unchanged.

use crate::double_flow::{definition_blocks, in_loop_without};
use crate::{
    BlockId, Constant, Effects, Function, FunctionId, HeapConstant, InlineOp, Instruction,
    InstructionKind, Representation, ValueId,
};
use std::collections::{BTreeMap, BTreeSet};

/// The contents of a fresh object.
enum Contents {
    /// A vector of these items.
    Vector(Vec<ValueId>),
    /// A record of these field keywords and values, in field order.
    Record(Vec<String>, Vec<ValueId>),
}

/// What a read of a fresh object yields.
enum Read {
    /// This value.
    Value(ValueId),
    /// The item count, a fixnum.
    Count(i64),
}

/// The constants of a function that reads may use as indices or keys.
#[derive(Default)]
struct Literals {
    /// The fixnum constants.
    fixnums: BTreeMap<ValueId, i64>,
    /// The loaded keyword constants, by name.
    keywords: BTreeMap<ValueId, String>,
}

/// Replaces the reads of the fresh objects of `function`, then drops or
/// sinks their construction, as the module documentation describes.
/// `pool` holds the module's constants and `factories` its record factories.
/// Returns the number of objects no longer built, or built later.
pub fn replace_scalars(
    function: &mut Function,
    pool: &[HeapConstant],
    factories: &BTreeMap<FunctionId, Vec<String>>,
) -> usize {
    if !function.regions.is_empty() {
        return 0;
    }
    let literals = literals(function, pool);
    let mut changed = 0;
    // Each round changes one object and starts again, since replacing its
    // reads changes the contents and uses of the others. A round that
    // changes nothing ends the pass; every change removes reads or moves an
    // object into the block of its uses, so the rounds terminate.
    'rounds: loop {
        for (object, contents) in fresh_objects(function, factories) {
            let (reads, escapes) = classify_uses(function, object, &contents, &literals);
            let read = !reads.is_empty();
            apply_reads(function, &reads);
            let placed = place_object(function, object, &escapes);
            changed += usize::from(placed);
            if read || placed {
                continue 'rounds;
            }
        }
        return changed;
    }
}

/// The fixnum and keyword constants of `function`.
fn literals(function: &Function, pool: &[HeapConstant]) -> Literals {
    let mut literals = Literals::default();
    for instruction in function.blocks.iter().flat_map(|b| &b.instructions) {
        let Some(result) = instruction.result else {
            continue;
        };
        match &instruction.kind {
            InstructionKind::Constant(Constant::Fixnum(value)) => {
                literals.fixnums.insert(result, *value);
            }
            InstructionKind::LoadConstant(id) => {
                if let Some(HeapConstant::Keyword(name)) = pool.get(id.0 as usize) {
                    literals.keywords.insert(result, name.clone());
                }
            }
            _ => {}
        }
    }
    literals
}

/// The fresh objects of `function`, by result, with their contents.
fn fresh_objects(
    function: &Function,
    factories: &BTreeMap<FunctionId, Vec<String>>,
) -> Vec<(ValueId, Contents)> {
    let mut objects = Vec::new();
    for instruction in function.blocks.iter().flat_map(|b| &b.instructions) {
        let Some(result) = instruction.result else {
            continue;
        };
        let contents = match &instruction.kind {
            InstructionKind::VectorOf { items } => Contents::Vector(items.clone()),
            InstructionKind::Call { callee, arguments } => match factories.get(callee) {
                Some(fields) if fields.len() == arguments.len() => {
                    Contents::Record(fields.clone(), arguments.clone())
                }
                _ => continue,
            },
            _ => continue,
        };
        objects.push((result, contents));
    }
    objects
}

/// The reads of `object`, by the result they define, and the blocks of its
/// escaping uses, in block order with the index of the first use in each.
fn classify_uses(
    function: &Function,
    object: ValueId,
    contents: &Contents,
    literals: &Literals,
) -> (BTreeMap<ValueId, Read>, BTreeMap<BlockId, usize>) {
    let mut reads = BTreeMap::new();
    let mut escapes = BTreeMap::new();
    for block in &function.blocks {
        for (index, instruction) in block.instructions.iter().enumerate() {
            if !instruction.kind.operands().contains(&object) {
                continue;
            }
            match (
                read_of(&instruction.kind, object, contents, literals),
                instruction.result,
            ) {
                (Some(read), Some(result)) => {
                    reads.insert(result, read);
                }
                _ => {
                    escapes.entry(block.id).or_insert(index);
                }
            }
        }
        if block.terminator.operands().contains(&object) {
            escapes.entry(block.id).or_insert(block.instructions.len());
        }
    }
    (reads, escapes)
}

/// What `kind` yields when it reads `object` of `contents`; `None` when the
/// use escapes.
fn read_of(
    kind: &InstructionKind,
    object: ValueId,
    contents: &Contents,
    literals: &Literals,
) -> Option<Read> {
    let operands = kind.operands();
    let (first, rest) = operands.split_first()?;
    if *first != object || rest.contains(&object) {
        return None;
    }
    match (kind, contents) {
        (InstructionKind::RuntimeCall { symbol, arguments }, Contents::Record(fields, values))
            if symbol == "cljn_get_keyword" && arguments.len() == 2 =>
        {
            let name = literals.keywords.get(&arguments[1])?;
            let position = fields.iter().position(|field| field == name)?;
            Some(Read::Value(values[position]))
        }
        (_, Contents::Vector(items)) => vector_read(kind, items, literals),
        _ => None,
    }
}

/// What `kind` yields when it reads a fresh vector of `items`.
fn vector_read(kind: &InstructionKind, items: &[ValueId], literals: &Literals) -> Option<Read> {
    let item = |index: &ValueId| {
        let index = usize::try_from(*literals.fixnums.get(index)?).ok()?;
        items.get(index).copied()
    };
    match kind {
        InstructionKind::InlineCall {
            op: InlineOp::Nth,
            arguments,
        } => item(arguments.get(1)?).map(Read::Value),
        InstructionKind::CallValue { arguments, .. } if arguments.len() == 1 => {
            item(&arguments[0]).map(Read::Value)
        }
        InstructionKind::InlineCall {
            op: InlineOp::Count,
            ..
        } => Some(Read::Count(items.len() as i64)),
        InstructionKind::RuntimeCall { symbol, arguments } => {
            match (symbol.as_str(), &arguments[..]) {
                ("cljn_nth", [_, index]) => item(index).map(Read::Value),
                ("cljn_count", [_]) => Some(Read::Count(items.len() as i64)),
                ("cljn_nth_or", [_, index, default]) => {
                    // A constant index outside the vector yields the default.
                    literals.fixnums.get(index)?;
                    Some(Read::Value(item(index).unwrap_or(*default)))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// Replaces every read of `reads`: a value read by that value, a count by
/// its constant.
fn apply_reads(function: &mut Function, reads: &BTreeMap<ValueId, Read>) {
    if reads.is_empty() {
        return;
    }
    let mut replacements = BTreeMap::new();
    let mut removed = BTreeSet::new();
    for block in &mut function.blocks {
        for instruction in &mut block.instructions {
            let Some(result) = instruction.result else {
                continue;
            };
            match reads.get(&result) {
                Some(Read::Value(value)) => {
                    replacements.insert(result, *value);
                    removed.insert(result);
                }
                Some(Read::Count(count)) => {
                    *instruction = fixnum(result, *count);
                    function
                        .representations
                        .insert(result, Representation::FixnumTagged);
                }
                None => {}
            }
        }
        block
            .instructions
            .retain(|i| !i.result.is_some_and(|r| removed.contains(&r)));
    }
    for value in &removed {
        function.representations.remove(value);
    }
    for block in &mut function.blocks {
        for instruction in &mut block.instructions {
            instruction.kind.rewrite_operands(&replacements);
        }
        block.terminator.rewrite_operands(&replacements);
    }
}

/// Drops the construction of `object` when it has no escaping use, or sinks
/// it into the only block of its escaping uses, `escapes`, right before the
/// first of them, when that block lies after its definition and outside any
/// loop that excludes it. Returns whether the construction moved or went.
fn place_object(
    function: &mut Function,
    object: ValueId,
    escapes: &BTreeMap<BlockId, usize>,
) -> bool {
    let definitions = definition_blocks(function);
    let Some(&home) = definitions.get(&object) else {
        return false;
    };
    let target = match escapes.iter().collect::<Vec<_>>()[..] {
        [] => None,
        [(&block, &index)] if block != home && !in_loop_without(function, block, home) => {
            Some((block, index))
        }
        _ => return false,
    };
    let Some(instruction) = take_definition(function, home, object) else {
        return false;
    };
    match target {
        Some((block, index)) => {
            if let Some(block) = function.block_mut(block) {
                block.instructions.insert(index, instruction);
            }
        }
        None => {
            function.representations.remove(&object);
        }
    }
    true
}

/// Removes and returns the instruction of block `home` that defines `value`.
fn take_definition(function: &mut Function, home: BlockId, value: ValueId) -> Option<Instruction> {
    let block = function.block_mut(home)?;
    let index = block
        .instructions
        .iter()
        .position(|i| i.result == Some(value))?;
    Some(block.instructions.remove(index))
}

/// The pure fixnum constant `value` that defines `result`.
fn fixnum(result: ValueId, value: i64) -> Instruction {
    Instruction {
        result: Some(result),
        kind: InstructionKind::Constant(Constant::Fixnum(value)),
        representation: Some(Representation::FixnumTagged),
        effects: Effects::none(),
        span: None,
    }
}

#[cfg(test)]
#[path = "../tests/unit/scalar_replace/mod.rs"]
mod tests;
