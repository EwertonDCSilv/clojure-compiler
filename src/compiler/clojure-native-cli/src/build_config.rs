//! `clojure-native build --print-build-config`: the effective configuration
//! of a build, printed instead of building (#1474).
//!
//! Benchmark runners record it for each compiler they measure. A wrapper
//! that injects flags into `build`, such as `--ir-pipeline integral`, passes
//! them on to this report too, so the report names the configuration the
//! measured binaries were built with. Each line is `key=value`; an omitted
//! flag reads as its default.

use crate::build_args::{self, CodegenArgs, IrPipeline};
use crate::{jdk_emulation, jvm_link};
use clojure_analyzer::JdkEmulation;
use clojure_codegen::{IrExperiment, IrOptimizationMode, OptimizationLevel};

/// The flag that turns `build` into a configuration report.
pub(crate) const FLAG: &str = "--print-build-config";

/// Whether the `build` arguments `args` ask for the configuration report.
pub(crate) fn requested(args: &[String]) -> bool {
    args.iter().any(|arg| arg == FLAG)
}

/// The effective configuration of the `build` arguments `args`: the
/// pipeline, the IR mode, the experiment, the Cranelift level, the JVM bridge,
/// the JDK emulation, and the arguments themselves without [`FLAG`]. The
/// source file is optional.
///
/// # Errors
///
/// Returns the message `build` gives the first invalid argument.
pub(crate) fn report(args: &[String]) -> Result<String, String> {
    let arguments: Vec<String> = args.iter().filter(|arg| *arg != FLAG).cloned().collect();
    let (rest, jvm) = jvm_link::take_options(&arguments)?;
    let (rest, emulation) = jdk_emulation::take_option(&rest, jvm.enabled);
    let build = build_args::parse_options(&rest)?;
    Ok(format!(
        "{}jvm_interop={}\njdk_emulation={}\narguments={}\n",
        codegen_lines(&build.codegen),
        jvm.enabled,
        emulation_name(emulation),
        arguments.join(" ")
    ))
}

/// The lines of the code-generation flags, defaults included.
fn codegen_lines(codegen: &CodegenArgs) -> String {
    let options = codegen.options();
    let pipeline = match codegen.ir_pipeline.unwrap_or_default() {
        IrPipeline::Direct => "direct",
        IrPipeline::Integral => "integral",
    };
    let ir_opt = match options.ir_optimization {
        IrOptimizationMode::None => "none",
        IrOptimizationMode::Safe => "safe",
    };
    let experiment = match options.ir_experiment {
        IrExperiment::None => "none",
        IrExperiment::Adr15 => "adr15",
    };
    let level = match options.optimization_level {
        OptimizationLevel::None => "none",
        OptimizationLevel::Speed => "speed",
        OptimizationLevel::SpeedAndSize => "speed-and-size",
    };
    format!(
        "ir_pipeline={pipeline}\nir_opt={ir_opt}\nir_experiment={experiment}\nopt_level={level}\n"
    )
}

/// The spelling of `emulation`.
fn emulation_name(emulation: JdkEmulation) -> &'static str {
    match emulation {
        JdkEmulation::Enabled => "enabled",
        JdkEmulation::Disabled => "disabled",
    }
}

#[cfg(test)]
#[path = "../tests/unit/build_config/mod.rs"]
mod tests;
