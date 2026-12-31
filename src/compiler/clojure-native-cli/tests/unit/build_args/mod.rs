//! Unit tests for build_args.rs.

use super::*;

fn args(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_string).collect()
}

fn error(text: &str) -> String {
    parse(&args(text)).expect_err(text)
}

/// Every rejected argument keeps the message `cmd_build` printed before #1411.
#[test]
fn rejected_arguments_keep_their_messages() {
    let usage = "uso: clojure-native build <arquivo.clj> [-o saída]";
    for (input, message) in [
        ("", usage),
        ("-o", usage),
        (
            "--opt-level",
            "--opt-level requer um valor: none, speed ou speed-and-size",
        ),
        (
            "--opt-level fast",
            "nível de otimização inválido `fast`; esperado: none, speed ou speed-and-size",
        ),
        ("--ir-opt", "--ir-opt requer um valor: none ou safe"),
        (
            "--ir-opt fast",
            "modo de IR inválido `fast`; esperado: none ou safe",
        ),
        (
            "--ir-experiment",
            "--ir-experiment requer um valor: none ou adr15",
        ),
        (
            "--ir-experiment x",
            "experimento de IR inválido `x`; esperado: none ou adr15",
        ),
        (
            "--ir-pipeline",
            "--ir-pipeline requer um valor: direct ou integral",
        ),
        (
            "--ir-pipeline safe",
            "pipeline de IR inválido `safe`; esperado: direct ou integral",
        ),
        ("--ir-stats", "--ir-stats requer um caminho de saída"),
        ("--link-report", "--link-report requer um caminho de saída"),
        ("--source-path", "--source-path requer um diretório"),
        ("--resource-path", "--resource-path requer um diretório"),
        ("--bogus", "opção de build desconhecida: --bogus"),
        ("a.clj b.clj", "argumento inesperado no build: b.clj"),
        (
            "--bogus a.clj b.clj",
            "opção de build desconhecida: --bogus",
        ),
    ] {
        assert_eq!(error(input), message, "{input}");
    }
}

/// A complete invocation fills every field, keeping repeated roots in order.
#[test]
fn accepted_arguments_fill_every_field() {
    let build = parse(&args(
        "a.clj -o out --opt-level speed --ir-opt safe --ir-experiment none \
         --ir-stats s.json --link-report l.txt --source-path x --source-path y \
         --resource-path r",
    ))
    .expect("valid");
    assert_eq!(
        build,
        BuildArgs {
            path: "a.clj".into(),
            output: Some("out".into()),
            codegen: CodegenArgs {
                optimization_level: Some(OptimizationLevel::Speed),
                ir_optimization: Some(IrOptimizationMode::Safe),
                ir_experiment: Some(IrExperiment::None),
                ir_pipeline: None,
            },
            reports: Requested {
                ir_stats: Some("s.json".into()),
                link_report: Some("l.txt".into()),
                ir_dump: None,
                ir_dump_function: None,
            },
            source_paths: vec!["x".into(), "y".into()],
            resource_roots: vec!["r".into()],
        }
    );
    assert_eq!(parse(&args("a.clj")).expect("minimal").output, None);
}

/// #494: `--ir-dump` takes a path and needs `--ir-opt safe`; `--ir-dump-fn`
/// takes a function name and needs `--ir-dump`.
#[test]
fn ir_dump_requires_safe_ir_and_a_path() {
    let build = parse(&args(
        "a.clj --ir-opt safe --ir-dump d.txt --ir-dump-fn user/f",
    ))
    .expect("valid dump");
    assert_eq!(build.reports.ir_dump, Some("d.txt".into()));
    assert_eq!(build.reports.ir_dump_function.as_deref(), Some("user/f"));
    for (input, message) in [
        ("a.clj --ir-dump", "--ir-dump requer um caminho de saída"),
        (
            "a.clj --ir-opt safe --ir-dump-fn",
            "--ir-dump-fn requer um nome de função",
        ),
        ("a.clj --ir-dump d.txt", "--ir-dump requer --ir-opt safe"),
        (
            "a.clj --ir-opt none --ir-dump d.txt",
            "--ir-dump requer --ir-opt safe",
        ),
        (
            "a.clj --ir-opt safe --ir-dump-fn f",
            "--ir-dump-fn requer --ir-dump",
        ),
    ] {
        assert_eq!(error(input), message, "{input}");
    }
}

/// #508: `--ir-pipeline` takes `direct` or `integral`, and the integral
/// pipeline, which runs no pass, rejects the options it would ignore.
#[test]
fn the_integral_pipeline_rejects_options_it_would_ignore() {
    for (input, pipeline) in [
        ("a.clj --ir-pipeline integral", IrPipeline::Integral),
        (
            "a.clj --ir-pipeline integral --ir-opt none",
            IrPipeline::Integral,
        ),
        (
            "a.clj --ir-pipeline integral --ir-experiment none --opt-level speed",
            IrPipeline::Integral,
        ),
        (
            "a.clj --ir-pipeline direct --ir-opt safe",
            IrPipeline::Direct,
        ),
    ] {
        let build = parse(&args(input)).expect(input);
        assert_eq!(build.codegen.ir_pipeline, Some(pipeline), "{input}");
    }
    let message = "--ir-pipeline integral não aceita --ir-opt safe, --ir-experiment nem --ir-dump";
    for input in [
        "a.clj --ir-pipeline integral --ir-opt safe",
        "a.clj --ir-opt safe --ir-experiment adr15 --ir-pipeline integral",
        "a.clj --ir-pipeline integral --ir-experiment adr15",
        "a.clj --ir-pipeline integral --ir-opt safe --ir-dump d.txt",
    ] {
        assert_eq!(error(input), message, "{input}");
    }
}

/// Omitted code-generation flags take their defaults.
#[test]
fn omitted_codegen_flags_take_their_defaults() {
    let options = CodegenArgs::default().options();
    assert_eq!(options.optimization_level, OptimizationLevel::None);
    assert_eq!(options.ir_optimization, IrOptimizationMode::None);
    assert_eq!(options.ir_experiment, IrExperiment::None);
}
