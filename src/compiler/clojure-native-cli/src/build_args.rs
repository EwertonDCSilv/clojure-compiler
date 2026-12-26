//! Arguments of `clojure-native build`: the source file, the output path, the
//! code-generation options, the report paths and the resolution roots.
//!
//! [`parse`] returns the Portuguese message of the first invalid argument
//! instead of printing it, so `cmd_build` stays the only place that writes to
//! stderr and the parser is unit-testable.

use crate::build_reports::Requested;
use clojure_codegen::{IrExperiment, IrOptimizationMode, OptimizationLevel};
use std::fmt::Display;
use std::path::PathBuf;
use std::str::FromStr;

/// The options of one `build` invocation.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct BuildArgs {
    /// The source file, the only positional argument.
    pub path: String,
    /// `-o`/`--output`; `None` selects the default output next to the source.
    pub output: Option<String>,
    /// `--opt-level`.
    pub optimization_level: Option<OptimizationLevel>,
    /// `--ir-opt`.
    pub ir_optimization: Option<IrOptimizationMode>,
    /// `--ir-experiment`.
    pub ir_experiment: Option<IrExperiment>,
    /// The report files: `--ir-stats`, `--link-report`, `--ir-dump` and
    /// `--ir-dump-fn`.
    pub reports: Requested,
    /// Every `--source-path`, in order.
    pub source_paths: Vec<PathBuf>,
    /// Every `--resource-path`, in order.
    pub resource_roots: Vec<PathBuf>,
}

/// The messages of a flag whose value parses into an option enum.
struct EnumFlag {
    /// The message when the value is missing.
    missing: &'static str,
    /// The prefix of the message when the value does not parse.
    invalid: &'static str,
}

const OPT_LEVEL: EnumFlag = EnumFlag {
    missing: "--opt-level requer um valor: none, speed ou speed-and-size",
    invalid: "nível de otimização inválido",
};
const IR_OPT: EnumFlag = EnumFlag {
    missing: "--ir-opt requer um valor: none ou safe",
    invalid: "modo de IR inválido",
};
const IR_EXPERIMENT: EnumFlag = EnumFlag {
    missing: "--ir-experiment requer um valor: none ou adr15",
    invalid: "experimento de IR inválido",
};

/// Parses the `build` arguments left after the JVM and JDK-emulation options.
///
/// # Errors
///
/// Returns the message of the first missing or invalid value, unknown option or
/// second positional argument, in argument order; the usage line when no
/// source file is given; then the message of an `--ir-dump` without
/// `--ir-opt safe` or an `--ir-dump-fn` without `--ir-dump`.
pub(crate) fn parse(args: &[String]) -> Result<BuildArgs, String> {
    let mut build = BuildArgs::default();
    let mut path = None;
    let mut i = 0;
    while i < args.len() {
        i += parse_one(args, i, &mut build, &mut path)?;
    }
    build.path =
        path.ok_or_else(|| "uso: clojure-native build <arquivo.clj> [-o saída]".to_string())?;
    check_ir_dump(&build)?;
    Ok(build)
}

/// Rejects an IR dump without the optimization IR, which is the only code it
/// can show, and a dump filter without a dump.
fn check_ir_dump(build: &BuildArgs) -> Result<(), String> {
    let safe = build.ir_optimization == Some(IrOptimizationMode::Safe);
    if build.reports.ir_dump.is_some() && !safe {
        return Err("--ir-dump requer --ir-opt safe".to_string());
    }
    if build.reports.ir_dump_function.is_some() && build.reports.ir_dump.is_none() {
        return Err("--ir-dump-fn requer --ir-dump".to_string());
    }
    Ok(())
}

/// Applies `args[i]`, with its value when the flag takes one, and returns how
/// many arguments it consumed. `-o` without a value leaves the output unset.
fn parse_one(
    args: &[String],
    i: usize,
    build: &mut BuildArgs,
    path: &mut Option<String>,
) -> Result<usize, String> {
    let value = args.get(i + 1);
    match args[i].as_str() {
        "-o" | "--output" => build.output = value.cloned(),
        flag @ ("--source-path" | "--resource-path") => {
            let value = value.ok_or_else(|| format!("{flag} requer um diretório"))?;
            let roots = match flag {
                "--source-path" => &mut build.source_paths,
                _ => &mut build.resource_roots,
            };
            roots.push(PathBuf::from(value));
        }
        "--opt-level" => build.optimization_level = Some(enum_value(value, &OPT_LEVEL)?),
        "--ir-opt" => build.ir_optimization = Some(enum_value(value, &IR_OPT)?),
        "--ir-experiment" => build.ir_experiment = Some(enum_value(value, &IR_EXPERIMENT)?),
        flag @ ("--ir-stats" | "--link-report" | "--ir-dump") => {
            let value = value.ok_or_else(|| format!("{flag} requer um caminho de saída"))?;
            let report = match flag {
                "--ir-stats" => &mut build.reports.ir_stats,
                "--link-report" => &mut build.reports.link_report,
                _ => &mut build.reports.ir_dump,
            };
            *report = Some(PathBuf::from(value));
        }
        "--ir-dump-fn" => {
            let value = value.ok_or("--ir-dump-fn requer um nome de função")?;
            build.reports.ir_dump_function = Some(value.clone());
        }
        option if option.starts_with('-') => {
            return Err(format!("opção de build desconhecida: {option}"));
        }
        other if path.is_some() => return Err(format!("argumento inesperado no build: {other}")),
        other => {
            *path = Some(other.to_string());
            return Ok(1);
        }
    }
    Ok(2)
}

/// Parses the value of an enum flag, with the flag's messages on failure.
fn enum_value<T>(value: Option<&String>, flag: &EnumFlag) -> Result<T, String>
where
    T: FromStr,
    T::Err: Display,
{
    let value = value.ok_or_else(|| flag.missing.to_string())?;
    value
        .parse()
        .map_err(|message| format!("{} `{value}`; {message}", flag.invalid))
}

#[cfg(test)]
#[path = "../tests/unit/build_args/mod.rs"]
mod tests;
