//! Unit tests for runtime_modules/link_report.rs.

use super::*;

fn report(symbols: &[&str]) -> String {
    let symbols: Vec<String> = symbols.iter().map(|s| s.to_string()).collect();
    link_report(&symbols).unwrap()
}

#[test]
fn a_core_only_program_reports_core_always() {
    assert_eq!(
        report(&["cljn_print"]),
        format!("{HEADER}\nmodule\tcore\talways\n")
    );
}

#[test]
fn modules_report_their_imported_symbols_sorted_and_their_libraries() {
    let text = report(&["cljn_math", "cljn_print", "cljn_math"]);
    assert_eq!(
        text,
        format!(
            "{HEADER}\nmodule\tcore\talways\nmodule\tmath\tsymbol\tcljn_math\nlibrary\t-lm\tmodule\tmath\n"
        )
    );
}

#[test]
fn a_required_module_names_the_module_that_requires_it() {
    let text = report(&["cljn_process_control"]);
    assert!(
        text.contains("module\tio\trequired-by\tprocess\n"),
        "{text}"
    );
    assert!(
        text.contains("module\tprocess\tsymbol\tcljn_process_control\n"),
        "{text}"
    );
    assert!(!text.contains("library"), "{text}");
}

#[test]
fn the_report_depends_only_on_the_symbol_set() {
    assert_eq!(
        report(&["cljn_math", "cljn_process_control"]),
        report(&["cljn_process_control", "cljn_math", "cljn_math"])
    );
}
