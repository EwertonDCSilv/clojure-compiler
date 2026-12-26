//! Text dump of the optimization IR for `clojure-native build --ir-dump`.
//!
//! The dump records every scalar island the `--ir-opt safe` folding lowers
//! from a primitive call. Islands that are a single literal are left out,
//! because no pass can change them. Each record shows the island's IR before
//! the safe pipeline and after each of its passes, ending with root planning.
//! Version 1 of the format:
//!
//! ```text
//! ;; clojure-native ir-dump v1
//! ;; function <linkage> method <index>   (;; main for top-level code)
//! == input
//! <IR as printed by clojure_ir::print_module>
//! == <pass>                (followed by the IR the pass left)
//! == <pass> (unchanged)    (header only: the pass changed nothing)
//! ```
//!
//! Records follow compilation order: functions in program order, then the
//! top-level code. Islands are folded bottom-up, so an inner call comes
//! before the call around it. The text holds no host paths or addresses, so
//! the same program and options produce the same bytes. Building the dump
//! does not change the IR, so the object is the same as without it.

use crate::arity_error::jvm_fn_name;
use clojure_ir::{
    print_module, run_safe_pipeline_observed, Function, Module, PassReport, VerifyError,
};
use std::fmt::Write;

/// The first line of every dump; the number changes with the format.
const HEADER: &str = ";; clojure-native ir-dump v1\n";

/// The dump under construction, with its optional function filter.
pub(crate) struct IrDump {
    /// The selected function, as a linkage name (`user__f`) or as `ns/name`
    /// (`user/f`); `None` selects every function and the top-level code.
    filter: Option<String>,
    /// The text written so far, starting with [`HEADER`].
    text: String,
}

impl IrDump {
    /// An empty dump that records the functions `filter` selects.
    pub(crate) fn new(filter: Option<&str>) -> Self {
        Self {
            filter: filter.map(str::to_owned),
            text: HEADER.to_owned(),
        }
    }

    /// Whether the code of the function with linkage name `linkage` is
    /// recorded; `None` names the top-level code, which only an unfiltered
    /// dump records.
    pub(crate) fn selects(&self, linkage: Option<&str>) -> bool {
        match (&self.filter, linkage) {
            (None, _) => true,
            (Some(_), None) => false,
            (Some(filter), Some(linkage)) => linkage == filter || jvm_fn_name(linkage) == *filter,
        }
    }

    /// Runs the safe pipeline on `function` and records it under the
    /// `;; context` header: the input, then each pass.
    ///
    /// # Errors
    ///
    /// As [`clojure_ir::run_safe_pipeline`]; the text written before the
    /// failure stays in the dump.
    pub(crate) fn run_pipeline(
        &mut self,
        context: &str,
        function: &mut Function,
    ) -> Result<PassReport, VerifyError> {
        let _ = writeln!(self.text, ";; {context}");
        self.text.push_str("== input\n");
        print_into(&mut self.text, function);
        let text = &mut self.text;
        run_safe_pipeline_observed(function, &mut |pass, changed, function| {
            if changed {
                let _ = writeln!(text, "== {pass}");
                print_into(text, function);
            } else {
                let _ = writeln!(text, "== {pass} (unchanged)");
            }
        })
    }

    /// The finished dump text.
    pub(crate) fn finish(self) -> String {
        self.text
    }
}

/// Appends the printed form of `function` to `text`.
fn print_into(text: &mut String, function: &Function) {
    let module = Module {
        functions: vec![function.clone()],
        ..Module::default()
    };
    text.push_str(&print_module(&module));
}

#[cfg(test)]
#[path = "../../tests/unit/ir_adapter/dump/mod.rs"]
mod tests;
