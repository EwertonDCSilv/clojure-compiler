//! Cranelift settings derived from backend options.

use super::{CodegenOptions, OptimizationLevel};
use cranelift_codegen::settings::{self, Configurable};

#[test]
fn settings_carry_the_optimization_level() {
    let speed = CodegenOptions::optimized_for_speed().cranelift_settings();
    assert!(speed.contains(&("opt_level", "speed")));
    let none = CodegenOptions::unoptimized().cranelift_settings();
    assert!(none.contains(&("opt_level", "none")));
    let size = CodegenOptions {
        optimization_level: OptimizationLevel::SpeedAndSize,
        ..CodegenOptions::unoptimized()
    };
    assert!(size
        .cranelift_settings()
        .contains(&("opt_level", "speed_and_size")));
}

#[test]
fn debug_builds_verify_the_ir_and_release_builds_do_not() {
    let expected = if cfg!(debug_assertions) {
        "true"
    } else {
        "false"
    };
    let settings = CodegenOptions::default().cranelift_settings();
    assert!(settings.contains(&("enable_verifier", expected)));
    assert!(settings.contains(&("is_pic", "true")));
}

#[test]
fn every_setting_is_accepted_by_cranelift() {
    let mut builder = settings::builder();
    for (name, value) in CodegenOptions::optimized_for_speed().cranelift_settings() {
        builder.set(name, value).unwrap();
    }
    let flags = settings::Flags::new(builder);
    assert!(flags.is_pic());
    assert_eq!(flags.enable_verifier(), cfg!(debug_assertions));
}
