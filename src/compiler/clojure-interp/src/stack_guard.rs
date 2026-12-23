//! Stack budget of the bootstrap interpreter (#1126).
//!
//! The interpreter evaluates by recursion on the Rust stack, several frames
//! per interpreted call, so runaway recursion in a macro body would overflow
//! the thread and abort the whole compiler. [`StackGuard`] measures the stack
//! used since the first interpreted call and reports exhaustion once it
//! exceeds a budget, which the interpreter raises as a catchable
//! `java.lang.StackOverflowError`, as the JVM does.
//!
//! The budget must leave room below it for the frames between two checks and
//! for the caller: [`DEFAULT_STACK_BUDGET`] suits the 2 MiB default thread
//! stack, and the CLI sets a budget from its larger command stack.

use crate::exceptions::exception;
use crate::Control;
use clojure_span::Span;
use clojure_value::Value;
use std::cell::Cell;

/// Default budget, in bytes, of the stack interpreted calls may use.
pub(crate) const DEFAULT_STACK_BUDGET: usize = 1 << 20;

/// The class of the exception raised when the budget runs out.
const STACK_OVERFLOW_ERROR: &str = "java.lang.StackOverflowError";

/// The stack position of the shallowest check and the budget below it.
pub(crate) struct StackGuard {
    /// Highest stack address seen by a check, or 0 before the first one.
    base: Cell<usize>,
    /// Bytes of stack interpreted calls may use below `base`.
    budget: usize,
}

impl StackGuard {
    /// A guard allowing `budget` bytes of stack below the first check.
    pub(crate) fn new(budget: usize) -> StackGuard {
        StackGuard {
            base: Cell::new(0),
            budget,
        }
    }

    /// Whether the stack used below the shallowest check exceeds the budget.
    ///
    /// INVARIANT: the stack grows toward lower addresses, as on every target
    /// the compiler supports (x86-64 and AArch64), so the shallowest position
    /// is the highest address.
    pub(crate) fn exhausted(&self) -> bool {
        let here = stack_address();
        let base = self.base.get().max(here);
        self.base.set(base);
        base - here > self.budget
    }
}

/// The failure an exhausted budget raises: a `java.lang.StackOverflowError`
/// without a message, thrown at `span`.
pub(crate) fn overflow(span: Option<Span>) -> Control {
    let error = exception(STACK_OVERFLOW_ERROR, None, Value::Nil, Value::Nil);
    Control::Thrown(error, span)
}

/// The address of a local of a non-inlined frame: the current stack depth.
#[inline(never)]
fn stack_address() -> usize {
    let marker = 0_u8;
    std::hint::black_box(&marker) as *const u8 as usize
}

#[cfg(test)]
#[path = "../tests/unit/stack_guard/mod.rs"]
mod tests;
