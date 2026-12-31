//! The optional report files of `clojure-native build`: the structural
//! lowering metrics (`--ir-stats`), the runtime link report
//! (`--link-report`, #1211) and the optimization-IR dump (`--ir-dump`, #494),
//! and the pipeline that compiles the program: the direct emitter or the
//! integral IR (`--ir-pipeline`, #508).

use crate::build_args::{CodegenArgs, IrPipeline};
use clojure_analyzer::Program;
use clojure_codegen::{CodegenOptions, CompiledObject};
use clojure_diagnostics::{Diagnostic, Diagnostics};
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

/// Compiles `program` through the pipeline `codegen` selects, with the
/// optimization-IR dump when `reports` asks for one; the object is the same
/// with and without the dump.
///
/// # Errors
///
/// The code-generation diagnostics, and for the integral pipeline the
/// lowering failure as well.
pub(crate) fn compile(
    program: &Program,
    codegen: &CodegenArgs,
    reports: &Requested,
) -> Result<CompiledObject, Diagnostics> {
    let options = codegen.options();
    if codegen.ir_pipeline == Some(IrPipeline::Integral) {
        return compile_integral(program, options);
    }
    if reports.ir_dump.is_none() {
        return clojure_codegen::compile_program(program, options);
    }
    let function = reports.ir_dump_function.as_deref();
    clojure_codegen::compile_program_with_ir_dump(program, options, function)
}

/// Lowers the whole of `program` to the IR and compiles the module with the
/// IR backend, with no pass and no fallback: a construct either path cannot
/// handle fails the build, and no object is produced (ADR-0034 D2).
///
/// # Errors
///
/// `E0120` with the Portuguese lowering message and its span, or the
/// backend's diagnostics.
fn compile_integral(
    program: &Program,
    options: CodegenOptions,
) -> Result<CompiledObject, Diagnostics> {
    let module = clojure_ir_lower::lower_program(program).map_err(|error| {
        let diagnostic = Diagnostic::error("E0120", format!("modo IR integral: {error}"));
        match error.span {
            Some(span) => diagnostic.with_span(span),
            None => diagnostic,
        }
    })?;
    clojure_codegen::compile_ir_program(&module, options).map(|compiled| compiled.object)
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

#[cfg(test)]
#[path = "../tests/unit/build_reports/mod.rs"]
mod tests;
