//! Function linkage of the program being lowered (#501): the [`FunctionId`]
//! of each analyzer function, and the capture count of each closure that a
//! `MakeFn` builds.
//!
//! INVARIANT: [`crate::lower_program`] adds the functions in program order,
//! so the function at index `i` of `Program.functions` is `FunctionId(i)`.

use clojure_analyzer::Program;
use clojure_ir::{FunctionId, Module};
use std::collections::BTreeMap;

/// Function ids by name, and the captures that closure constructions declare.
pub(crate) struct Linkage {
    ids: BTreeMap<String, FunctionId>,
    closures: BTreeMap<FunctionId, u32>,
}

impl Linkage {
    /// The linkage of `program`'s functions, with no closure recorded yet.
    pub(crate) fn of(program: &Program) -> Self {
        let ids = program
            .functions
            .iter()
            .enumerate()
            .map(|(index, function)| (function.name.clone(), FunctionId(index as u32)))
            .collect();
        Self {
            ids,
            closures: BTreeMap::new(),
        }
    }

    /// The id of the function named `name`, if the program declares it.
    pub(crate) fn id(&self, name: &str) -> Option<FunctionId> {
        self.ids.get(name).copied()
    }

    /// Records that a closure of `function` is built over `captures` values.
    pub(crate) fn record_closure(&mut self, function: FunctionId, captures: u32) {
        self.closures.insert(function, captures);
    }

    /// Declares on each closure function of `module` the captures that its
    /// construction passes. A lambda never constructed keeps the count its
    /// body reads; the verifier rejects a construction and a body that
    /// disagree.
    pub(crate) fn assign_captures(&self, module: &mut Module) {
        for (id, captures) in &self.closures {
            if let Some(function) = module.functions.get_mut(id.0 as usize) {
                function.captures = *captures;
            }
        }
    }
}
