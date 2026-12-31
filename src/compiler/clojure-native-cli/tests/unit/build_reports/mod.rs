//! Unit tests for build_reports.rs: the pipeline selection of #508.

use super::*;
use clojure_analyzer::Ast;

/// The process entry the IR backend names `main`'s body; the direct emitter
/// never defines it, so its presence proves which pipeline built the object.
const IR_MAIN: &[u8] = b"__cljn_ir_main";

fn program(main_body: Vec<Ast>) -> Program {
    Program {
        functions: Vec::new(),
        main_body,
        main_local_count: 0,
        global_count: 0,
    }
}

fn integral() -> CodegenArgs {
    CodegenArgs {
        ir_pipeline: Some(IrPipeline::Integral),
        ..CodegenArgs::default()
    }
}

fn names_ir_main(object: &[u8]) -> bool {
    object
        .windows(IR_MAIN.len())
        .any(|window| window == IR_MAIN)
}

/// The integral pipeline builds the object with the IR backend, and the
/// default and `direct` pipelines keep the direct emitter.
#[test]
fn the_pipeline_flag_selects_the_backend_that_builds_the_object() {
    let program = program(vec![Ast::Int(1)]);
    let reports = Requested::default();
    let built = compile(&program, &integral(), &reports).expect("integral");
    assert!(names_ir_main(&built.object));
    for pipeline in [None, Some(IrPipeline::Direct)] {
        let codegen = CodegenArgs {
            ir_pipeline: pipeline,
            ..CodegenArgs::default()
        };
        let built = compile(&program, &codegen, &reports).expect("direct");
        assert!(!names_ir_main(&built.object), "{pipeline:?}");
    }
}

/// A program the IR cannot lower fails the integral build with the Portuguese
/// lowering message: no object, and no fallback to the direct emitter.
#[test]
fn a_lowering_failure_fails_the_integral_build_without_fallback() {
    let program = program(vec![Ast::Recur(Vec::new())]);
    let error = compile(&program, &integral(), &Requested::default())
        .err()
        .expect("no object");
    let rendered = format!("{error:?}");
    assert!(rendered.contains("E0120"), "{rendered}");
    assert!(rendered.contains("modo IR integral: main: "), "{rendered}");
}
