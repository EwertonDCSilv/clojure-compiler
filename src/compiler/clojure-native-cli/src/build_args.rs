//! Arguments of `clojure-native build`: the source file, the output path, the
//! code-generation options and pipeline, the report paths and the resolution
//! roots.
//!
//! [`parse`] returns the Portuguese message of the first invalid argument
//! instead of printing it, so `cmd_build` stays the only place that writes to
//! stderr and the parser is unit-testable.

use crate::build_reports::Requested;
use clojure_codegen::{CodegenOptions, IrExperiment, IrOptimizationMode, OptimizationLevel};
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
    /// The code-generation options and the pipeline that lowers the program.
    pub codegen: CodegenArgs,
    /// The report files: `--ir-stats`, `--link-report`, `--ir-dump` and
    /// `--ir-dump-fn`.
    pub reports: Requested,
    /// Every `--source-path`, in order.
    pub source_paths: Vec<PathBuf>,
    /// Every `--resource-path`, in order.
    pub resource_roots: Vec<PathBuf>,
}

/// The code-generation flags of one build; an omitted flag is `None`.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct CodegenArgs {
    /// `--opt-level`.
    pub optimization_level: Option<OptimizationLevel>,
    /// `--ir-opt`.
    pub ir_optimization: Option<IrOptimizationMode>,
    /// `--ir-experiment`.
    pub ir_experiment: Option<IrExperiment>,
    /// `--ir-pipeline`, a diagnostic flag outside the help (D58 of #508).
    pub ir_pipeline: Option<IrPipeline>,
}

impl CodegenArgs {
    /// The code-generation options, with each omitted flag at its default:
    /// `none` for the optimization level, the IR mode and the experiment.
    pub(crate) fn options(&self) -> CodegenOptions {
        CodegenOptions {
            optimization_level: self.optimization_level.unwrap_or(OptimizationLevel::None),
            ir_optimization: self.ir_optimization.unwrap_or(IrOptimizationMode::None),
            ir_experiment: self.ir_experiment.unwrap_or(IrExperiment::None),
        }
    }
}

/// The pipeline that lowers the analyzed program to the object.
///
/// `Direct` is the analyzer-AST emitter that every public mode uses, `--ir-opt
/// safe` included. `Integral` lowers the whole program to the IR, with no pass,
/// and compiles it with the IR backend: the IR baseline of ADR-0034 D2, which
/// has no public spelling before the direct path is retired.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum IrPipeline {
    /// The direct analyzer-AST emitter.
    #[default]
    Direct,
    /// The whole program through `clojure-ir-lower` and the IR backend.
    Integral,
}

impl FromStr for IrPipeline {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "direct" => Ok(Self::Direct),
            "integral" => Ok(Self::Integral),
            _ => Err("esperado: direct ou integral"),
        }
    }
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
const IR_PIPELINE: EnumFlag = EnumFlag {
    missing: "--ir-pipeline requer um valor: direct ou integral",
    invalid: "pipeline de IR inválido",
};

/// Parses the `build` arguments left after the JVM and JDK-emulation options.
///
/// # Errors
///
/// Returns the message of the first missing or invalid value, unknown option or
/// second positional argument, in argument order; the usage line when no
/// source file is given; then the message of an `--ir-dump` without
/// `--ir-opt safe` or an `--ir-dump-fn` without `--ir-dump`; then the message
/// of an integral pipeline with an option it would ignore.
pub(crate) fn parse(args: &[String]) -> Result<BuildArgs, String> {
    let (build, path) = scan(args)?;
    let path =
        path.ok_or_else(|| "uso: clojure-native build <arquivo.clj> [-o saída]".to_string())?;
    checked(BuildArgs { path, ..build })
}

/// Parses `args` as [`parse`] does, except that the source file is optional:
/// without one, `path` is empty. `--print-build-config` reports the options
/// of a build without building it (#1474).
///
/// # Errors
///
/// Returns the messages of [`parse`], except the usage line.
pub(crate) fn parse_options(args: &[String]) -> Result<BuildArgs, String> {
    let (build, path) = scan(args)?;
    checked(BuildArgs {
        path: path.unwrap_or_default(),
        ..build
    })
}

/// Applies every argument of `args` in order and returns the options with the
/// positional source file, if any.
fn scan(args: &[String]) -> Result<(BuildArgs, Option<String>), String> {
    let mut build = BuildArgs::default();
    let mut path = None;
    let mut i = 0;
    while i < args.len() {
        i += parse_one(args, i, &mut build, &mut path)?;
    }
    Ok((build, path))
}

/// `build` after the checks of option combinations.
fn checked(build: BuildArgs) -> Result<BuildArgs, String> {
    check_ir_dump(&build)?;
    check_ir_pipeline(&build)?;
    Ok(build)
}

/// Rejects an IR dump without the optimization IR, which is the only code it
/// can show, and a dump filter without a dump.
fn check_ir_dump(build: &BuildArgs) -> Result<(), String> {
    let safe = build.codegen.ir_optimization == Some(IrOptimizationMode::Safe);
    if build.reports.ir_dump.is_some() && !safe {
        return Err("--ir-dump requer --ir-opt safe".to_string());
    }
    if build.reports.ir_dump_function.is_some() && build.reports.ir_dump.is_none() {
        return Err("--ir-dump-fn requer --ir-dump".to_string());
    }
    Ok(())
}

/// Rejects the integral pipeline with an option that only the direct
/// pipeline honors: it runs only the SCCP facts (#1163), not the safe
/// profile, so `--ir-opt safe`, an experiment and an IR dump would be ignored
/// instead of applied.
fn check_ir_pipeline(build: &BuildArgs) -> Result<(), String> {
    let codegen = &build.codegen;
    if codegen.ir_pipeline != Some(IrPipeline::Integral) {
        return Ok(());
    }
    let safe = codegen.ir_optimization == Some(IrOptimizationMode::Safe);
    let experiment = codegen
        .ir_experiment
        .is_some_and(|experiment| experiment != IrExperiment::None);
    if safe || experiment || build.reports.ir_dump.is_some() {
        return Err(
            "--ir-pipeline integral não aceita --ir-opt safe, --ir-experiment nem --ir-dump"
                .to_string(),
        );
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
        "--opt-level" => build.codegen.optimization_level = Some(enum_value(value, &OPT_LEVEL)?),
        "--ir-opt" => build.codegen.ir_optimization = Some(enum_value(value, &IR_OPT)?),
        "--ir-experiment" => {
            build.codegen.ir_experiment = Some(enum_value(value, &IR_EXPERIMENT)?);
        }
        "--ir-pipeline" => build.codegen.ir_pipeline = Some(enum_value(value, &IR_PIPELINE)?),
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
