//! Unit tests for runtime_abi.rs and runtime_abi/table.rs: the declared
//! imports are the ABI table, and the C prototypes are generated from it.

use super::table::{parse, AbiEntry, AbiItem, AbiType, CallEffects, GcEffect, ABI_TABLE};
use super::*;
use cranelift_codegen::settings;
use cranelift_module::Module;
use std::collections::HashSet;

/// The generated C fragment, checked against [`render_prototypes`].
const PROTOTYPES: &str = include_str!("../../../runtime/01_abi.c");
const PROTOTYPES_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/runtime/01_abi.c");

fn host_module() -> ObjectModule {
    let isa = cranelift_codegen::isa::lookup(target_lexicon::Triple::host())
        .unwrap()
        .finish(settings::Flags::new(settings::builder()))
        .unwrap();
    let builder =
        cranelift_object::ObjectBuilder::new(isa, "abi", cranelift_module::default_libcall_names())
            .unwrap();
    ObjectModule::new(builder)
}

fn entries() -> Vec<AbiEntry> {
    parse(ABI_TABLE).expect("the shipped table parses")
}

/// The C prototypes of `entries`, as `runtime/01_abi.c` holds them.
fn render_prototypes(entries: &[AbiEntry]) -> String {
    let mut out = String::from(
        "/*\n * Runtime ABI prototypes (#1209). GENERATED from runtime/abi.tsv by\n \
         * `make runtime-abi`; do not edit.\n *\n \
         * ABI: one prototype for each entry point and data object that\n \
         * clojure-codegen imports. The code generator declares the same\n \
         * signatures from the same table, and the C compiler rejects a runtime\n \
         * definition that disagrees with its prototype.\n */\n",
    );
    for entry in entries {
        let line = match entry.item {
            AbiItem::Function { .. } => {
                format!("{} {}({});\n", entry.c_type, entry.symbol, entry.c_suffix)
            }
            AbiItem::Data { .. } => format!(
                "extern {} {}{};\n",
                entry.c_type, entry.symbol, entry.c_suffix
            ),
        };
        out.push_str(&line);
    }
    out
}

#[test]
fn the_generated_prototypes_are_the_table() {
    let rendered = render_prototypes(&entries());
    if std::env::var_os("CLJN_BLESS_RUNTIME_ABI").is_some() {
        std::fs::write(PROTOTYPES_PATH, &rendered).unwrap();
        return;
    }
    assert!(
        PROTOTYPES == rendered,
        "runtime/01_abi.c is stale; run `make runtime-abi`"
    );
}

#[test]
fn every_symbol_occurs_once() {
    let entries = entries();
    let symbols: HashSet<&str> = entries.iter().map(|entry| entry.symbol).collect();
    assert_eq!(symbols.len(), entries.len());
}

#[test]
fn declare_runtime_declares_the_table_in_order_with_its_signatures() {
    let mut module = host_module();
    let pointer = module.target_config().pointer_type();
    let _ = declare_runtime(&mut module, pointer);
    let declarations = module.declarations();
    let functions: Vec<_> = declarations.get_functions().map(|(_, decl)| decl).collect();
    let data: Vec<_> = declarations
        .get_data_objects()
        .map(|(_, decl)| decl)
        .collect();
    let (table_functions, table_data): (Vec<_>, Vec<_>) = entries()
        .into_iter()
        .partition(|entry| matches!(entry.item, AbiItem::Function { .. }));
    assert_eq!(functions.len(), table_functions.len());
    assert_eq!(data.len(), table_data.len());
    for (decl, entry) in functions.iter().zip(&table_functions) {
        assert_eq!(decl.name.as_deref(), Some(entry.symbol));
        let AbiItem::Function { params, returns } = &entry.item else {
            unreachable!()
        };
        let lower = |class: &AbiType| match class {
            AbiType::Word => types::I64,
            AbiType::Int32 => types::I32,
            AbiType::Pointer => pointer,
        };
        let declared: Vec<_> = decl.signature.params.iter().map(|p| p.value_type).collect();
        assert_eq!(
            declared,
            params.iter().map(lower).collect::<Vec<_>>(),
            "{}",
            entry.symbol
        );
        let declared: Vec<_> = decl
            .signature
            .returns
            .iter()
            .map(|p| p.value_type)
            .collect();
        assert_eq!(
            declared,
            returns.iter().map(lower).collect::<Vec<_>>(),
            "{}",
            entry.symbol
        );
    }
    for (decl, entry) in data.iter().zip(&table_data) {
        assert_eq!(decl.name.as_deref(), Some(entry.symbol));
        assert!(decl.writable && !decl.tls, "{}", entry.symbol);
    }
}

#[test]
fn rows_map_c_types_to_abi_classes() {
    let rows = parse(
        "# comment\n\
         fn\tcljn_str_from\tValue\tconst char *p, long len\talloc\tnone\n\
         fn\tcljn_truthy\tint\tValue v\tnoalloc\tthrow\n\
         fn\tcljn_print_space\tvoid\tvoid\talloc\tthrow,io,state\n\
         data\tcljn_table\tconst Value\t[]\t-\t-\n",
    )
    .unwrap();
    assert_eq!(
        rows[0].item,
        AbiItem::Function {
            params: vec![AbiType::Pointer, AbiType::Word],
            returns: Some(AbiType::Word)
        }
    );
    assert_eq!(
        rows[1].item,
        AbiItem::Function {
            params: vec![AbiType::Word],
            returns: Some(AbiType::Int32)
        }
    );
    assert_eq!(
        rows[2].item,
        AbiItem::Function {
            params: vec![],
            returns: None
        }
    );
    assert_eq!(rows[3].item, AbiItem::Data { writable: false });
    let effects: Vec<_> = rows.iter().map(|row| row.gc).collect();
    assert_eq!(
        effects,
        [
            Some(GcEffect::Alloc),
            Some(GcEffect::NoAlloc),
            Some(GcEffect::Alloc),
            None
        ]
    );
    let effects: Vec<_> = rows.iter().map(|row| row.effects).collect();
    let all = CallEffects {
        throws: true,
        io: true,
        state: true,
    };
    let throws = CallEffects {
        throws: true,
        ..CallEffects::default()
    };
    assert_eq!(
        effects,
        [Some(CallEffects::default()), Some(throws), Some(all), None]
    );
}

#[test]
fn an_effect_list_is_a_subsequence_of_throw_io_state() {
    let effects = |list: &'static str| {
        let row =
            Box::leak(format!("fn\tcljn_x\tValue\tValue a\tnoalloc\t{list}\n").into_boxed_str());
        parse(row).map(|rows| rows[0].effects)
    };
    let only = |throws, io, state| Ok(Some(CallEffects { throws, io, state }));
    assert_eq!(effects("io"), only(false, true, false));
    assert_eq!(effects("io,state"), only(false, true, true));
    assert_eq!(effects("throw,state"), only(true, false, true));
    for list in [
        "",
        "-",
        "io,throw",
        "throw,throw",
        "throw,none",
        "exit",
        "throw,",
    ] {
        assert!(effects(list).is_err(), "{list:?}");
    }
}

#[test]
fn the_calls_codegen_keeps_unrooted_values_across_do_not_allocate() {
    // GC: collection literals, closures and int? rely on these (#1263).
    for symbol in [
        "cljn_set_push",
        "cljn_map_set",
        "cljn_map_init",
        "cljn_fn_set_free",
        "cljn_intp",
    ] {
        assert_eq!(
            super::gc_effect(symbol),
            Some(GcEffect::NoAlloc),
            "{symbol}"
        );
    }
    assert_eq!(super::gc_effect("cljn_cons"), Some(GcEffect::Alloc));
    assert_eq!(super::gc_effect("gc_sp"), None);
    assert_eq!(super::gc_effect("cljn_no_such_symbol"), None);
}

#[test]
fn malformed_rows_are_rejected() {
    for row in [
        "fn\tcljn_x\tValue\talloc\tnone\n",
        "proc\tcljn_x\tValue\tValue a\talloc\tnone\n",
        "fn\tcljn_x\tdouble\tValue a\talloc\tnone\n",
        "fn\tcljn_x\tValue\tfloat a\talloc\tnone\n",
        "fn\tcljn_x\tValue\tValue a\tnone\n",
        "fn\tcljn_x\tValue\tValue a\tmaybe\tnone\n",
        "fn\tcljn_x\tValue\tValue a\t-\tnone\n",
        "data\tcljn_t\tValue\t[]\talloc\t-\n",
        "fn\tcljn_x\tValue\tValue a\talloc\n",
        "fn\tcljn_x\tValue\tValue a\talloc\t-\n",
        "data\tcljn_t\tValue\t[]\t-\tnone\n",
        "fn\tcljn_x\tValue\tValue a\talloc\tnone\tnone\n",
    ] {
        let error = parse(row).unwrap_err();
        assert!(error.starts_with("linha inválida da ABI"), "{error}");
    }
}

#[test]
fn ir_table_descriptors_follow_the_gc_column() {
    use clojure_ir::{Effects, RuntimeDescriptor, RuntimeTable};
    let table = super::AbiRuntimeTable::shared();
    assert_eq!(
        table.descriptor("cljn_vec_of"),
        Some(RuntimeDescriptor {
            arity: 2,
            minimum: Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT),
        })
    );
    assert_eq!(
        table.descriptor("cljn_empty"),
        Some(RuntimeDescriptor {
            arity: 0,
            minimum: Effects::none(),
        })
    );
    assert_eq!(table.descriptor("gc_sp"), None);
    assert_eq!(table.descriptor("cljn_no_such_symbol"), None);
}

#[test]
fn ir_table_minimums_follow_the_effects_column() {
    use clojure_ir::{Effects, RuntimeTable};
    let entries = parse(
        "fn\tcljn_a\tValue\tValue a\tnoalloc\tthrow\n\
         fn\tcljn_b\tValue\tValue a\tnoalloc\tio\n\
         fn\tcljn_c\tValue\tValue a\talloc\tstate\n\
         fn\tcljn_d\tValue\tValue a\tnoalloc\tnone\n",
    )
    .unwrap();
    let table = super::AbiRuntimeTable::from_entries(&entries);
    let minimum = |symbol| table.descriptor(symbol).map(|d| d.minimum);
    assert_eq!(minimum("cljn_a"), Some(Effects::MAY_THROW));
    assert_eq!(minimum("cljn_b"), Some(Effects::MAY_PERFORM_IO));
    assert_eq!(
        minimum("cljn_c"),
        Some(
            Effects::MAY_ALLOCATE
                .union(Effects::MAY_SAFEPOINT)
                .union(Effects::READS_STATE)
                .union(Effects::WRITES_STATE)
        )
    );
    assert_eq!(minimum("cljn_d"), Some(Effects::none()));
}

#[test]
fn ir_table_describes_every_function_row() {
    use clojure_ir::RuntimeTable;
    let table = super::AbiRuntimeTable::from_entries(&entries());
    for entry in entries() {
        let described = table.descriptor(entry.symbol);
        match entry.item {
            AbiItem::Function { params, .. } => {
                assert_eq!(
                    described.map(|d| d.arity),
                    Some(params.len()),
                    "{}",
                    entry.symbol
                );
            }
            AbiItem::Data { .. } => assert_eq!(described, None, "{}", entry.symbol),
        }
    }
}

#[test]
fn ir_table_rejects_a_call_declared_with_less_than_its_effects() {
    use clojure_ir::{
        verify_runtime_calls, Effects, FunctionBuilder, InstructionKind, Representation, Terminator,
    };
    let call = |effects| {
        let mut builder = FunctionBuilder::new("calls");
        let result = builder.append(
            InstructionKind::RuntimeCall {
                symbol: "cljn_empty".into(),
                arguments: Vec::new(),
            },
            Representation::UnknownTagged,
            Effects::none(),
            None,
        );
        let cons = builder.append(
            InstructionKind::RuntimeCall {
                symbol: "cljn_cons".into(),
                arguments: vec![result, result],
            },
            Representation::UnknownTagged,
            effects,
            None,
        );
        builder.terminate(Terminator::Return(cons));
        verify_runtime_calls(&builder.finish(), super::AbiRuntimeTable::shared())
    };
    let all = [
        Effects::READS_STATE,
        Effects::WRITES_STATE,
        Effects::MAY_ALLOCATE,
        Effects::MAY_SAFEPOINT,
        Effects::MAY_THROW,
        Effects::MAY_PERFORM_IO,
    ]
    .into_iter()
    .fold(Effects::none(), Effects::union);
    call(all).unwrap();
    assert_eq!(
        call(Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT))
            .unwrap_err()
            .to_string(),
        "cljn_cons declara efeitos 0x0c sem os mínimos 0x3f"
    );
}
