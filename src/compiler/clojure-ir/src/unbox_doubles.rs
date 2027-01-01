//! Unboxed doubles (#1488): arithmetic on proven doubles without a box per
//! operation.
//!
//! [`DoubleFlow`] finds the proven doubles of a function. This pass gives
//! each one the [`Representation::DoubleUnboxed`] representation and
//! rewrites the operations on them:
//! - `+`, `-`, `*`, `/`, `inc` and `dec` with a proven double result become
//!   [`InstructionKind::DoubleArith`];
//! - `<`, `<=`, `>` and `>=` with a proven double operand become
//!   [`InstructionKind::DoubleCompare`];
//! - each operand that is not a proven double is first converted by an
//!   [`InstructionKind::DoubleUnbox`] right before the operation, where the
//!   checked operation would have converted it, so a non-number throws at
//!   the same point with the same operator;
//! - a loaded double constant gets an unboxed constant right after it for its
//!   double uses; it keeps its load, which boxes a new double each time it
//!   runs, only when it also has an escaping use;
//! - a `(double x)`, the coercion of a `^double` hint (#1530), gets an
//!   [`InstructionKind::DoubleUnbox`] for `double` right after it for its
//!   double uses, which throws as the call does; the call stays only when
//!   its result also has an escaping use, and its unboxed companion then
//!   reads that result.
//!
//! A proven double with escaping uses gets one [`InstructionKind::DoubleBox`]
//! at its [`BoxSite`], and every escaping use reads the box.
//!
//! The pass runs before the root plan: the unboxed values need no root, and
//! the rewritten arithmetic and comparisons are no longer safepoints. A
//! function with exception regions keeps its tagged values; only its
//! divisions with a proven double operand call [`DIVIDE_DOUBLE`] (#1473).

use crate::double_flow::{
    block_parameters, is_ordering, BoxSite, DoubleFlow, DIVIDE, DIVIDE_DOUBLE,
};
use crate::{
    BinaryOp, Block, BlockId, Constant, DoubleCmp, DoubleOp, Effects, Function, HeapConstant,
    Instruction, InstructionKind, NumberOperator, Representation, Terminator, UnaryOp, ValueId,
};
use clojure_span::Span;
use std::collections::{BTreeMap, BTreeSet};

/// Effects of an operation whose slow path calls the runtime, which may
/// allocate, collect, and throw.
const SLOW_CALL: Effects = Effects::MAY_ALLOCATE
    .union(Effects::MAY_SAFEPOINT)
    .union(Effects::MAY_THROW);

/// Effects of a box, which allocates and may collect on its slow path.
const BOXING: Effects = Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT);

/// Rewrites the proven doubles of `function`, whose `LoadConstant`s index
/// `pool`, to unboxed doubles, as the module documentation describes.
/// Returns the number of rewritten operations.
pub fn unbox_doubles(function: &mut Function, pool: &[HeapConstant]) -> usize {
    let flow = DoubleFlow::new(function, pool);
    if !function.regions.is_empty() {
        rename_static_divisions(function, &flow);
        return 0;
    }
    if flow.doubles.is_empty() {
        return 0;
    }
    let mut rewriter = Rewriter::new(function, flow);
    for block in &mut function.blocks {
        rewriter.block(block);
    }
    function.representations.extend(rewriter.representations);
    for value in &rewriter.dropped {
        function.representations.remove(value);
    }
    rewriter.rewritten
}

/// Names [`DIVIDE_DOUBLE`] each division of `function` with a proven double
/// operand in `flow`, which keeps its tagged values: such a division follows
/// IEEE 754, as the JVM's `divide(double, Object)` does (#1473), where a
/// division of two values of unknown type throws for a zero divisor.
fn rename_static_divisions(function: &mut Function, flow: &DoubleFlow) {
    let instructions = function
        .blocks
        .iter_mut()
        .flat_map(|block| &mut block.instructions);
    for instruction in instructions {
        if let InstructionKind::RuntimeCall { symbol, arguments } = &mut instruction.kind {
            if symbol == DIVIDE && arguments.iter().any(|value| flow.is_double(*value)) {
                DIVIDE_DOUBLE.clone_into(symbol);
            }
        }
    }
}

/// An operation on doubles that a rewritten instruction becomes.
#[derive(Clone, Copy)]
enum Target {
    /// Arithmetic, with the operator that names a non-number operand.
    Arith(DoubleOp, NumberOperator),
    /// An ordering comparison, with its operator.
    Compare(DoubleCmp, NumberOperator),
}

/// The state of the rewrite of one function.
struct Rewriter {
    flow: DoubleFlow,
    /// The box site of each unboxed value with escaping uses.
    sites: BTreeMap<ValueId, BoxSite>,
    /// The box of each unboxed value with escaping uses.
    boxes: BTreeMap<ValueId, ValueId>,
    /// The unboxed companion of each loaded double constant and each
    /// `(double x)`.
    companions: BTreeMap<ValueId, ValueId>,
    /// The values with a companion and an escaping use, which keep their
    /// tagged definition.
    kept_tagged: BTreeSet<ValueId>,
    /// The parameters of every block, for the arguments of branch edges.
    parameters: BTreeMap<BlockId, Vec<ValueId>>,
    /// The boxes already emitted.
    emitted: BTreeSet<ValueId>,
    /// The loads of double constants removed.
    dropped: Vec<ValueId>,
    /// The representation of every new or changed value.
    representations: BTreeMap<ValueId, Representation>,
    /// The next unused value id.
    next: u32,
    /// The number of rewritten operations.
    rewritten: usize,
}

impl Rewriter {
    /// The rewriter of `function` with its proven doubles `flow`, with the
    /// ids of every box and unboxed constant already allocated, so that no
    /// block order can meet a use before its definition's id exists.
    fn new(function: &Function, flow: DoubleFlow) -> Self {
        let next = function.representations.keys().map(|v| v.0 + 1).max();
        let mut rewriter = Self {
            sites: flow.box_sites(function),
            boxes: BTreeMap::new(),
            companions: BTreeMap::new(),
            kept_tagged: flow.escaping_tagged(function),
            parameters: block_parameters(function),
            emitted: BTreeSet::new(),
            dropped: Vec::new(),
            representations: BTreeMap::new(),
            next: next.unwrap_or(0),
            rewritten: 0,
            flow,
        };
        for value in rewriter.sites.keys().copied().collect::<Vec<_>>() {
            let boxed = rewriter.fresh(Representation::HeapReference);
            rewriter.boxes.insert(value, boxed);
        }
        let tagged = rewriter
            .flow
            .constants
            .keys()
            .chain(rewriter.flow.conversions.keys());
        for value in tagged.copied().collect::<Vec<_>>() {
            let raw = rewriter.fresh(Representation::DoubleUnboxed);
            rewriter.companions.insert(value, raw);
        }
        let unboxed: Vec<ValueId> = rewriter.flow.doubles.iter().copied().collect();
        for value in unboxed.into_iter().filter(|v| rewriter.flow.is_unboxed(*v)) {
            rewriter
                .representations
                .insert(value, Representation::DoubleUnboxed);
        }
        rewriter
    }

    /// A new value of `representation`.
    fn fresh(&mut self, representation: Representation) -> ValueId {
        let value = ValueId(self.next);
        self.next += 1;
        self.representations.insert(value, representation);
        value
    }

    /// Rewrites `block`: its parameters, instructions, and terminator.
    fn block(&mut self, block: &mut Block) {
        let mut output = Vec::with_capacity(block.instructions.len());
        for parameter in &mut block.parameters {
            if self.flow.is_unboxed(parameter.value) {
                parameter.representation = Representation::DoubleUnboxed;
                self.box_after_definition(parameter.value, &mut output);
            }
        }
        for instruction in std::mem::take(&mut block.instructions) {
            self.instruction(block.id, instruction, &mut output);
        }
        let escaping = self
            .flow
            .escaping_terminator_operands(&self.parameters, &block.terminator);
        self.box_before_uses(block.id, &escaping, &mut output);
        self.terminator(&mut block.terminator);
        block.instructions = output;
    }

    /// Appends `instruction` of block `id`, rewritten, to `output`, with the
    /// boxes and unboxed constants it needs.
    fn instruction(
        &mut self,
        id: BlockId,
        mut instruction: Instruction,
        output: &mut Vec<Instruction>,
    ) {
        let (result, span) = (instruction.result, instruction.span);
        match target(&instruction.kind).filter(|_| self.flow.rewrites(&instruction.kind, result)) {
            Some(target) => self.rewrite(instruction, target, output),
            None if self.rewrites_copy(&instruction) => {
                instruction.kind.rewrite_operands(&self.companions);
                output.push(instruction);
            }
            None if self.drops(&instruction) => {
                self.dropped.extend(result);
            }
            None => {
                self.box_before_uses(id, &instruction.kind.operands(), output);
                instruction.kind.rewrite_operands(&self.boxes);
                output.push(instruction);
            }
        }
        let Some(result) = result else {
            return;
        };
        if let Some(&raw) = self.companions.get(&result) {
            output.push(self.companion(raw, result, span));
        }
        self.box_after_definition(result, output);
    }

    /// The definition of `raw`, the unboxed companion of `value`: the
    /// unboxed constant of a loaded double constant, or for `(double x)` the
    /// unboxed `x` when it is a proven double and otherwise the `DoubleUnbox`
    /// of `x`, or of the call's result when the call stays.
    fn companion(&self, raw: ValueId, value: ValueId, span: Option<Span>) -> Instruction {
        let unboxed = Representation::DoubleUnboxed;
        if let Some(&bits) = self.flow.constants.get(&value) {
            return pure(
                raw,
                InstructionKind::Constant(Constant::Double(bits)),
                unboxed,
            );
        }
        // INVARIANT: a value with a companion is a constant or a conversion.
        let argument = self.flow.conversions[&value];
        if let Some(&source) = self.companions.get(&argument) {
            return pure(raw, InstructionKind::Copy(source), unboxed);
        }
        if self.flow.is_unboxed(argument) {
            return pure(raw, InstructionKind::Copy(argument), unboxed);
        }
        let converted = if self.kept_tagged.contains(&value) {
            value
        } else {
            argument
        };
        Instruction {
            result: Some(raw),
            kind: InstructionKind::DoubleUnbox {
                op: NumberOperator::Double,
                value: converted,
            },
            representation: Some(unboxed),
            effects: SLOW_CALL,
            span,
        }
    }

    /// Whether `instruction` defines a value with a companion and no
    /// escaping use, a double constant load or a `(double x)`: the
    /// companion replaces it.
    fn drops(&self, instruction: &Instruction) -> bool {
        instruction.result.is_some_and(|value| {
            self.flow.has_companion(value) && !self.kept_tagged.contains(&value)
        })
    }

    /// Whether `instruction` is a copy of a proven double, which copies the
    /// unboxed value.
    fn rewrites_copy(&self, instruction: &Instruction) -> bool {
        matches!(instruction.kind, InstructionKind::Copy(_))
            && self.flow.rewrites(&instruction.kind, instruction.result)
    }

    /// Appends the operation on doubles `target` that replaces the
    /// arithmetic or comparison `instruction`, preceded by the conversions
    /// of its operands that are not proven doubles.
    fn rewrite(&mut self, instruction: Instruction, target: Target, output: &mut Vec<Instruction>) {
        let operator = match target {
            Target::Arith(_, operator) | Target::Compare(_, operator) => operator,
        };
        let mut operands: Vec<ValueId> = Vec::with_capacity(2);
        for value in instruction.kind.operands() {
            operands.push(self.unboxed_operand(value, operator, &instruction, output));
        }
        if operands.len() == 1 {
            // `inc` and `dec` add or subtract the constant 1.0.
            let one = self.fresh(Representation::DoubleUnboxed);
            let constant = InstructionKind::Constant(Constant::Double(1.0_f64.to_bits()));
            output.push(pure(one, constant, Representation::DoubleUnboxed));
            operands.push(one);
        }
        let (left, right) = (operands[0], operands[1]);
        let (kind, representation, effects) = match target {
            Target::Arith(op, _) => {
                let kind = InstructionKind::DoubleArith { op, left, right };
                (kind, Representation::DoubleUnboxed, Effects::none())
            }
            Target::Compare(op, _) => {
                let kind = InstructionKind::DoubleCompare { op, left, right };
                (kind, Representation::BooleanImmediate, Effects::none())
            }
        };
        if let Some(result) = instruction.result {
            self.representations.insert(result, representation);
        }
        output.push(Instruction {
            kind,
            representation: Some(representation),
            effects,
            ..instruction
        });
        self.rewritten += 1;
    }

    /// The unboxed operand for `value` of the rewritten `instruction`: the
    /// value itself or its unboxed constant when it is a proven double,
    /// otherwise a new conversion appended to `output`.
    fn unboxed_operand(
        &mut self,
        value: ValueId,
        operator: NumberOperator,
        instruction: &Instruction,
        output: &mut Vec<Instruction>,
    ) -> ValueId {
        if let Some(&raw) = self.companions.get(&value) {
            return raw;
        }
        if self.flow.is_unboxed(value) {
            return value;
        }
        let raw = self.fresh(Representation::DoubleUnboxed);
        output.push(Instruction {
            result: Some(raw),
            kind: InstructionKind::DoubleUnbox {
                op: operator,
                value,
            },
            representation: Some(Representation::DoubleUnboxed),
            effects: SLOW_CALL,
            span: instruction.span,
        });
        raw
    }

    /// Appends the box of `value` when its site is right after its
    /// definition.
    fn box_after_definition(&mut self, value: ValueId, output: &mut Vec<Instruction>) {
        if self.sites.get(&value) == Some(&BoxSite::AfterDefinition) {
            self.emit_box(value, output);
        }
    }

    /// Appends, before uses of `operands` in block `id`, the box of each
    /// whose site is that block and whose box is not emitted yet.
    fn box_before_uses(
        &mut self,
        id: BlockId,
        operands: &[ValueId],
        output: &mut Vec<Instruction>,
    ) {
        for &value in operands {
            if self.sites.get(&value) == Some(&BoxSite::InBlock(id)) {
                self.emit_box(value, output);
            }
        }
    }

    /// Appends the box of `value` unless it is emitted already.
    fn emit_box(&mut self, value: ValueId, output: &mut Vec<Instruction>) {
        if !self.emitted.insert(value) {
            return;
        }
        // INVARIANT: `new` allocated a box for every value with a site.
        let boxed = self.boxes[&value];
        output.push(Instruction {
            result: Some(boxed),
            kind: InstructionKind::DoubleBox(value),
            representation: Some(Representation::HeapReference),
            effects: BOXING,
            span: None,
        });
    }

    /// Rewrites the operands of `terminator`: the argument of a branch edge
    /// to a proven double parameter is unboxed, every other use of an
    /// unboxed value reads its box.
    fn terminator(&self, terminator: &mut Terminator) {
        let edges: Vec<Vec<ValueId>> = terminator
            .argument_edges()
            .into_iter()
            .map(|(target, arguments)| self.edge_arguments(target, arguments))
            .collect();
        match terminator {
            Terminator::CondBranch { condition, .. } => {
                *condition = self.boxes.get(condition).copied().unwrap_or(*condition);
            }
            Terminator::Branch { .. } => {}
            _ => terminator.rewrite_operands(&self.boxes),
        }
        set_edge_arguments(terminator, edges);
    }

    /// The `arguments` of a branch edge to `target`, each the unboxed value
    /// for a proven double parameter and the box of an unboxed value for
    /// any other parameter.
    fn edge_arguments(&self, target: BlockId, arguments: &[ValueId]) -> Vec<ValueId> {
        let parameters = self.parameters.get(&target).map_or(&[][..], Vec::as_slice);
        parameters
            .iter()
            .zip(arguments)
            .map(|(parameter, &argument)| {
                let map = if self.flow.doubles.contains(parameter) {
                    &self.companions
                } else {
                    &self.boxes
                };
                map.get(&argument).copied().unwrap_or(argument)
            })
            .collect()
    }
}

/// The operation on doubles that `kind` becomes when rewritten.
fn target(kind: &InstructionKind) -> Option<Target> {
    use NumberOperator as N;
    Some(match kind {
        InstructionKind::Binary { op, .. } if is_ordering(*op) => {
            let (cmp, operator) = match op {
                BinaryOp::LessThan => (DoubleCmp::LessThan, N::LessThan),
                BinaryOp::LessThanOrEqual => (DoubleCmp::LessThanOrEqual, N::LessThanOrEqual),
                BinaryOp::GreaterThan => (DoubleCmp::GreaterThan, N::GreaterThan),
                _ => (DoubleCmp::GreaterThanOrEqual, N::GreaterThanOrEqual),
            };
            Target::Compare(cmp, operator)
        }
        InstructionKind::Binary {
            op: BinaryOp::Add, ..
        } => Target::Arith(DoubleOp::Add, N::Add),
        InstructionKind::Binary {
            op: BinaryOp::Sub, ..
        } => Target::Arith(DoubleOp::Sub, N::Sub),
        InstructionKind::Binary {
            op: BinaryOp::Mul, ..
        } => Target::Arith(DoubleOp::Mul, N::Mul),
        InstructionKind::Unary {
            op: UnaryOp::Inc, ..
        } => Target::Arith(DoubleOp::Add, N::Inc),
        InstructionKind::Unary {
            op: UnaryOp::Dec, ..
        } => Target::Arith(DoubleOp::Sub, N::Dec),
        InstructionKind::RuntimeCall { symbol, .. } if symbol == DIVIDE => {
            Target::Arith(DoubleOp::Div, N::Div)
        }
        _ => return None,
    })
}

/// A pure instruction that defines `result` of `representation`.
fn pure(result: ValueId, kind: InstructionKind, representation: Representation) -> Instruction {
    Instruction {
        result: Some(result),
        kind,
        representation: Some(representation),
        effects: Effects::none(),
        span: None,
    }
}

/// Replaces the arguments of each branch edge of `terminator`, in edge
/// order, with `arguments`.
fn set_edge_arguments(terminator: &mut Terminator, arguments: Vec<Vec<ValueId>>) {
    let mut arguments = arguments.into_iter();
    match terminator {
        Terminator::Branch {
            arguments: edge, ..
        } => {
            *edge = arguments.next().unwrap_or_default();
        }
        Terminator::CondBranch {
            then_arguments,
            else_arguments,
            ..
        } => {
            *then_arguments = arguments.next().unwrap_or_default();
            *else_arguments = arguments.next().unwrap_or_default();
        }
        _ => {}
    }
}

#[cfg(test)]
#[path = "../tests/unit/unbox_doubles/mod.rs"]
mod tests;
