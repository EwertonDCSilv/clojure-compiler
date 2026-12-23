//! Form vocabulary shared by the compiled pipeline and the bootstrap interpreter.
//!
//! Both engines decide what a list head names before they analyze or evaluate
//! it. This crate holds that decision so the analyzer (AOT), the bootstrap
//! interpreter and the CLI's build-time macro expansion read the same rules,
//! instead of each comparing symbol text on its own (epic
//! #1143). It sits between `clojure-syntax` and those engines and depends on
//! neither of them.
//!
//! Currently it provides [`core_names`]: how a `clojure.core`-qualified or
//! unqualified symbol spells a built-in form, macro or function. **Planned**
//! (#1147 and later): head classification that respects locals and namespace
//! mappings, and one macro-expansion engine for both engines.

pub mod core_names;

pub use core_names::{builtin_name, core_symbol, is_core, names_form, CORE_NS};
