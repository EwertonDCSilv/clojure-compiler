//! The interpreter the tests evaluate in: the bootstrap core, the tranche of
//! the compiled core and its on-demand definitions, as the CLI's build
//! session builds it (#1197, #1198, #1235).

use clojure_interp::{CompiledDefinitions, Interp};
use std::rc::Rc;

/// The compiled core the CLI embeds.
const CORE_COMPILED: &str = include_str!("../../../clojure-native-cli/src/core_compiled.clj");

/// A fresh interpreter with the bootstrap core, the compiled tranche and the
/// compiled core's on-demand definitions.
///
/// # Errors
///
/// Returns the message of a failure to read or load either core.
pub fn with_core() -> Result<Interp, String> {
    let mut interp = Interp::with_core()?;
    let forms =
        clojure_reader::read_all(0, CORE_COMPILED).map_err(|errors| format!("{errors:?}"))?;
    interp
        .load_compiled_tranche(&forms)
        .map_err(|error| error.msg)?;
    interp.declare_compiled_definitions(Rc::new(CompiledDefinitions::new(&forms)));
    Ok(interp)
}
