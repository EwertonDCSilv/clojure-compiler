//! Core-macro expanders shared by the compiled pipeline and the CLI's
//! user-macro stage.
//!
//! Each submodule rewrites one family of `clojure.core` macros into special
//! forms and core calls, following the Clojure 1.12.5 macro. An expander takes
//! the macro name, its operands, the call span and a [`Gensym`] source, and
//! returns the expansion, or `None` for another name or a malformed call (which
//! then stays unexpanded so semantic analysis can report it).
//!
//! The expanders do not decide whether a head names the core macro: the caller
//! classifies it first with [`crate::classify_head`] (ADR-0029). They are pure
//! form rewrites with no access to analyzer or interpreter state.
//!
//! - [`basic`]: `when`, `when-not`, `if-not`, `cond`, `and`, `or`, `->`, `->>`,
//!   `doto` and the variadic `dissoc`;
//! - [`conditional`]: binding conditionals, conditional threading, `condp`,
//!   `case` and the other conditional macros;
//! - [`loops`]: `dotimes`, `while`, `areduce` and `amap`;
//! - [`threading`]: one threading step for the user-macro stage.

pub mod basic;
pub mod conditional;
pub mod loops;
pub mod threading;

/// A source of fresh local names: called with a prefix, it returns a name no
/// other call of the same expansion stage returns.
pub type Gensym<'a> = dyn FnMut(&str) -> String + 'a;
