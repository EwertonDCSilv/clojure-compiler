//! Manifest of the native runtime's modules and their transitive resolver
//! (#1206, epic #1183).
//!
//! The C runtime is one translation unit of ordered fragments
//! ([`crate::RUNTIME_C`]). [`MODULES`] groups those fragments into modules,
//! each with a stable id, the ABI version it was written against, the
//! modules it requires and the platform libraries it needs. A module is a
//! unit of selection: a program pays for an optional module, and for its
//! system libraries, only when it uses it. `specs/RUNTIME_MODULE_INVENTORY.md`
//! records the symbol graph these groups come from.
//!
//! [`resolve`] computes the modules a set of roots needs: the transitive
//! closure over `requires`, every module after the modules it requires, in
//! an order that depends only on the manifest. A cycle, an unknown module or
//! a module written for another ABI is an error, reported in Portuguese.
//! [`link_plan()`] turns the runtime symbols a program imports into the
//! modules and platform libraries its executable links (#1207).
//!
//! INVARIANT: every fragment of [`crate::RUNTIME_C`] belongs to exactly one
//! module, and `core` requires no other module: the collector reaches an
//! optional module only through the roots and finalizers it registers
//! (`gc_register_roots`, `gc_register_finalizer` in `runtime/10_gc.c`,
//! #1208). All fragments stay in the single translation unit; the link drops
//! the sections of the modules a program does not reach.

use std::fmt;

mod link_plan;
mod link_report;
mod source;

pub use link_plan::{link_plan, LinkPlan};
pub use link_report::link_report;
pub use source::{fragment_source, module_source, SHARED_FRAGMENTS};

/// The ABI version of the runtime that this manifest describes. A module
/// written for another version cannot be linked with it.
pub const RUNTIME_ABI_VERSION: u32 = 1;

/// A platform library that a module links.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SystemLibrary {
    /// The C math library, `libm`.
    Math,
}

impl SystemLibrary {
    /// The linker flag that adds the library.
    pub fn link_flag(self) -> &'static str {
        match self {
            SystemLibrary::Math => "-lm",
        }
    }
}

/// One module of the runtime manifest.
#[derive(Debug, PartialEq, Eq)]
pub struct RuntimeModule {
    /// The stable module id.
    pub id: &'static str,
    /// The runtime ABI version the module was written against.
    pub abi_version: u32,
    /// The fragments of the module, file names under `runtime/`.
    pub fragments: &'static [&'static str],
    /// The ids of the modules it requires.
    pub requires: &'static [&'static str],
    /// The platform libraries it links.
    pub system_libs: &'static [SystemLibrary],
}

/// The fragments of `core` that hold the collector (#1170): its roots and
/// budget policy, the slab heap that returns empty slabs to the system, and
/// the generations, in include order. They are one item of the manifest, so
/// tools can name the collector apart from the rest of `core`, but they stay
/// `core` fragments: every program needs them, and the link plan of every
/// program is unchanged.
pub const GC_FRAGMENTS: &[&str] = &["10_gc.c", "11_gc_heap.c", "12_gc_generations.c"];

/// The runtime's modules, `core` first, in fragment order.
pub const MODULES: &[RuntimeModule] = &[
    RuntimeModule {
        id: "core",
        abi_version: RUNTIME_ABI_VERSION,
        fragments: &[
            "00_types.c",
            "01_abi.c",
            "02_internal.c",
            "10_gc.c",
            "11_gc_heap.c",
            "12_gc_generations.c",
            "20_values_and_functions.c",
            "25_bigint.c",
            "26_bigint_division.c",
            "27_bigint_conversion.c",
            "28_ratio.c",
            "29_bigdec.c",
            "30_vector.c",
            "40_hash_collections.c",
            "41_hash_sets.c",
            "42_hash_maps.c",
            "50_sorted_collections.c",
            "59_collection_metadata.c",
            "60_records_and_dispatch.c",
            "70_transients.c",
            "80_core_operations.c",
            "81_long_bits.c",
            "83_sequence_operations.c",
            "85_writers.c",
            "86_hasheq.c",
            "89_double_text.c",
            "90_print.c",
            "95_strings.c",
            "97_string_builder.c",
            "98_host_objects.c",
            "99_lazy_filter.c",
            "100_exceptions.c",
            "102_stack_guard.c",
            "105_class_hierarchy.c",
            "110_multimethods.c",
            "120_test_introspection.c",
        ],
        requires: &[],
        system_libs: &[],
    },
    RuntimeModule {
        id: "math",
        abi_version: RUNTIME_ABI_VERSION,
        fragments: &["82_math.c"],
        requires: &["core"],
        system_libs: &[SystemLibrary::Math],
    },
    RuntimeModule {
        id: "regex",
        abi_version: RUNTIME_ABI_VERSION,
        fragments: &[
            "99_regex_syntax.c",
            "99_regex_parse.c",
            "99_regex_program.c",
            "99_regex_match.c",
        ],
        requires: &["core"],
        system_libs: &[],
    },
    RuntimeModule {
        id: "io",
        abi_version: RUNTIME_ABI_VERSION,
        fragments: &["130_io.c"],
        requires: &["core"],
        system_libs: &[],
    },
    RuntimeModule {
        id: "reader",
        abi_version: RUNTIME_ABI_VERSION,
        fragments: &["140_reader.c"],
        requires: &["core", "regex"],
        system_libs: &[],
    },
    RuntimeModule {
        id: "http",
        abi_version: RUNTIME_ABI_VERSION,
        fragments: &["150_http.c", "155_http_connections.c", "160_server.c"],
        requires: &["core"],
        system_libs: &[],
    },
    RuntimeModule {
        id: "process",
        abi_version: RUNTIME_ABI_VERSION,
        fragments: &["170_process.c"],
        requires: &["core", "io"],
        system_libs: &[],
    },
];

/// Why a set of modules cannot be resolved.
#[derive(Debug, PartialEq, Eq)]
pub enum ResolveError {
    /// A root or a `requires` entry names no module of the manifest.
    UnknownModule {
        /// The missing id.
        id: String,
        /// The module that requires it, `None` for a root.
        required_by: Option<&'static str>,
    },
    /// The modules require one another in a cycle, listed from its first
    /// module back to it.
    Cycle(Vec<&'static str>),
    /// A module was written for another runtime ABI.
    AbiMismatch {
        /// The module.
        id: &'static str,
        /// The version it declares.
        found: u32,
    },
}

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ResolveError::UnknownModule {
                id,
                required_by: None,
            } => write!(f, "módulo de runtime desconhecido: {id}"),
            ResolveError::UnknownModule {
                id,
                required_by: Some(by),
            } => write!(f, "o módulo de runtime {by} requer o módulo ausente {id}"),
            ResolveError::Cycle(path) => {
                write!(f, "ciclo entre módulos de runtime: {}", path.join(" → "))
            }
            ResolveError::AbiMismatch { id, found } => write!(
                f,
                "o módulo de runtime {id} declara a ABI {found}, mas o runtime usa a ABI \
                 {RUNTIME_ABI_VERSION}"
            ),
        }
    }
}

impl std::error::Error for ResolveError {}

/// The modules that `roots` need in `manifest`: each root and, transitively,
/// what it requires, every module after the modules it requires.
///
/// The order depends only on the manifest: roots are visited in manifest
/// order whatever their order in `roots`, and a module's requirements in
/// their declared order. Linear in the modules and requirements.
///
/// # Errors
///
/// [`ResolveError`] for an unknown root or requirement, a cycle, or a module
/// whose ABI version is not [`RUNTIME_ABI_VERSION`].
pub fn resolve<'m>(
    manifest: &'m [RuntimeModule],
    roots: &[&str],
) -> Result<Vec<&'m RuntimeModule>, ResolveError> {
    let mut start = Vec::with_capacity(roots.len());
    for root in roots {
        let index = position(manifest, root).ok_or_else(|| ResolveError::UnknownModule {
            id: (*root).to_owned(),
            required_by: None,
        })?;
        start.push(index);
    }
    start.sort_unstable();
    start.dedup();
    let mut walk = Walk {
        manifest,
        state: vec![Visit::New; manifest.len()],
        path: Vec::new(),
        order: Vec::new(),
    };
    for index in start {
        walk.visit(index)?;
    }
    Ok(walk
        .order
        .into_iter()
        .map(|index| &manifest[index])
        .collect())
}

/// The index of module `id` in `manifest`.
fn position(manifest: &[RuntimeModule], id: &str) -> Option<usize> {
    manifest.iter().position(|module| module.id == id)
}

/// The visit state of one module during [`resolve`].
#[derive(Clone, Copy, PartialEq, Eq)]
enum Visit {
    /// Not reached yet.
    New,
    /// On the current requirement path.
    Open,
    /// Placed in the order.
    Done,
}

/// A depth-first walk over `requires` that places each module after its
/// requirements and reports the first cycle it closes.
struct Walk<'m> {
    manifest: &'m [RuntimeModule],
    state: Vec<Visit>,
    path: Vec<usize>,
    order: Vec<usize>,
}

impl Walk<'_> {
    /// Visits module `index`, then appends it after its requirements.
    fn visit(&mut self, index: usize) -> Result<(), ResolveError> {
        match self.state[index] {
            Visit::Done => return Ok(()),
            Visit::Open => return Err(self.cycle(index)),
            Visit::New => {}
        }
        let module = &self.manifest[index];
        if module.abi_version != RUNTIME_ABI_VERSION {
            return Err(ResolveError::AbiMismatch {
                id: module.id,
                found: module.abi_version,
            });
        }
        self.state[index] = Visit::Open;
        self.path.push(index);
        for required in module.requires {
            let next =
                position(self.manifest, required).ok_or_else(|| ResolveError::UnknownModule {
                    id: (*required).to_owned(),
                    required_by: Some(module.id),
                })?;
            self.visit(next)?;
        }
        self.path.pop();
        self.state[index] = Visit::Done;
        self.order.push(index);
        Ok(())
    }

    /// The cycle that reaching `index` again closes, from `index` back to it.
    fn cycle(&self, index: usize) -> ResolveError {
        // INVARIANT: an `Open` module is on the current path.
        let from = self
            .path
            .iter()
            .position(|&open| open == index)
            .unwrap_or(0);
        let mut ids: Vec<&'static str> = self.path[from..]
            .iter()
            .map(|&open| self.manifest[open].id)
            .collect();
        ids.push(self.manifest[index].id);
        ResolveError::Cycle(ids)
    }
}

/// The platform libraries of `modules`, each once, in [`SystemLibrary`]
/// order.
pub fn system_libraries(modules: &[&RuntimeModule]) -> Vec<SystemLibrary> {
    let mut libraries: Vec<SystemLibrary> = modules
        .iter()
        .flat_map(|module| module.system_libs.iter().copied())
        .collect();
    libraries.sort_unstable();
    libraries.dedup();
    libraries
}

#[cfg(test)]
#[path = "../tests/unit/runtime_modules/mod.rs"]
mod tests;
