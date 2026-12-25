//! Unit tests for runtime_modules/link_plan.rs: imported symbols select their
//! modules and libraries, and the manifest agrees with the inventory.

use super::*;

fn plan(symbols: &[&str]) -> LinkPlan {
    let symbols: Vec<String> = symbols.iter().map(|s| s.to_string()).collect();
    link_plan(&symbols).expect("the shipped manifest resolves")
}

/// The module of `fragment`, which the manifest must list.
fn owner(fragment: &str) -> &'static str {
    module_of(fragment).unwrap_or_else(|| panic!("{fragment} is in no module"))
}

#[test]
fn a_program_without_runtime_imports_links_only_core() {
    let plan = plan(&[]);
    assert_eq!(plan.modules, ["core"]);
    assert!(plan.system_libs.is_empty());
    assert!(plan.link_flags().is_empty());
}

#[test]
fn a_math_import_links_the_math_module_and_libm() {
    let plan = plan(&["cljn_math", "cljn_print"]);
    assert_eq!(plan.modules, ["core", "math"]);
    assert!(plan.links(SystemLibrary::Math));
    assert_eq!(plan.link_flags(), ["-lm"]);
}

#[test]
fn the_system_clocks_live_in_process_without_libm() {
    let plan = plan(&["cljn_process_control"]);
    assert_eq!(plan.modules, ["core", "io", "process"]);
    assert!(!plan.links(SystemLibrary::Math));
}

#[test]
fn a_symbol_missing_from_the_inventory_maps_to_core() {
    assert_eq!(plan(&["not_a_runtime_symbol"]).modules, ["core"]);
}

#[test]
fn the_plan_depends_only_on_the_symbol_set() {
    assert_eq!(
        plan(&["cljn_process_control", "cljn_math"]),
        plan(&["cljn_math", "cljn_process_control"])
    );
}

#[test]
fn exported_symbols_reads_only_export_records_of_listed_fragments() {
    let inventory = "define\t82_math.c\tcljn_math\texport\n\
                     define\t82_math.c\tjava_round\tlocal\n\
                     define\tunknown.c\tghost\texport\n\
                     require\t140_reader.c\t99_regex_match.c\tcljn_regex_compile\n";
    let owners = exported_symbols(inventory);
    assert_eq!(owners.len(), 1);
    assert_eq!(owners["cljn_math"], "math");
}

#[test]
fn every_inter_module_reference_of_the_inventory_is_a_declared_requirement() {
    // The GC reaches optional modules only through registered roots and
    // finalizers (#1208), so core requires nothing.
    let mut undeclared = Vec::new();
    for line in INVENTORY.lines() {
        let ["require", from, to, symbol] = line.split('\t').collect::<Vec<_>>()[..] else {
            continue;
        };
        let (from, to) = (owner(from), owner(to));
        let declared = MODULES
            .iter()
            .find(|module| module.id == from)
            .is_some_and(|module| module.requires.contains(&to));
        if from != to && !declared {
            undeclared.push(format!("{from} → {to} ({symbol})"));
        }
    }
    assert!(
        undeclared.is_empty(),
        "undeclared module edges: {undeclared:?}"
    );
}

#[test]
fn only_modules_that_link_libm_use_its_symbols() {
    for line in INVENTORY.lines() {
        let ["platform", fragment, "libm.so.6", symbol] = line.split('\t').collect::<Vec<_>>()[..]
        else {
            continue;
        };
        let module = MODULES
            .iter()
            .find(|module| module.id == owner(fragment))
            .unwrap();
        assert!(
            module.system_libs.contains(&SystemLibrary::Math),
            "{fragment} uses {symbol} from libm, but module {} does not link it",
            module.id
        );
    }
}

#[test]
fn every_cross_module_symbol_is_declared_for_the_per_module_build() {
    let declared: String = crate::runtime_modules::SHARED_FRAGMENTS
        .iter()
        .map(|file| crate::runtime_modules::fragment_source(file).unwrap())
        .collect();
    let is_declared = |symbol: &str| {
        declared.match_indices(symbol).any(|(at, _)| {
            let before = declared[..at].chars().next_back();
            let after = declared[at + symbol.len()..].chars().next();
            !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
                && matches!(after, Some('(' | '[' | ';'))
        })
    };
    let mut missing = Vec::new();
    for line in INVENTORY.lines() {
        let ["require", from, to, symbol] = line.split('\t').collect::<Vec<_>>()[..] else {
            continue;
        };
        if owner(from) != owner(to) && !is_declared(symbol) {
            missing.push(format!("{from} → {to}: {symbol}"));
        }
    }
    assert!(
        missing.is_empty(),
        "add to runtime/02_internal.c: {missing:?}"
    );
}
