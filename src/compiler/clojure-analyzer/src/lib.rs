//! Semantic analysis and closure conversion for the compilable subset.
//!
//! [`analyze`] expands supported core macros, resolves lexical locals, captures,
//! top-level functions, protocols, records, and multimethods, validates call and
//! `recur` arities, and produces a backend-oriented [`Program`]. Closure
//! conversion assigns numeric frame slots and explicit capture vectors.
//! Unsupported source constructs become stable diagnostics; code generation
//! never needs to recover source-level binding rules.
//!
//! This crate is split by responsibility: `ast` (the backend-oriented AST and
//! primitive table), `top_level` (top-level form recognition: `def`/`defn`/
//! `defrecord`/`defprotocol`/`extend-type`/`defmulti`/`defmethod`), `analysis`
//! (scopes, captures, and the expression analyzer -- the cohesive core, not
//! split further), `optimizations` (the transient-accumulator rewrite),
//! `primitives` (the primitive name table and arity checks), and `interop`
//! (Java interop through the ADR-0021 host-class registry and its lowering,
//! which live in `clojure_expand` and the bootstrap interpreter shares). Submodules share
//! crate-internal helpers freely; only the historical public surface below is
//! re-exported outside the crate.

mod expand;
mod extend_maps;
mod extend_type;
mod forward_declarations;

pub use expand::expand_all;

mod analysis;
mod ast;
mod binding;
mod catch_clauses;
mod class_names;
mod compiler_control;
mod computed_extend;
mod constructor_table;
mod core_aliases;
mod core_interfaces;
mod definterfaces;
mod defonce;
mod deftypes;
mod global_defs;
mod go_blocks;
mod if_folding;
use clojure_expand::host_classes;
mod indexed_methods;
mod int_literal;
mod interop;
mod jvm_interop;
mod lexical_defmethod;
mod lexical_defn;
mod lexical_extend;
mod literal_meta;
mod multi_hierarchy;
mod multi_queries;
mod mutable_fields;
mod ns_mappings;
mod ns_unmap;
mod optimizations;
mod prim_values;
mod primitives;
mod protocol_interfaces;
mod protocol_interop;
mod protocol_values;
mod queries;
mod quote;
mod reachability;
mod record_fields;
mod records;
mod redefinitions;
mod refers;
mod reflection;
mod regex_dialect;
mod reify_protocols;
mod runtime_macroexpand;
mod top_level;
mod top_level_do;
mod type_names;
mod unchecked_math;
mod var_objects;

pub use ast::{
    Ast, BuilderOp, Callee, Dispatch, FnMethod, Function, HostObjectOp, MethodOptimization, Prim,
    PrintOp, Program, QueryOp, RefOp, RegexOp, StringOp,
};
pub use host_classes::JdkEmulation;
pub use reachability::prune_unreachable_functions;
pub use top_level::{analyze, analyze_with, AnalyzeOptions};
pub use top_level_do::{splice_top_level_do, top_level_do_body};

/// Whether the analyzer compiles a call of `clojure.core/<name>` as a backend
/// primitive rather than as a call of a compiled function (#1185).
pub fn is_primitive(name: &str) -> bool {
    primitives::prim_of(name).is_some()
}

#[cfg(test)]
pub(crate) use clojure_diagnostics::Diagnostics;

#[cfg(test)]
#[path = "../tests/unit/lib/mod.rs"]
mod tests;
