//! The optional report files of `clojure-native build`: the structural
//! lowering metrics (`--ir-stats`), the runtime link report
//! (`--link-report`, #1211) and the optimization-IR dump (`--ir-dump`, #494).

use clojure_analyzer::Program;
use clojure_codegen::{CodegenOptions, CompiledObject};
use clojure_diagnostics::Diagnostics;
use std::path::{Path, PathBuf};

/// The report files one build asked for.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Requested {
    /// `--ir-stats` output path.
    pub ir_stats: Option<PathBuf>,
    /// `--link-report` output path.
    pub link_report: Option<PathBuf>,
    /// `--ir-dump` output path.
    pub ir_dump: Option<PathBuf>,
    /// `--ir-dump-fn`: the function the dump keeps, as `ns/name` or linkage.
    pub ir_dump_function: Option<String>,
}

/// Compiles `program`, with the optimization-IR dump when `reports` asks for
/// one; the object is the same either way.
///
/// # Errors
///
/// The code-generation diagnostics.
pub(crate) fn compile(
    program: &Program,
    options: CodegenOptions,
    reports: &Requested,
) -> Result<CompiledObject, Diagnostics> {
    if reports.ir_dump.is_none() {
        return clojure_codegen::compile_program(program, options);
    }
    let function = reports.ir_dump_function.as_deref();
    clojure_codegen::compile_program_with_ir_dump(program, options, function)
}

/// Writes report `contents` to `path`, creating its parent directory.
/// `what` names the report in the Portuguese diagnostics, such as
/// `otimização` or `link`.
///
/// # Errors
///
/// Prints the diagnostic and returns `Err` when the directory or the file
/// cannot be written.
pub(crate) fn write(path: &Path, contents: &str, what: &str) -> Result<(), ()> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        if let Err(error) = std::fs::create_dir_all(parent) {
            eprintln!(
                "erro ao criar diretório do relatório de {what} {}: {error}",
                parent.display()
            );
            return Err(());
        }
    }
    std::fs::write(path, contents).map_err(|error| {
        eprintln!(
            "erro ao escrever relatório de {what} {}: {error}",
            path.display()
        );
    })
}

/// Writes the reports a build asked for from `compiled`: the structural metrics,
/// the runtime link report, then the IR dump. A link plan that cannot be
/// computed is written as a `# message` line.
///
/// # Errors
///
/// As [`write()`], stopping at the first report that cannot be written.
pub(crate) fn write_requested(compiled: &CompiledObject, reports: &Requested) -> Result<(), ()> {
    if let Some(path) = &reports.ir_stats {
        write(path, &compiled.stats.to_json(), "otimização")?;
    }
    if let Some(path) = &reports.link_report {
        let report = clojure_codegen::runtime_modules::link_report(&compiled.runtime_symbols)
            .unwrap_or_else(|error| format!("# {error}\n"));
        write(path, &report, "link")?;
    }
    if let (Some(path), Some(dump)) = (&reports.ir_dump, &compiled.ir_dump) {
        write(path, dump, "IR")?;
    }
    Ok(())
}
