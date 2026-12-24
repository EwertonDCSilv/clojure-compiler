//! The interpreter the tests evaluate in: the bootstrap core and the tranche
//! of the compiled core, as the CLI's build session builds it (#1197, #1198).

use clojure_interp::Interp;

/// The compiled core the CLI embeds.
const CORE_COMPILED: &str = include_str!("../../../clojure-native-cli/src/core_compiled.clj");

/// A fresh interpreter with the bootstrap core and the compiled tranche.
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
    Ok(interp)
}
