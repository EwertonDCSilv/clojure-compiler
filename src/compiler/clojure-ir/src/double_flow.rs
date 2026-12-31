//! Which values of a function are doubles, and where their boxes go (#1488).
//!
//! A value is *proven double* when every value it can hold at run time is a
//! boxed double:
//! - a loaded double constant of the module pool;
//! - the result of `+`, `-`, `*`, `/`, `inc` or `dec` with a proven double
//!   operand: when that operation returns, its result is a double, since
//!   the runtime converts both operands with `num_to_double`;
//! - the result of `(double x)`, the coercion of a `^double` hint (#1530):
//!   when that call returns, its result is a double;
//! - a copy of a proven double;
//! - a block parameter that every incoming branch edge fills with a proven
//!   double.
//!
//! The set is the greatest fixed point of these rules: it starts from every
//! candidate and drops a value whose rule fails until none does, so a loop
//! parameter whose only other input is its own update stays a double. The
//! entry block and every block that a non-branch edge enters keep their
//! parameters tagged.
//!
//! A use of a proven double *escapes* unless it is an operand of an operation
//! [`crate::unbox_doubles()`] rewrites to unboxed doubles, or an argument of a
//! branch edge to a proven double parameter. A value with escaping uses gets
//! one box: in the only block of its escaping uses when that block is not in
//! a loop that excludes the definition, otherwise right after the definition.
//! Either way no path boxes it more often than its definition runs, which is
//! how often the checked operation boxed it before.
//!
//! A loaded constant and a `(double x)` stay tagged values with an unboxed
//! companion for their double uses: they box nothing new, since `double`
//! returns a double argument itself. Such a value keeps its tagged
//! definition only when it has an escaping use; the escaping uses of a kept
//! `(double x)` include `x`.

use crate::{
    BinaryOp, BlockId, Function, HeapConstant, InstructionKind, Representation, Terminator,
    UnaryOp, ValueId,
};
use std::collections::{BTreeMap, BTreeSet};

/// The runtime symbol of `/`, the only double operation lowered as a call.
pub(crate) const DIVIDE: &str = "cljn_div";

/// The runtime symbol of `(double x)`, which returns a double or throws: the
/// coercion of a `^double` hint (#1530).
pub(crate) const DOUBLE_OF: &str = "cljn_double";

/// The runtime symbol of `/` with a statically double operand (#1473),
/// which follows IEEE 754 for a zero divisor.
pub const DIVIDE_DOUBLE: &str = "cljn_div_double";

/// The proven doubles of one function.
pub(crate) struct DoubleFlow {
    /// Every proven double.
    pub(crate) doubles: BTreeSet<ValueId>,
    /// The IEEE-754 bits of each proven double that is a loaded pool
    /// constant: it stays tagged, and an unboxed constant serves its double
    /// uses.
    pub(crate) constants: BTreeMap<ValueId, u64>,
    /// The argument of each proven double that is a `(double x)`: it stays
    /// tagged, and an unboxed conversion serves its double uses.
    pub(crate) conversions: BTreeMap<ValueId, ValueId>,
    /// The unboxed fixnums, which no rewritten operation reads.
    raw_fixnums: BTreeSet<ValueId>,
}

/// How a candidate value is proven double.
enum Rule {
    /// Always: the double constant of these IEEE-754 bits.
    Always(u64),
    /// When any of the values is.
    Any(Vec<ValueId>),
    /// When every one of the values is.
    All(Vec<ValueId>),
    /// Always: the `(double x)` of this argument.
    Converted(ValueId),
}

/// Where the box of a proven double with escaping uses goes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BoxSite {
    /// Right after its definition: at the start of the block of a parameter.
    AfterDefinition,
    /// Before its first escaping use in this block, which holds them all.
    InBlock(BlockId),
}

impl DoubleFlow {
    /// The proven doubles of `function`, whose `LoadConstant`s index `pool`.
    pub(crate) fn new(function: &Function, pool: &[HeapConstant]) -> Self {
        let mut rules = instruction_rules(function, pool);
        rules.extend(parameter_rules(function));
        let constants = rules
            .iter()
            .filter_map(|(value, rule)| match rule {
                Rule::Always(bits) => Some((*value, *bits)),
                _ => None,
            })
            .collect();
        let conversions = rules
            .iter()
            .filter_map(|(value, rule)| match rule {
                Rule::Converted(argument) => Some((*value, *argument)),
                _ => None,
            })
            .collect();
        let raw_fixnums: BTreeSet<ValueId> = function
            .representations
            .iter()
            .filter(|(_, representation)| **representation == Representation::FixnumUnboxed)
            .map(|(value, _)| *value)
            .collect();
        rules.retain(|_, rule| !reads_any(rule, &raw_fixnums));
        let mut doubles: BTreeSet<ValueId> = rules.keys().copied().collect();
        loop {
            let failed: Vec<ValueId> = doubles
                .iter()
                .filter(|value| !holds(&rules[value], &doubles))
                .copied()
                .collect();
            if failed.is_empty() {
                return Self {
                    doubles,
                    constants,
                    conversions,
                    raw_fixnums,
                };
            }
            for value in failed {
                doubles.remove(&value);
            }
        }
    }

    /// Whether `value` is a proven double, a pool constant included.
    pub(crate) fn is_double(&self, value: ValueId) -> bool {
        self.doubles.contains(&value)
    }

    /// Whether `value` is a proven double that is not a pool constant or a
    /// `(double x)`: its own definition becomes unboxed.
    pub(crate) fn is_unboxed(&self, value: ValueId) -> bool {
        self.doubles.contains(&value) && !self.has_companion(value)
    }

    /// Whether `value` is a proven double that stays tagged with an unboxed
    /// companion: a pool constant or a `(double x)`.
    pub(crate) fn has_companion(&self, value: ValueId) -> bool {
        self.constants.contains_key(&value) || self.conversions.contains_key(&value)
    }

    /// Whether `kind` is rewritten to an operation on unboxed doubles when
    /// it defines `result`: arithmetic with a proven double result, a copy
    /// of one, or an ordering comparison with a proven double operand.
    pub(crate) fn rewrites(&self, kind: &InstructionKind, result: Option<ValueId>) -> bool {
        let defines_double = result.is_some_and(|value| self.doubles.contains(&value));
        match kind {
            InstructionKind::Binary { op, left, right } if is_ordering(*op) => {
                let raw = self.raw_fixnums.contains(left) || self.raw_fixnums.contains(right);
                !raw && (self.doubles.contains(left) || self.doubles.contains(right))
            }
            InstructionKind::Binary { .. }
            | InstructionKind::Unary { .. }
            | InstructionKind::Copy(_)
            | InstructionKind::RuntimeCall { .. } => defines_double,
            _ => false,
        }
    }

    /// The box site of every unboxed value of `function` with an escaping
    /// use, as the module documentation places it.
    pub(crate) fn box_sites(&self, function: &Function) -> BTreeMap<ValueId, BoxSite> {
        let definitions = definition_blocks(function);
        self.escaping_uses(function)
            .into_iter()
            .filter(|(value, _)| self.is_unboxed(*value))
            .map(|(value, blocks)| {
                let site = match blocks.iter().collect::<Vec<_>>()[..] {
                    [only] if !in_loop_without(function, *only, definitions[&value]) => {
                        BoxSite::InBlock(*only)
                    }
                    _ => BoxSite::AfterDefinition,
                };
                (value, site)
            })
            .collect()
    }

    /// The proven doubles of `function` with a companion and an escaping
    /// use, which keep their tagged definition: the others lose it, a load
    /// that boxes a new double each time it runs or a `double` call.
    pub(crate) fn escaping_tagged(&self, function: &Function) -> BTreeSet<ValueId> {
        self.escaping_uses(function)
            .into_keys()
            .filter(|value| self.has_companion(*value))
            .collect()
    }

    /// The blocks of the escaping uses of every value of `function` that has
    /// one: an operand of an instruction that is not rewritten, or an
    /// escaping operand of a terminator.
    fn escaping_uses(&self, function: &Function) -> BTreeMap<ValueId, BTreeSet<BlockId>> {
        let parameters = block_parameters(function);
        let mut uses: BTreeMap<ValueId, BTreeSet<BlockId>> = BTreeMap::new();
        for block in &function.blocks {
            for instruction in &block.instructions {
                if !self.rewrites(&instruction.kind, instruction.result) {
                    for value in instruction.kind.operands() {
                        uses.entry(value).or_default().insert(block.id);
                    }
                }
            }
            for value in self.escaping_terminator_operands(&parameters, &block.terminator) {
                uses.entry(value).or_default().insert(block.id);
            }
        }
        self.add_kept_conversion_arguments(function, &mut uses);
        uses
    }

    /// Adds to `uses` the argument of each `(double x)` of `function` that
    /// has an escaping use, which keeps its call; repeats while a newly kept
    /// call is itself the argument of another.
    fn add_kept_conversion_arguments(
        &self,
        function: &Function,
        uses: &mut BTreeMap<ValueId, BTreeSet<BlockId>>,
    ) {
        // INVARIANT: every conversion is an instruction result of `function`,
        // so `definitions` holds it.
        let definitions = definition_blocks(function);
        loop {
            let added: Vec<(ValueId, BlockId)> = self
                .conversions
                .iter()
                .filter(|(value, argument)| {
                    uses.contains_key(value)
                        && !uses
                            .get(argument)
                            .is_some_and(|blocks| blocks.contains(&definitions[value]))
                })
                .map(|(value, argument)| (*argument, definitions[value]))
                .collect();
            if added.is_empty() {
                return;
            }
            for (argument, block) in added {
                uses.entry(argument).or_default().insert(block);
            }
        }
    }

    /// The operands of `terminator` that escape: its condition or returned
    /// or thrown value, and each argument of a branch edge whose parameter
    /// is not a proven double. `parameters` holds every block's parameters.
    pub(crate) fn escaping_terminator_operands(
        &self,
        parameters: &BTreeMap<BlockId, Vec<ValueId>>,
        terminator: &Terminator,
    ) -> Vec<ValueId> {
        let mut escaping = match terminator {
            Terminator::CondBranch { condition, .. } => vec![*condition],
            Terminator::Branch { .. } => Vec::new(),
            other => other.operands(),
        };
        for (target, arguments) in terminator.argument_edges() {
            let targets = parameters.get(&target).map_or(&[][..], Vec::as_slice);
            for (parameter, argument) in targets.iter().zip(arguments) {
                if !self.doubles.contains(parameter) {
                    escaping.push(*argument);
                }
            }
        }
        escaping
    }
}

/// Whether `op` is an ordering comparison, which compares doubles inline.
pub(crate) fn is_ordering(op: BinaryOp) -> bool {
    matches!(
        op,
        BinaryOp::LessThan
            | BinaryOp::LessThanOrEqual
            | BinaryOp::GreaterThan
            | BinaryOp::GreaterThanOrEqual
    )
}

/// Whether `rule` reads one of `values`.
fn reads_any(rule: &Rule, values: &BTreeSet<ValueId>) -> bool {
    match rule {
        Rule::Always(_) => false,
        Rule::Converted(argument) => values.contains(argument),
        Rule::Any(read) | Rule::All(read) => read.iter().any(|value| values.contains(value)),
    }
}

/// Whether `rule` holds when `doubles` are the proven doubles.
fn holds(rule: &Rule, doubles: &BTreeSet<ValueId>) -> bool {
    match rule {
        Rule::Always(_) | Rule::Converted(_) => true,
        Rule::Any(values) => values.iter().any(|value| doubles.contains(value)),
        Rule::All(values) => values.iter().all(|value| doubles.contains(value)),
    }
}

/// The rule of every instruction result that may be a double.
fn instruction_rules(function: &Function, pool: &[HeapConstant]) -> BTreeMap<ValueId, Rule> {
    let mut rules = BTreeMap::new();
    for instruction in function.blocks.iter().flat_map(|block| &block.instructions) {
        let Some(result) = instruction.result else {
            continue;
        };
        let rule = match &instruction.kind {
            InstructionKind::LoadConstant(id) => match pool.get(id.0 as usize) {
                Some(HeapConstant::Float(bits)) => Rule::Always(*bits),
                _ => continue,
            },
            InstructionKind::Binary {
                op: BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul,
                left,
                right,
            } => Rule::Any(vec![*left, *right]),
            InstructionKind::Unary {
                op: UnaryOp::Inc | UnaryOp::Dec,
                value,
            } => Rule::Any(vec![*value]),
            InstructionKind::RuntimeCall { symbol, arguments }
                if symbol == DIVIDE && arguments.len() == 2 =>
            {
                Rule::Any(arguments.clone())
            }
            InstructionKind::RuntimeCall { symbol, arguments }
                if symbol == DOUBLE_OF && arguments.len() == 1 =>
            {
                Rule::Converted(arguments[0])
            }
            InstructionKind::Copy(value) => Rule::All(vec![*value]),
            _ => continue,
        };
        rules.insert(result, rule);
    }
    rules
}

/// The rule of every parameter of a block that only branch edges enter:
/// all its incoming arguments.
fn parameter_rules(function: &Function) -> BTreeMap<ValueId, Rule> {
    let mut incoming: BTreeMap<ValueId, Vec<ValueId>> = BTreeMap::new();
    let mut excluded: BTreeSet<BlockId> = BTreeSet::from([function.entry]);
    for block in &function.blocks {
        let edges = block.terminator.argument_edges();
        let branched: BTreeSet<BlockId> = edges.iter().map(|(target, _)| *target).collect();
        excluded.extend(
            block
                .terminator
                .successors()
                .into_iter()
                .filter(|target| !branched.contains(target)),
        );
        for (target, arguments) in edges {
            let Some(target) = function.block(target) else {
                continue;
            };
            for (parameter, argument) in target.parameters.iter().zip(arguments) {
                incoming.entry(parameter.value).or_default().push(*argument);
            }
        }
    }
    function
        .blocks
        .iter()
        .filter(|block| !excluded.contains(&block.id))
        .flat_map(|block| &block.parameters)
        .filter_map(|parameter| {
            let values = incoming.remove(&parameter.value)?;
            Some((parameter.value, Rule::All(values)))
        })
        .collect()
}

/// The parameters of every block of `function`, in order.
pub(crate) fn block_parameters(function: &Function) -> BTreeMap<BlockId, Vec<ValueId>> {
    function
        .blocks
        .iter()
        .map(|block| {
            let values = block.parameters.iter().map(|p| p.value).collect();
            (block.id, values)
        })
        .collect()
}

/// The block that defines each value of `function`.
pub(crate) fn definition_blocks(function: &Function) -> BTreeMap<ValueId, BlockId> {
    let mut blocks = BTreeMap::new();
    for block in &function.blocks {
        let parameters = block.parameters.iter().map(|parameter| parameter.value);
        let results = block.instructions.iter().filter_map(|i| i.result);
        for value in parameters.chain(results) {
            blocks.insert(value, block.id);
        }
    }
    blocks
}

/// Whether `block` lies on a cycle that does not pass through `avoid`.
/// O(blocks + edges).
pub(crate) fn in_loop_without(function: &Function, block: BlockId, avoid: BlockId) -> bool {
    if block == avoid {
        return false;
    }
    let successors = |id: BlockId| {
        function
            .block(id)
            .map_or_else(Vec::new, |block| block.terminator.successors())
    };
    let mut seen = BTreeSet::new();
    let mut pending = successors(block);
    while let Some(next) = pending.pop() {
        if next == block {
            return true;
        }
        if next != avoid && seen.insert(next) {
            pending.extend(successors(next));
        }
    }
    false
}
