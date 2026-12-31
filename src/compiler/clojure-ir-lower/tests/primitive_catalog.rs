//! Contract of the primitive catalog (#500): it lists every concrete
//! operation the analyzer declares, family arities agree with the analyzer,
//! and every row is internally consistent.

use clojure_analyzer::Prim;
use clojure_ir::Effects;
use clojure_ir_lower::{
    descriptor, Control, ErrorClass, FastPath, PrimArity, PrimPath, PrimResult, PRIMITIVES,
};
use std::collections::BTreeSet;

const AST: &str = include_str!("../../clojure-analyzer/src/ast.rs");
const QUERY: &str = include_str!("../../clojure-analyzer/src/ast/query_op.rs");

/// The unit variants and single-payload variants of `pub enum name` in `source`.
fn variants<'a>(source: &'a str, name: &str) -> Vec<(&'a str, Option<&'a str>)> {
    let start = source
        .find(&format!("pub enum {name} {{"))
        .unwrap_or_else(|| panic!("enum {name}"));
    let body = &source[start..];
    let body = &body[..body.find("\n}").expect("enum end")];
    body.lines()
        .filter_map(|line| {
            let line = line.strip_prefix("    ")?;
            let first = line.chars().next()?;
            if !first.is_ascii_uppercase() || !line.ends_with(',') {
                return None;
            }
            let item = line.trim_end_matches(',');
            match item.split_once('(') {
                Some((variant, payload)) => Some((variant, Some(payload.trim_end_matches(')')))),
                None => Some((item, None)),
            }
        })
        .collect()
}

#[test]
fn the_catalog_lists_every_analyzer_operation() {
    let mut declared = BTreeSet::new();
    for (variant, payload) in variants(AST, "Prim") {
        match payload {
            None => {
                declared.insert(variant.to_owned());
            }
            Some(family) => {
                let source = if family == "QueryOp" { QUERY } else { AST };
                for (op, _) in variants(source, family) {
                    declared.insert(format!("{variant}({op})"));
                }
            }
        }
    }
    let listed: BTreeSet<String> = PRIMITIVES.iter().map(|prim| format!("{prim:?}")).collect();
    assert_eq!(
        listed.len(),
        PRIMITIVES.len(),
        "PRIMITIVES repeats an operation"
    );
    assert_eq!(
        declared.difference(&listed).collect::<Vec<_>>(),
        Vec::<&String>::new(),
        "operations without a catalog row"
    );
    assert_eq!(listed, declared);
}

/// The analyzer arity of a family operation, when `prim` is one.
fn family_arity(prim: Prim) -> Option<usize> {
    match prim {
        Prim::StringOp(op) => Some(op.arity()),
        Prim::Query(op) => Some(op.arity()),
        Prim::Ref(op) => Some(op.arity()),
        Prim::Builder(op) => Some(op.arity()),
        Prim::HostObject(op) => Some(op.arity()),
        Prim::Regex(op) => Some(op.arity()),
        Prim::PrintMethod(op) => Some(op.arity()),
        _ => None,
    }
}

#[test]
fn family_arities_agree_with_the_analyzer() {
    for prim in PRIMITIVES {
        if let Some(arity) = family_arity(prim) {
            assert_eq!(
                descriptor(prim).arity,
                PrimArity::Exact(arity as u8),
                "{prim:?}"
            );
        }
    }
}

#[test]
fn every_row_is_consistent() {
    for prim in PRIMITIVES {
        let row = descriptor(prim);
        let symbols = row.path.symbols();
        assert!(
            symbols.iter().all(|symbol| symbol.starts_with("cljn_")),
            "{prim:?}"
        );
        let tag_test = matches!(
            row.path,
            PrimPath::Inline {
                fast: FastPath::TypeTest,
                ..
            }
        );
        assert_eq!(
            symbols.is_empty(),
            tag_test,
            "{prim:?}: only a tag test has no symbol"
        );
        if let PrimPath::ByArity(choices) = row.path {
            assert!(
                choices
                    .iter()
                    .all(|(n, _)| row.arity.accepts(usize::from(*n))),
                "{prim:?}"
            );
        }
        if row.errors == ErrorClass::None {
            assert_eq!(
                row.effects,
                Effects::none(),
                "{prim:?}: a total row is pure"
            );
        }
        assert_eq!(
            row.result == PrimResult::NoReturn,
            prim == Prim::Throw,
            "{prim:?}"
        );
        let control = matches!(row.path, PrimPath::Control(_));
        assert_eq!(control, matches!(prim, Prim::Throw | Prim::Try), "{prim:?}");
    }
    assert_eq!(descriptor(Prim::Try).path, PrimPath::Control(Control::Try));
}

#[test]
fn only_process_control_is_fatal() {
    let fatal: Vec<_> = PRIMITIVES
        .iter()
        .filter(|prim| descriptor(**prim).errors == ErrorClass::Fatal)
        .collect();
    assert_eq!(format!("{fatal:?}"), "[Query(ProcessControl)]");
}

#[test]
fn the_path_matrix_is_stable() {
    let mut counts = [0usize; 5];
    for prim in PRIMITIVES {
        let index = match descriptor(prim).path {
            PrimPath::Runtime(_) => 0,
            PrimPath::ByArity(_) => 1,
            PrimPath::Inline { .. } => 2,
            PrimPath::Sequence(_) => 3,
            PrimPath::Control(_) => 4,
        };
        counts[index] += 1;
    }
    // runtime call, by arity, inline fast path, sequence, control
    assert_eq!(counts, [203, 3, 24, 12, 2]);
}

#[test]
fn a_host_slot_read_and_write_order_by_state_and_do_not_allocate() {
    // A deftype field read and its `set!` (#1387): no safepoint, so values
    // need no root across them, and the read is not moved across the write.
    use clojure_analyzer::HostObjectOp;
    let read = descriptor(Prim::HostObject(HostObjectOp::Slot)).effects;
    let write = descriptor(Prim::HostObject(HostObjectOp::Set)).effects;
    for effects in [read, write] {
        assert!(!effects.contains(Effects::MAY_ALLOCATE));
        assert!(!effects.contains(Effects::MAY_SAFEPOINT));
        assert!(effects.contains(Effects::READS_STATE));
    }
    assert!(!read.contains(Effects::WRITES_STATE));
    assert!(write.contains(Effects::WRITES_STATE));
    let new = descriptor(Prim::HostObject(HostObjectOp::New)).effects;
    assert!(new.contains(Effects::MAY_SAFEPOINT));
}
