//! Exceptional control flow (D38 of #497): `try` regions and [`Invoke`], a call
//! terminator with a normal and an unwind edge.
//!
//! A [`Region`] is one `try` body. Every block in it names it as its innermost
//! region, and the instruction `SaveState` before the region records the
//! dynamic state the region's landing block restores first, with
//! `RestoreState`, when an exception arrives. That state is the shadow-stack
//! depth, the dynamic bindings, and the open resources. Inside a region every
//! operation that may throw is an [`Invoke`] whose unwind edge enters the
//! region's landing, so the exceptional successor of each instruction is
//! explicit.

use crate::{BlockId, Effects, InstructionKind, Representation, ValueId};
use clojure_span::Span;

/// Index of a region in [`crate::Function::regions`].
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct RegionId(pub u32);

/// One `try` region.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Region {
    /// The enclosing region, which precedes this one in the function's list.
    pub parent: Option<RegionId>,
    /// Handler entry: it lies in `parent`, takes the thrown value as its first
    /// parameter, and starts by restoring `state`.
    pub landing: BlockId,
    /// Dynamic state saved by `SaveState` of this region before it is entered.
    pub state: ValueId,
}

/// A call terminator. With no exception it continues at `normal`, whose first
/// parameter receives the result; when the call throws it continues at
/// `unwind`, the landing of the block's region, whose first parameter receives
/// the thrown value. Each edge then passes its explicit arguments.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Invoke {
    /// The operation that may throw; it produces a value.
    pub call: InstructionKind,
    /// Representation of the result delivered to `normal`.
    pub representation: Representation,
    /// The operation's effects, which include `MAY_THROW`.
    pub effects: Effects,
    /// Source span of the call.
    pub span: Option<Span>,
    /// Successor without an exception.
    pub normal: BlockId,
    /// Values passed to `normal` after the result.
    pub normal_arguments: Vec<ValueId>,
    /// Successor when the call throws.
    pub unwind: BlockId,
    /// Values passed to `unwind` after the thrown value.
    pub unwind_arguments: Vec<ValueId>,
}

impl Invoke {
    /// The call operands, then the normal and the unwind arguments.
    pub fn operands(&self) -> Vec<ValueId> {
        let mut values = self.call.operands();
        values.extend(&self.normal_arguments);
        values.extend(&self.unwind_arguments);
        values
    }
}
