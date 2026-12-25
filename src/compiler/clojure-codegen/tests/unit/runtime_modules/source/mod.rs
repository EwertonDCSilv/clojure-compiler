//! Unit tests for runtime_modules/source.rs: fragment slices and module
//! translation units.

use super::*;
use crate::runtime_modules::MODULES;

#[test]
fn fragments_slice_the_amalgamation_exactly() {
    let joined: String = RUNTIME_FRAGMENTS
        .iter()
        .map(|(path, _)| fragment_source(path.rsplit('/').next().unwrap()).unwrap())
        .collect();
    assert_eq!(joined, RUNTIME_C);
    assert_eq!(
        fragment_source("10_gc.c").unwrap(),
        include_str!("../../../../runtime/10_gc.c")
    );
    assert!(fragment_source("missing.c").is_none());
}

#[test]
fn a_module_source_is_the_shared_fragments_then_its_own() {
    let math = MODULES.iter().find(|module| module.id == "math").unwrap();
    let source = module_source(math);
    assert!(source.starts_with("#define CLJN_SPLIT_RUNTIME 1\n"));
    let types = source.find(fragment_source("00_types.c").unwrap()).unwrap();
    let internal = source
        .find(fragment_source("02_internal.c").unwrap())
        .unwrap();
    let own = source.find(fragment_source("82_math.c").unwrap()).unwrap();
    assert!(types < internal && internal < own);
    assert!(source.ends_with(fragment_source("82_math.c").unwrap()));
}

#[test]
fn the_core_source_holds_each_shared_fragment_once() {
    let core = MODULES.iter().find(|module| module.id == "core").unwrap();
    let source = module_source(core);
    let abi = fragment_source("01_abi.c").unwrap();
    assert_eq!(source.matches(abi).count(), 1);
    assert!(source.contains(fragment_source("10_gc.c").unwrap()));
    assert!(!source.contains(fragment_source("130_io.c").unwrap()));
}
