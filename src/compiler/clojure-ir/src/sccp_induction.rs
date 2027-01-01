//! Derived induction variables for the SCCP (#1528).
//!
//! A *derived induction* is a pair of parameters of one block, a counter `i`
//! and a value `j`, such that `j = k·i` for a fixnum constant `k` on every
//! entry of the block (*Engineering a Compiler*, 2nd ed., §10.7.2). Every
//! incoming edge keeps the relation in one of two ways:
//!
//! - a *base* edge passes `(* k a)` for `j` where it passes `a` for `i`, or the
//!   fixnum constants `k·c` and `c`;
//! - a *step* edge passes `(+ i s)` for `i` and `(+ j k·s)` for `j`, with `s`
//!   a fixnum constant, as an `inc`, `dec`, `+` or `-` of the parameters
//!   themselves.
//!
//! The relation holds on the values, not just on their facts: checked
//! arithmetic either gives the exact result or throws, so `j` is exactly `k`
//! times `i` whenever the block runs. Where a branch narrows the interval of a
//! fixnum `i`, as the loop test does in the loop body, [`refine`] narrows `j`
//! to `k` times it. Without it the SCCP widens the interval of `j` like that
//! of any loop parameter, and cannot prove its step free of overflow.
//! [`crate::strength_reduce`] builds such pairs out of the products of a
//! counter.

use crate::facts::{Fact, Interval, TypeSet};
use crate::{BinaryOp, Constant, Function, InstructionKind, UnaryOp, ValueId};
use std::collections::BTreeMap;

/// One derived induction: `value = scale · counter` on every entry of the
/// block whose parameters they are.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Derived {
    /// The derived parameter `j`.
    pub(crate) value: ValueId,
    /// The counter parameter `i`.
    pub(crate) counter: ValueId,
    /// The constant `k`, neither 0 nor 1.
    pub(crate) scale: i64,
}

/// The definitions of the instruction results of a function.
pub(crate) type Definitions<'f> = BTreeMap<ValueId, &'f InstructionKind>;

/// The derived inductions among the parameters of each block of `function`
/// whose incoming edges all pass arguments. O(blocks × parameters² × edges).
pub(crate) fn derived_inductions(
    function: &Function,
    definitions: &Definitions<'_>,
) -> Vec<Derived> {
    let mut found = Vec::new();
    for block in &function.blocks {
        let edges = incoming_arguments(function, block.id);
        if edges.is_empty() {
            continue;
        }
        let parameters: Vec<ValueId> = block.parameters.iter().map(|p| p.value).collect();
        for (c, counter) in parameters.iter().enumerate() {
            for (v, value) in parameters.iter().enumerate() {
                let pair = Pair {
                    counter: (c, *counter),
                    value: (v, *value),
                };
                if let Some(scale) = pair.scale(&edges, definitions) {
                    found.push(Derived {
                        value: *value,
                        counter: *counter,
                        scale,
                    });
                }
            }
        }
    }
    found
}

/// The argument lists of the edges that enter `block`; empty when an edge
/// enters it without passing its parameters, such as an `invoke`.
fn incoming_arguments(function: &Function, block: crate::BlockId) -> Vec<&[ValueId]> {
    let mut edges = Vec::new();
    for source in &function.blocks {
        let targets = source.terminator.successors();
        let passed = source.terminator.argument_edges();
        let entering = targets.iter().filter(|target| **target == block).count();
        let with_arguments: Vec<&[ValueId]> = passed
            .into_iter()
            .filter(|(target, _)| *target == block)
            .map(|(_, arguments)| arguments)
            .collect();
        if with_arguments.len() != entering {
            return Vec::new();
        }
        edges.extend(with_arguments);
    }
    edges
}

/// A candidate pair of parameters, each with its index and value.
struct Pair {
    counter: (usize, ValueId),
    value: (usize, ValueId),
}

impl Pair {
    /// The scale that every edge of `edges` keeps between the pair, when it
    /// has one and at least one edge is a base edge.
    fn scale(&self, edges: &[&[ValueId]], definitions: &Definitions<'_>) -> Option<i64> {
        if self.counter.0 == self.value.0 {
            return None;
        }
        let mut scale = None;
        let mut constants = Vec::new();
        let mut has_base = false;
        for arguments in edges {
            let counter = *arguments.get(self.counter.0)?;
            let value = *arguments.get(self.value.0)?;
            let edge = self.edge(counter, value, definitions)?;
            let implied = match edge {
                Edge::Same => continue,
                Edge::Step(implied) => implied,
                Edge::Product(implied) => {
                    has_base = true;
                    implied
                }
                Edge::Constants(pair) => {
                    has_base = true;
                    constants.push(pair);
                    continue;
                }
            };
            if *scale.get_or_insert(implied) != implied {
                return None;
            }
        }
        let scale = scale.filter(|scale| *scale != 0 && *scale != 1)?;
        let kept = constants
            .iter()
            .all(|(counter, value)| i128::from(*counter) * i128::from(scale) == i128::from(*value));
        (has_base && kept).then_some(scale)
    }

    /// How the edge passing `counter` and `value` keeps the relation.
    fn edge(
        &self,
        counter: ValueId,
        value: ValueId,
        definitions: &Definitions<'_>,
    ) -> Option<Edge> {
        if counter == self.counter.1 && value == self.value.1 {
            return Some(Edge::Same);
        }
        if let (Some(c), Some(v)) = (constant(definitions, counter), constant(definitions, value)) {
            return Some(Edge::Constants((c, v)));
        }
        if let Some(scale) = product_of(definitions, value, counter) {
            return Some(Edge::Product(scale));
        }
        let step = step_of(definitions, counter, self.counter.1)?;
        let offset = step_of(definitions, value, self.value.1)?;
        (step != 0 && offset % step == 0).then(|| Edge::Step(offset / step))
    }
}

/// What one edge says about the scale.
enum Edge {
    /// An edge that passes the pair itself, such as a `recur` that keeps
    /// both: any scale.
    Same,
    /// A step edge: the scale is the ratio of the steps.
    Step(i64),
    /// A base edge passing a product by the scale.
    Product(i64),
    /// A base edge passing two constants, the counter's first.
    Constants((i64, i64)),
}

/// The fixnum constant that defines `value`.
pub(crate) fn constant(definitions: &Definitions<'_>, value: ValueId) -> Option<i64> {
    match definitions.get(&value) {
        Some(InstructionKind::Constant(Constant::Fixnum(constant))) => Some(*constant),
        _ => None,
    }
}

/// The constant `k` when `value` is `(* factor k)` or `(* k factor)`.
pub(crate) fn product_of(
    definitions: &Definitions<'_>,
    value: ValueId,
    factor: ValueId,
) -> Option<i64> {
    let Some(InstructionKind::Binary {
        op: BinaryOp::Mul,
        left,
        right,
    }) = definitions.get(&value)
    else {
        return None;
    };
    match (*left == factor, *right == factor) {
        (true, false) => constant(definitions, *right),
        (false, true) => constant(definitions, *left),
        _ => None,
    }
}

/// The constant step `s` when `value` is `(inc of)`, `(dec of)`, `(+ of s)`,
/// `(+ s of)` or `(- of s)`.
pub(crate) fn step_of(definitions: &Definitions<'_>, value: ValueId, of: ValueId) -> Option<i64> {
    match definitions.get(&value)? {
        InstructionKind::Unary { op, value } if *value == of => match op {
            UnaryOp::Inc => Some(1),
            UnaryOp::Dec => Some(-1),
            _ => None,
        },
        InstructionKind::Binary {
            op: BinaryOp::Add,
            left,
            right,
        } => match (*left == of, *right == of) {
            (true, false) => constant(definitions, *right),
            (false, true) => constant(definitions, *left),
            _ => None,
        },
        InstructionKind::Binary {
            op: BinaryOp::Sub,
            left,
            right,
        } if *left == of && *right != of => constant(definitions, *right)?.checked_neg(),
        _ => None,
    }
}

/// The fact of the derived value of `derived`, `fact`, where its counter has
/// the fact `counter`: a fixnum of `scale` times the counter's interval when
/// the counter is a fixnum and that product stays in the fixnum range;
/// otherwise `fact` unchanged. A value not yet evaluated stays so.
pub(crate) fn refine(derived: Derived, counter: Fact, fact: Fact) -> Fact {
    if fact.types.is_empty() || !counter.is_fixnum() {
        return fact;
    }
    let scale = i128::from(derived.scale);
    let (a, b) = (
        i128::from(counter.range.lo) * scale,
        i128::from(counter.range.hi) * scale,
    );
    let Some(range) = Interval::checked(a.min(b), a.max(b)) else {
        return fact;
    };
    let range = if fact.has_fixnum() {
        fact.range.meet(range).unwrap_or(range)
    } else {
        range
    };
    Fact {
        types: TypeSet::FIXNUM,
        range,
    }
}

#[cfg(test)]
#[path = "../tests/unit/sccp_induction/mod.rs"]
mod tests;
