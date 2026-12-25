//! Why each runtime module is in an executable (#1211).
//!
//! [`link_report`] explains a [`LinkPlan`] line by line: `core` is always
//! linked, a module is linked because the program imports one of its
//! symbols or because a linked module requires it, and a platform library
//! is linked by a module. The report is a pure function of the sorted
//! symbol set, so the same program gets the same report; `clojure-native
//! build --link-report FILE` writes it.
//!
//! Format, one tab-separated record per line after a `#` header:
//!
//! ```text
//! module   core    always
//! module   math    symbol       cljn_math
//! module   regex   required-by  reader
//! library  -lm     module       math
//! ```

use super::link_plan::symbol_modules;
use super::{link_plan, LinkPlan, ResolveError, MODULES};
use std::fmt::Write;

/// The first line of every report.
const HEADER: &str = "# clojure-native link report v1: kind, name, reason, detail";

/// The link report of a program that imports the runtime `symbols`.
///
/// # Errors
///
/// As [`link_plan()`].
pub fn link_report(symbols: &[String]) -> Result<String, ResolveError> {
    let plan = link_plan(symbols)?;
    Ok(render(&plan, symbols))
}

/// The report of `plan`, whose program imports `symbols`.
fn render(plan: &LinkPlan, symbols: &[String]) -> String {
    let owners = symbol_modules();
    let mut sorted: Vec<&str> = symbols.iter().map(String::as_str).collect();
    sorted.sort_unstable();
    sorted.dedup();
    let mut out = format!("{HEADER}\n");
    for &id in &plan.modules {
        if id == "core" {
            out.push_str("module\tcore\talways\n");
        }
        for symbol in sorted
            .iter()
            .filter(|symbol| id != "core" && owners.get(**symbol) == Some(&id))
        {
            let _ = writeln!(out, "module\t{id}\tsymbol\t{symbol}");
        }
        for user in requirers(plan, id) {
            let _ = writeln!(out, "module\t{id}\trequired-by\t{user}");
        }
    }
    for library in &plan.system_libs {
        for module in MODULES
            .iter()
            .filter(|module| plan.modules.contains(&module.id))
        {
            if module.system_libs.contains(library) {
                let _ = writeln!(
                    out,
                    "library\t{}\tmodule\t{}",
                    library.link_flag(),
                    module.id
                );
            }
        }
    }
    out
}

/// The linked modules of `plan` that require module `id`, in plan order;
/// `core` is never listed, since it is always linked.
fn requirers<'a>(plan: &'a LinkPlan, id: &'a str) -> impl Iterator<Item = &'static str> + 'a {
    MODULES
        .iter()
        .filter(move |module| plan.modules.contains(&module.id) && id != "core")
        .filter(move |module| module.requires.contains(&id))
        .map(|module| module.id)
}

#[cfg(test)]
#[path = "../../tests/unit/runtime_modules/link_report/mod.rs"]
mod tests;
