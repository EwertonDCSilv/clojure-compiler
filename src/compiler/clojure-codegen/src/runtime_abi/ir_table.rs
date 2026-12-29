//! The runtime-effect table that codegen injects into `clojure-ir` (D39 of
//! #497): one [`RuntimeDescriptor`] for each function row of [`ABI_TABLE`],
//! with its C parameter count and the effects its `gc` and `effects` columns
//! imply.
//!
//! An `alloc` row requires `MAY_ALLOCATE | MAY_SAFEPOINT`: the call can move
//! the collector, so the IR must root every heap value live across it. A
//! `noalloc` row requires no GC flag. The `effects` column (#502, D51) adds
//! `MAY_THROW` for `throw`, `MAY_PERFORM_IO` for `io`, and both
//! `READS_STATE | WRITES_STATE` for `state`, as the derivation does not tell
//! reads from writes. A call may declare more than the minimum but never less;
//! the columns are lower bounds, so a primitive that mutates its argument
//! declares that write itself.

use std::collections::HashMap;
use std::sync::OnceLock;

use clojure_ir::{Effects, RuntimeDescriptor, RuntimeTable};

use super::table::{parse, AbiEntry, AbiItem, CallEffects, GcEffect, ABI_TABLE};

/// The descriptors of the runtime functions, by C symbol.
pub(crate) struct AbiRuntimeTable {
    /// One entry per `fn` row; data rows are absent.
    descriptors: HashMap<&'static str, RuntimeDescriptor>,
}

impl AbiRuntimeTable {
    /// The table built from `entries`, skipping data objects.
    pub(crate) fn from_entries(entries: &[AbiEntry]) -> Self {
        let descriptors = entries
            .iter()
            .filter_map(|entry| Some((entry.symbol, descriptor(entry)?)))
            .collect();
        Self { descriptors }
    }

    /// The table of the shipped [`ABI_TABLE`], parsed once per process.
    /// A table that does not parse yields an empty table, which rejects every
    /// runtime call; the ABI unit tests and `make runtime-abi` keep it valid.
    pub(crate) fn shared() -> &'static Self {
        static TABLE: OnceLock<AbiRuntimeTable> = OnceLock::new();
        TABLE.get_or_init(|| Self::from_entries(&parse(ABI_TABLE).unwrap_or_default()))
    }
}

impl RuntimeTable for AbiRuntimeTable {
    fn descriptor(&self, symbol: &str) -> Option<RuntimeDescriptor> {
        self.descriptors.get(symbol).copied()
    }
}

/// The descriptor of a function row, or `None` for a data object.
fn descriptor(entry: &AbiEntry) -> Option<RuntimeDescriptor> {
    let AbiItem::Function { params, .. } = &entry.item else {
        return None;
    };
    let gc = match entry.gc? {
        GcEffect::Alloc => Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT),
        GcEffect::NoAlloc => Effects::none(),
    };
    Some(RuntimeDescriptor {
        arity: params.len(),
        minimum: gc.union(call_minimum(entry.effects?)),
    })
}

/// The IR effects that the `effects` column `effects` requires.
fn call_minimum(effects: CallEffects) -> Effects {
    let state = Effects::READS_STATE.union(Effects::WRITES_STATE);
    [
        (effects.throws, Effects::MAY_THROW),
        (effects.io, Effects::MAY_PERFORM_IO),
        (effects.state, state),
    ]
    .into_iter()
    .filter(|(present, _)| *present)
    .fold(Effects::none(), |minimum, (_, flags)| minimum.union(flags))
}

#[cfg(test)]
#[path = "../../tests/unit/runtime_abi/ir_table/mod.rs"]
mod tests;
