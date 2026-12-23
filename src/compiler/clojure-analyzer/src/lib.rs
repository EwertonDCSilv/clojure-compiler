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
//! split further), `destructure` (vector and map binding patterns rewritten during
//! expansion), `optimizations` (the transient-accumulator rewrite),
//! `primitives` (the primitive name table and arity checks), and `host_classes`/
//! `interop` (the ADR-0021 host-class registry and Java interop lowering). Submodules share
//! crate-internal helpers freely; only the historical public surface below is
//! re-exported outside the crate.

mod expand;
mod extend_maps;

pub use expand::expand_all;
pub use threading::{expand_threading, THREADING_MACROS};

mod analysis;
mod ast;
mod binding;
mod case_star;
mod catch_clauses;
mod class_names;
mod compiler_control;
mod comprehension;
mod conditional;
mod constructor_table;
mod core_aliases;
mod core_names;
mod defonce;
mod deftypes;
mod destructure;
mod fn_conditions;
mod global_defs;
mod go_blocks;
mod host_classes;
mod host_macros;
mod indexed_methods;
mod int_literal;
mod interop;
mod jvm_interop;
mod letfn;
mod lexical_defmethod;
mod lexical_defn;
mod literal_meta;
mod loops;
mod multi_queries;
mod mutable_fields;
mod named_fn;
mod ns_mappings;
mod ns_unmap;
mod optimizations;
mod prim_values;
mod primitives;
mod protocol_interfaces;
mod protocol_interop;
mod protocol_values;
mod proxy;
mod queries;
mod quote;
mod record_fields;
mod records;
mod refers;
mod reflection;
mod regex_dialect;
mod reify;
mod threading;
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
pub use top_level::{analyze, analyze_with, AnalyzeOptions};
pub use top_level_do::{splice_top_level_do, top_level_do_body};

#[cfg(test)]
pub(crate) use clojure_diagnostics::Diagnostics;

#[cfg(test)]
#[path = "../tests/unit/lib/mod.rs"]
mod tests;
