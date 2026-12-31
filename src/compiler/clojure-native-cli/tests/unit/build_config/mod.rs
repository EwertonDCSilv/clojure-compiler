//! Unit tests for build_config.rs.

use super::*;

fn args(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_string).collect()
}

/// A flag a wrapper injects shows up, every omitted flag reads as its
/// default, and no source file is needed.
#[test]
fn the_report_lists_the_effective_flags() {
    assert!(requested(&args("x.clj --print-build-config")));
    assert!(!requested(&args("x.clj -o app")));
    assert_eq!(
        report(&args("--ir-pipeline integral --print-build-config")).as_deref(),
        Ok("ir_pipeline=integral\n\
            ir_opt=none\n\
            ir_experiment=none\n\
            opt_level=none\n\
            jvm_interop=false\n\
            jdk_emulation=enabled\n\
            arguments=--ir-pipeline integral\n")
    );
}

/// Explicit values, the JVM bridge and the build's own arguments are kept.
#[test]
fn the_report_keeps_explicit_values_and_arguments() {
    let text = "app.clj -o app --opt-level speed-and-size --ir-opt safe \
                --ir-experiment adr15 --jvm-interop --print-build-config";
    assert_eq!(
        report(&args(text)).as_deref(),
        Ok("ir_pipeline=direct\n\
            ir_opt=safe\n\
            ir_experiment=adr15\n\
            opt_level=speed-and-size\n\
            jvm_interop=true\n\
            jdk_emulation=disabled\n\
            arguments=app.clj -o app --opt-level speed-and-size --ir-opt safe \
            --ir-experiment adr15 --jvm-interop\n")
    );
}

/// An invalid flag is reported with the message `build` gives it.
#[test]
fn the_report_rejects_what_build_rejects() {
    assert_eq!(
        report(&args("--ir-pipeline fast --print-build-config")),
        Err("pipeline de IR inválido `fast`; esperado: direct ou integral".to_string())
    );
    assert_eq!(
        report(&args(
            "--ir-pipeline integral --ir-opt safe --print-build-config"
        )),
        Err(
            "--ir-pipeline integral não aceita --ir-opt safe, --ir-experiment nem --ir-dump"
                .to_string()
        )
    );
}
