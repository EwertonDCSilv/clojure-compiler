//! Unit tests for data_readers.rs.

use super::*;
use clojure_span::SourceMap;

/// A registry of the single `data_readers` text `text`.
fn registry(text: &str) -> Registry {
    let mut registry = Registry::default();
    registry.add_file(99, text).expect("valid data_readers");
    registry
}

/// Reads sources `texts` in order, as the build loads them, and returns the
/// source map, their ids, and their forms with the ids that use a tag.
fn load(
    texts: &[&str],
    registry: &Registry,
) -> (SourceMap, Vec<SourceId>, Vec<SForm>, Vec<SourceId>) {
    let mut sm = SourceMap::new();
    let mut ids = Vec::new();
    let mut forms = Vec::new();
    let mut tagged = Vec::new();
    for (index, text) in texts.iter().enumerate() {
        let id = sm.add(format!("f{index}.clj"), text.to_string());
        let (read, uses_tags) = read_project_source(id, text, registry).expect("probe read");
        if uses_tags {
            tagged.push(id);
        }
        ids.push(id);
        forms.extend(read);
    }
    (sm, ids, forms, tagged)
}

const READERS: &str = "(ns app.readers) (defn read-id [v] (list 'quote (vec (reverse v))))";

#[test]
fn the_probe_keeps_registered_values_and_reports_their_use() {
    let registry = registry("{app/id app.readers/read-id}");
    let (forms, tagged) = read_project_source(0, "(prn 1)", &registry).unwrap();
    assert!(!tagged);
    assert_eq!(forms[0].node.to_string(), "(prn 1)");
    let (forms, tagged) = read_project_source(0, "(prn #app/id [1])", &registry).unwrap();
    assert!(tagged);
    assert_eq!(forms[0].node.to_string(), "(prn [1])");
    assert!(read_project_source(0, "#other/x 1", &registry).is_err());
    assert!(read_project_source(0, "#app/id 1", &Registry::default()).is_err());
}

#[test]
fn tagged_files_are_read_again_with_the_namespaces_loaded_before_them() {
    let registry = registry("{app/id app.readers/read-id}");
    let (sm, _, forms, tagged) = load(&[READERS, "(ns app.main) (def x #app/id [1 2])"], &registry);
    let output = resolve_tags(forms, &tagged, &registry, &sm, &GensymCounter::default()).unwrap();
    let printed: Vec<String> = output.iter().map(|form| form.node.to_string()).collect();
    assert_eq!(printed.len(), 4);
    assert_eq!(printed[3], "(def x (quote [2 1]))");
}

#[test]
fn a_data_reader_namespace_loaded_after_its_use_is_e0137() {
    let registry = registry("{app/id app.readers/read-id}");
    let (sm, _, forms, tagged) = load(&["(ns app.main) (def x #app/id [1 2])", READERS], &registry);
    let errors =
        resolve_tags(forms, &tagged, &registry, &sm, &GensymCounter::default()).unwrap_err();
    assert_eq!(errors.items[0].code, "E0047");
}

#[test]
fn files_split_into_runs_of_one_source() {
    let (_, ids, forms, _) = load(&["1 2", "3", "4 5"], &Registry::default());
    let runs: Vec<(SourceId, usize)> = split_by_source(forms)
        .into_iter()
        .map(|(source, run)| (source, run.len()))
        .collect();
    assert_eq!(runs, [(ids[0], 2), (ids[1], 1), (ids[2], 2)]);
}
