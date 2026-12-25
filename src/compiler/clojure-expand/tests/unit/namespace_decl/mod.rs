//! Libspec grammar shared by the analyzer, the interpreter and the CLI.

use super::{libspec, libspecs, Alias, AliasKind, Clause, Libspec, Refers};
use clojure_syntax::{Form, SForm};

/// Reads `text` as one form.
fn form(text: &str) -> SForm {
    let mut forms = clojure_reader::read_all(0, text).unwrap();
    forms.remove(0)
}

/// The libspecs of the `ns` form `text`.
fn of_ns(text: &str) -> Vec<Libspec> {
    let ns = form(text);
    let Form::List(items) = ns.node else {
        panic!("not an ns form");
    };
    libspecs(&items[2..])
}

fn alias(name: &str, kind: AliasKind) -> Alias {
    Alias {
        name: name.to_string(),
        kind,
    }
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn require_specs_carry_aliases_and_referred_names() {
    let specs =
        of_ns("(ns a (:require b [c.d :as d :refer [x y]] [e :as-alias f :as g] [h :refer :all]))");
    let libs: Vec<&str> = specs.iter().map(|spec| spec.lib.as_str()).collect();
    assert_eq!(libs, ["b", "c.d", "e", "h"]);
    assert!(specs.iter().all(|spec| spec.clause == Clause::Require));
    assert_eq!(specs[0].aliases, []);
    assert_eq!(specs[0].refers, Refers::default());
    assert_eq!(specs[1].aliases, [alias("d", AliasKind::As)]);
    assert_eq!(specs[1].refers.names, names(&["x", "y"]));
    assert!(!specs[1].refers.all);
    assert_eq!(
        specs[2].aliases,
        [alias("f", AliasKind::AsAlias), alias("g", AliasKind::As)]
    );
    assert!(specs[3].refers.all);
}

#[test]
fn use_refers_every_name_unless_only_lists_them() {
    let specs = of_ns("(ns a (:use b [c :only (x)] [d :as e]))");
    assert!(specs.iter().all(|spec| spec.clause == Clause::Use));
    assert!(specs[0].refers.all);
    assert!(!specs[1].refers.all);
    assert_eq!(specs[1].refers.names, names(&["x"]));
    assert!(specs[2].refers.all);
    assert_eq!(specs[2].first_alias(), Some("e"));
}

#[test]
fn aliases_pick_the_first_or_the_last_var_alias() {
    let spec = libspec(&form("[lib :as-alias k :as v1 :as v2]"), Clause::Require).unwrap();
    assert_eq!(spec.first_alias(), Some("k"));
    assert_eq!(spec.var_alias(), Some("v2"));
    let keyword_only = libspec(&form("[lib :as-alias k]"), Clause::Require).unwrap();
    assert_eq!(keyword_only.var_alias(), None);
    let bare = libspec(&form("lib"), Clause::Require).unwrap();
    assert_eq!((bare.first_alias(), bare.var_alias()), (None, None));
}

#[test]
fn other_clauses_and_malformed_specs_are_skipped() {
    let specs = of_ns(
        "(ns a \"doc\" (:import (java.util Date)) (:refer-clojure :exclude [map]) \
         (:require :reload [\"str\"] [] [b :as] [c :bogus 1 :as d] (e f)))",
    );
    let libs: Vec<&str> = specs.iter().map(|spec| spec.lib.as_str()).collect();
    assert_eq!(libs, ["b", "c"]);
    assert_eq!(specs[0].aliases, []);
    assert_eq!(specs[1].first_alias(), Some("d"));
    assert!(libspec(&form(":all"), Clause::Require).is_none());
}

#[test]
fn metadata_on_clauses_and_specs_is_ignored() {
    let specs = of_ns("(ns a ^:m (:require ^:n [b :as c :refer ^:o [x]]))");
    assert_eq!(specs[0].first_alias(), Some("c"));
    assert_eq!(specs[0].refers.names, names(&["x"]));
}

#[test]
fn rename_maps_original_names_to_new_ones() {
    let specs = of_ns("(ns a (:require [clojure.core :refer [inc dec] :rename {dec minus-one}]))");
    assert_eq!(
        specs[0].refers.renames,
        [("dec".to_string(), "minus-one".to_string())]
    );
    assert_eq!(specs[0].refers.referred(), names(&["inc"]));
    let spec = libspec(&form("[b :rename {x 1}]"), Clause::Use).unwrap();
    assert_eq!(spec.refers.renames, []);
}

#[test]
fn refer_clojure_clauses_exclude_and_rename_core_names() {
    let ns =
        form("(ns a (:refer-clojure :exclude [filter] :rename {remove core-remove}) (:require b))");
    let Form::List(items) = ns.node else {
        panic!("not an ns form");
    };
    let core = super::core_refers(&items[2..]);
    assert_eq!(core.excludes, names(&["filter"]));
    assert_eq!(
        core.renames,
        [("remove".to_string(), "core-remove".to_string())]
    );
    let env = core.env();
    assert!(env.shadows_core("filter") && env.shadows_core("remove"));
    assert_eq!(env.renamed_core("core-remove"), Some("remove"));
    assert!(!env.shadows_core("map"));
}

#[test]
fn an_import_spec_names_its_fully_qualified_classes() {
    assert_eq!(
        super::import_classes(&form("java.util.UUID")),
        ["java.util.UUID"]
    );
    assert_eq!(
        super::import_classes(&form("[java.util UUID Date]")),
        ["java.util.UUID", "java.util.Date"]
    );
    assert_eq!(
        super::import_classes(&form("(java.io File)")),
        ["java.io.File"]
    );
    assert!(super::import_classes(&form(":reload")).is_empty());
    assert_eq!(super::short_class_name("java.util.UUID"), "UUID");
}

#[test]
fn ns_imports_collects_every_import_clause_in_order() {
    let ns = form("(ns a (:require [b :as c]) (:import java.util.UUID (java.io File Reader)) (:import [java.net URI]))");
    let Form::List(items) = ns.node else {
        panic!("not a list");
    };
    assert_eq!(
        super::ns_imports(&items[2..]),
        [
            "java.util.UUID",
            "java.io.File",
            "java.io.Reader",
            "java.net.URI"
        ]
    );
    assert!(super::ns_imports(&items[2..3]).is_empty());
}
