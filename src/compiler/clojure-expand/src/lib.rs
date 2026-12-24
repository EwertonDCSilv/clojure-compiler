//! Form vocabulary shared by the compiled pipeline and the bootstrap interpreter.
//!
//! Both engines decide what a list head names before they analyze or evaluate
//! it. This crate holds that decision so the analyzer (AOT), the bootstrap
//! interpreter and the CLI's build-time macro expansion read the same rules,
//! instead of each comparing symbol text on its own (ADR-0029, epic
//! #1143). It sits between `clojure-syntax` and those engines and depends on
//! neither of them; besides the syntax it uses only `clojure-diagnostics`, for
//! the grammar errors of `case*`, `letfn*` and binding patterns.
//!
//! It provides:
//!
//! - [`core_names`]: how a `clojure.core`-qualified or unqualified symbol
//!   spells a built-in form, macro or function;
//! - [`head`]: [`classify_head`], what an operator symbol names given the
//!   visible locals and the namespace's mappings, in the JVM's order;
//! - [`scope`]: the locals each binding form makes visible to its operands
//!   while a pass rewrites them;
//! - [`macros`]: the core-macro expanders: conditionals, threading, loops,
//!   `for`/`doseq`, `letfn`, named `fn`, `case*`, `reify`, `proxy` and the
//!   host macros (#1148, #1149);
//! - [`destructure`]: the vector and map binding patterns of `let`, `loop`,
//!   `fn` and `defn`, rewritten into simple-symbol bindings (#1150);
//! - [`namespace_decl`]: the `:require` and `:use` libspecs of an `ns` form,
//!   read once by the analyzer, the interpreter and the CLI (#1193);
//! - [`prefix_lists`]: `ns` prefix lists flattened into libspecs right after
//!   reading (#872);
//! - [`subset`]: the E0100 diagnostic shared with the analyzer.
//!
//! **Planned** (ADR-0029): one macro-expansion engine for both engines
//! (#1151 to #1153).

pub mod core_names;
pub mod destructure;
pub mod head;
pub mod macros;
pub mod namespace_decl;
pub mod prefix_lists;
pub mod scope;
pub mod subset;

pub use core_names::{builtin_name, core_symbol, is_core, names_form, CORE_NS};
pub use head::{classify_head, Head, LexicalView, NsEnv, SpecialForm};
pub use macros::threading::{expand_threading, THREADING_MACROS};
pub use macros::Gensym;
pub use scope::{binder, pattern_names, rewrite_operands, Binder, LexicalScope, ScopedRewrite};
