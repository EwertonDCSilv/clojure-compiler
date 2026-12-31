//! Unit tests for runtime_modules.rs: the manifest covers the runtime's
//! fragments, and the resolver closes, orders and rejects module sets.

use super::*;

const RUNTIME_ALL: &str = include_str!("../../../runtime/runtime_all.c");

/// A module for the resolver tests.
const fn module(id: &'static str, requires: &'static [&'static str]) -> RuntimeModule {
    RuntimeModule {
        id,
        abi_version: RUNTIME_ABI_VERSION,
        fragments: &[],
        requires,
        system_libs: &[],
    }
}

fn ids(modules: &[&RuntimeModule]) -> Vec<&'static str> {
    modules.iter().map(|module| module.id).collect()
}

#[test]
fn every_fragment_belongs_to_exactly_one_module_in_include_order() {
    let included: Vec<&str> = RUNTIME_ALL
        .lines()
        .filter_map(|line| line.strip_prefix("#include \""))
        .filter_map(|rest| rest.strip_suffix('"'))
        .collect();
    let mut listed: Vec<&str> = MODULES
        .iter()
        .flat_map(|m| m.fragments.iter().copied())
        .collect();
    assert_eq!(
        listed.len(),
        included.len(),
        "a fragment is listed twice or missing"
    );
    listed.sort_unstable();
    let mut expected = included.clone();
    expected.sort_unstable();
    assert_eq!(listed, expected);
}

#[test]
fn core_comes_first_and_requires_nothing() {
    assert_eq!(MODULES[0].id, "core");
    assert!(MODULES[0].requires.is_empty());
    assert!(MODULES.iter().all(|m| m.abi_version == RUNTIME_ABI_VERSION));
}

/// The collector's fragments are their own manifest item inside `core`
/// (#1170): each is a `core` fragment, in include order, and a program that
/// imports nothing still links `core` alone.
#[test]
fn the_gc_fragments_are_an_item_of_core() {
    assert_eq!(
        GC_FRAGMENTS,
        ["10_gc.c", "11_gc_heap.c", "12_gc_generations.c"]
    );
    let core = MODULES[0].fragments;
    let positions: Vec<usize> = GC_FRAGMENTS
        .iter()
        .map(|file| {
            core.iter()
                .position(|f| f == file)
                .expect("a core fragment")
        })
        .collect();
    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(link_plan(&[]).expect("plan").modules, ["core"]);
}

#[test]
fn only_math_links_libm() {
    let with_libm: Vec<&str> = MODULES
        .iter()
        .filter(|m| m.system_libs.contains(&SystemLibrary::Math))
        .map(|m| m.id)
        .collect();
    assert_eq!(with_libm, ["math"]);
    assert_eq!(SystemLibrary::Math.link_flag(), "-lm");
}

#[test]
fn the_closure_places_requirements_first() {
    let resolved = resolve(MODULES, &["process"]).expect("resolves");
    assert_eq!(ids(&resolved), ["core", "io", "process"]);
    let resolved = resolve(MODULES, &["reader"]).expect("resolves");
    assert_eq!(ids(&resolved), ["core", "regex", "reader"]);
}

#[test]
fn the_order_does_not_depend_on_the_roots_order_or_repetition() {
    let a = resolve(MODULES, &["reader", "math", "core"]).expect("resolves");
    let b = resolve(MODULES, &["core", "math", "reader", "math"]).expect("resolves");
    assert_eq!(ids(&a), ids(&b));
    assert_eq!(ids(&a), ["core", "math", "regex", "reader"]);
    assert!(resolve(MODULES, &[]).expect("resolves").is_empty());
}

#[test]
fn system_libraries_are_unique_and_follow_the_selection() {
    let math = resolve(MODULES, &["math", "process"]).expect("resolves");
    assert_eq!(system_libraries(&math), [SystemLibrary::Math]);
    let plain = resolve(MODULES, &["reader", "process"]).expect("resolves");
    assert!(system_libraries(&plain).is_empty());
}

#[test]
fn a_cycle_is_reported_from_its_first_module() {
    const CYCLIC: &[RuntimeModule] = &[
        module("core", &[]),
        module("a", &["core", "b"]),
        module("b", &["c"]),
        module("c", &["a"]),
    ];
    let error = resolve(CYCLIC, &["a"]).unwrap_err();
    assert_eq!(error, ResolveError::Cycle(vec!["a", "b", "c", "a"]));
    assert_eq!(
        error.to_string(),
        "ciclo entre módulos de runtime: a → b → c → a"
    );
    const SELF: &[RuntimeModule] = &[module("s", &["s"])];
    assert_eq!(
        resolve(SELF, &["s"]).unwrap_err(),
        ResolveError::Cycle(vec!["s", "s"])
    );
}

#[test]
fn an_unknown_root_or_requirement_is_reported() {
    let error = resolve(MODULES, &["gpu"]).unwrap_err();
    assert_eq!(error.to_string(), "módulo de runtime desconhecido: gpu");
    const BROKEN: &[RuntimeModule] = &[module("core", &[]), module("a", &["core", "ghost"])];
    let error = resolve(BROKEN, &["a"]).unwrap_err();
    assert_eq!(
        error,
        ResolveError::UnknownModule {
            id: "ghost".into(),
            required_by: Some("a"),
        }
    );
    assert_eq!(
        error.to_string(),
        "o módulo de runtime a requer o módulo ausente ghost"
    );
}

#[test]
fn a_module_of_another_abi_is_rejected() {
    const OLD: &[RuntimeModule] = &[RuntimeModule {
        id: "old",
        abi_version: RUNTIME_ABI_VERSION + 1,
        fragments: &[],
        requires: &[],
        system_libs: &[],
    }];
    let error = resolve(OLD, &["old"]).unwrap_err();
    assert_eq!(
        error.to_string(),
        format!(
            "o módulo de runtime old declara a ABI {}, mas o runtime usa a ABI {}",
            RUNTIME_ABI_VERSION + 1,
            RUNTIME_ABI_VERSION
        )
    );
}
