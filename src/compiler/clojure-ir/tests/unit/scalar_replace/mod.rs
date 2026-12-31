//! Unit tests for scalar_replace.rs and record_factory.rs (#1176): which
//! fresh tuples and records are no longer built, which are built later, and
//! which escape and stay.

use super::*;
use crate::{
    record_factories, verify_function, Arity, ConstId, FunctionBuilder, GlobalId, MethodEntry,
    Module, PoolItem, Terminator, VerifyOptions,
};

/// Effects of a call that may do anything.
const ANY: Effects = Effects::READS_STATE
    .union(Effects::WRITES_STATE)
    .union(Effects::MAY_ALLOCATE)
    .union(Effects::MAY_SAFEPOINT)
    .union(Effects::MAY_THROW)
    .union(Effects::MAY_PERFORM_IO);

/// The pool of the tests: `c0` `:x`, `c1` `:y`, `c2` `[:x :y]`, `c3` `:P`.
fn pool() -> Vec<HeapConstant> {
    vec![
        HeapConstant::Keyword("x".into()),
        HeapConstant::Keyword("y".into()),
        HeapConstant::Vector(vec![
            PoolItem::Pooled(ConstId(0)),
            PoolItem::Pooled(ConstId(1)),
        ]),
        HeapConstant::Keyword("P".into()),
    ]
}

/// Appends an instruction of `kind` with a tagged result.
fn tagged(builder: &mut FunctionBuilder, kind: InstructionKind) -> ValueId {
    builder.append(kind, Representation::UnknownTagged, ANY, None)
}

/// Appends a fixnum constant.
fn fixnum(builder: &mut FunctionBuilder, value: i64) -> ValueId {
    builder.append(
        InstructionKind::Constant(Constant::Fixnum(value)),
        Representation::FixnumTagged,
        Effects::none(),
        None,
    )
}

/// Appends the vector of `items`.
fn vector(builder: &mut FunctionBuilder, items: Vec<ValueId>) -> ValueId {
    tagged(builder, InstructionKind::VectorOf { items })
}

/// Appends `(nth coll index default)` at the constant `index`.
fn nth_or(builder: &mut FunctionBuilder, coll: ValueId, index: i64) -> ValueId {
    let index = fixnum(builder, index);
    let default = builder.append(
        InstructionKind::Constant(Constant::Nil),
        Representation::NilImmediate,
        Effects::none(),
        None,
    );
    runtime(builder, "cljn_nth_or", vec![coll, index, default])
}

/// Appends the runtime call of `symbol` with `arguments`.
fn runtime(builder: &mut FunctionBuilder, symbol: &str, arguments: Vec<ValueId>) -> ValueId {
    let symbol = symbol.to_owned();
    tagged(builder, InstructionKind::RuntimeCall { symbol, arguments })
}

/// A tagged function `name` of `arity` parameters whose body `body` writes
/// from the method block, block 1, with them.
fn generic(
    name: &str,
    arity: u32,
    body: impl FnOnce(&mut FunctionBuilder, &[ValueId]),
) -> Function {
    let mut builder = FunctionBuilder::new(name);
    builder.add_entry_parameter(Representation::CallableTagged);
    let arity = Arity::fixed(arity);
    let method = builder.create_method_block(arity);
    builder.terminate(Terminator::ArityDispatch(vec![MethodEntry::new(
        arity, method,
    )]));
    builder.switch_to_block(method);
    let parameters = builder.parameters(method);
    body(&mut builder, &parameters);
    builder.finish()
}

/// The `->P` factory of the record `P` of fields `x` and `y`, with `extra`
/// appended to its body when set, which makes it no factory.
fn factory(extra: bool) -> Function {
    generic("->P", 2, |builder, parameters| {
        let keys = tagged(builder, InstructionKind::LoadConstant(ConstId(2)));
        let kind = tagged(builder, InstructionKind::LoadConstant(ConstId(3)));
        let record = runtime(builder, "cljn_record_alloc", vec![kind, keys]);
        for (index, value) in parameters.iter().enumerate() {
            let index = builder.append(
                InstructionKind::Constant(Constant::Fixnum(index as i64)),
                Representation::FixnumUnboxed,
                Effects::none(),
                None,
            );
            builder.append_effect(
                InstructionKind::RuntimeCall {
                    symbol: "cljn_record_set_field".into(),
                    arguments: vec![record, index, *value],
                },
                Effects::WRITES_STATE,
                None,
            );
        }
        if extra {
            runtime(builder, "cljn_print", vec![record]);
        }
        builder.terminate(Terminator::Return(record));
    })
}

/// `function` rewritten with the test pool and the factory `f0`, verified,
/// with the number of objects it no longer builds or builds later.
fn replaced(mut function: Function) -> (Function, usize) {
    let factories = BTreeMap::from([(FunctionId(0), vec!["x".to_owned(), "y".to_owned()])]);
    let changed = replace_scalars(&mut function, &pool(), &factories);
    verify_function(&function, VerifyOptions::default()).unwrap();
    (function, changed)
}

/// The blocks of the instructions of `function` that build an object.
fn builds(function: &Function) -> Vec<u32> {
    function
        .blocks
        .iter()
        .flat_map(|block| {
            block
                .instructions
                .iter()
                .map(move |i| (block.id.0, &i.kind))
        })
        .filter(|(_, kind)| {
            matches!(kind, InstructionKind::VectorOf { .. })
                || matches!(
                    kind,
                    InstructionKind::Call {
                        callee: FunctionId(0),
                        ..
                    }
                )
        })
        .map(|(block, _)| block)
        .collect()
}

#[test]
fn a_destructured_vector_is_not_built() {
    // `(let [[a b] [x y] [_ _ c] [x y]] (+ a b c))`: the reads are the items
    // and, past the end, the default.
    let (function, changed) = replaced(generic("f", 2, |builder, p| {
        let pair = vector(builder, vec![p[0], p[1]]);
        let a = nth_or(builder, pair, 0);
        let b = nth_or(builder, pair, 1);
        let c = nth_or(builder, pair, 2);
        let sum = runtime(builder, "cljn_add", vec![a, b, c]);
        builder.terminate(Terminator::Return(sum));
    }));
    assert_eq!(changed, 1);
    assert!(builds(&function).is_empty());
    let sum = function.blocks[1].instructions.last().unwrap();
    let InstructionKind::RuntimeCall { arguments, .. } = &sum.kind else {
        panic!("{sum:?}");
    };
    let parameters = function.blocks[1].parameters.iter().map(|p| p.value);
    assert_eq!(arguments[..2], parameters.collect::<Vec<_>>()[..]);
}

#[test]
fn inline_nth_count_and_the_vector_as_a_function_read_their_items() {
    let (function, _) = replaced(generic("f", 1, |builder, p| {
        let tuple = vector(builder, vec![p[0], p[0], p[0]]);
        let zero = fixnum(builder, 0);
        let two = fixnum(builder, 2);
        let first = tagged(
            builder,
            InstructionKind::InlineCall {
                op: InlineOp::Nth,
                arguments: vec![tuple, zero],
            },
        );
        let last = tagged(
            builder,
            InstructionKind::CallValue {
                callee: tuple,
                arguments: vec![two],
            },
        );
        let count = tagged(
            builder,
            InstructionKind::InlineCall {
                op: InlineOp::Count,
                arguments: vec![tuple],
            },
        );
        let sum = runtime(builder, "cljn_add", vec![first, last, count]);
        builder.terminate(Terminator::Return(sum));
    }));
    assert!(builds(&function).is_empty());
    let counted = function.blocks[1]
        .instructions
        .iter()
        .any(|i| i.kind == InstructionKind::Constant(Constant::Fixnum(3)));
    assert!(counted);
}

#[test]
fn a_record_built_by_its_factory_and_read_by_field_keywords_is_not_built() {
    let (function, changed) = replaced(generic("g", 2, |builder, p| {
        let record = tagged(
            builder,
            InstructionKind::Call {
                callee: FunctionId(0),
                arguments: vec![p[0], p[1]],
            },
        );
        let x = tagged(builder, InstructionKind::LoadConstant(ConstId(0)));
        let read = runtime(builder, "cljn_get_keyword", vec![record, x]);
        builder.terminate(Terminator::Return(read));
    }));
    assert_eq!(changed, 1);
    assert!(builds(&function).is_empty());
    let parameter = function.blocks[1].parameters[0].value;
    assert_eq!(function.blocks[1].terminator, Terminator::Return(parameter));
}

#[test]
fn an_escaping_object_is_still_built() {
    // Each escape: a collection, an atom, a Var, a closure, an exception, a
    // return, an unknown function, the default of a read, and an index past
    // the end of `nth`, which throws.
    type Escape = fn(&mut FunctionBuilder, ValueId, ValueId);
    let escapes: [(&str, Escape); 9] = [
        ("coleção", |b, o, _| {
            let outer = vector(b, vec![o]);
            b.terminate(Terminator::Return(outer));
        }),
        ("atom", |b, o, a| {
            let reset = runtime(b, "cljn_reset", vec![a, o]);
            b.terminate(Terminator::Return(reset));
        }),
        ("Var", |b, o, a| {
            b.append_effect(
                InstructionKind::GlobalDefine {
                    global: GlobalId(0),
                    value: o,
                },
                ANY,
                None,
            );
            b.terminate(Terminator::Return(a));
        }),
        ("closure", |b, o, _| {
            let closure = tagged(
                b,
                InstructionKind::MakeClosure {
                    function: FunctionId(1),
                    captures: vec![o],
                },
            );
            b.terminate(Terminator::Return(closure));
        }),
        ("exceção", |b, o, _| b.terminate(Terminator::Throw(o))),
        ("retorno", |b, o, _| b.terminate(Terminator::Return(o))),
        ("função desconhecida", |b, o, a| {
            let called = tagged(
                b,
                InstructionKind::CallValue {
                    callee: a,
                    arguments: vec![o],
                },
            );
            b.terminate(Terminator::Return(called));
        }),
        ("default", |b, o, _| {
            let index = fixnum(b, 7);
            let read = runtime(b, "cljn_nth_or", vec![o, index, o]);
            b.terminate(Terminator::Return(read));
        }),
        ("nth fora", |b, o, _| {
            let index = fixnum(b, 7);
            let read = tagged(
                b,
                InstructionKind::InlineCall {
                    op: InlineOp::Nth,
                    arguments: vec![o, index],
                },
            );
            b.terminate(Terminator::Return(read));
        }),
    ];
    for (name, escape) in escapes {
        // The collection case builds its outer vector too.
        let expected = if name == "coleção" { 2 } else { 1 };
        for record in [false, true] {
            let (function, changed) = replaced(generic("h", 1, |builder, p| {
                let object = if record {
                    tagged(
                        builder,
                        InstructionKind::Call {
                            callee: FunctionId(0),
                            arguments: vec![p[0], p[0]],
                        },
                    )
                } else {
                    vector(builder, vec![p[0], p[0]])
                };
                escape(builder, object, p[0]);
            }));
            assert_eq!(
                (changed, builds(&function).len()),
                (0, expected),
                "{name}, record {record}"
            );
        }
    }
}

#[test]
fn an_object_that_escapes_on_one_path_is_built_only_there() {
    // `(let [v [a a]] (if a (f v) (nth v 0)))`: the vector is built in the
    // branch that passes it on, b2, and the other branch reads its item.
    let (function, changed) = replaced(generic("k", 1, |builder, p| {
        let pair = vector(builder, vec![p[0], p[0]]);
        let (passes, reads) = (builder.create_block(&[]), builder.create_block(&[]));
        builder.terminate(Terminator::CondBranch {
            condition: p[0],
            then_target: passes,
            then_arguments: Vec::new(),
            else_target: reads,
            else_arguments: Vec::new(),
        });
        builder.switch_to_block(passes);
        let called = runtime(builder, "cljn_print", vec![pair]);
        builder.terminate(Terminator::Return(called));
        builder.switch_to_block(reads);
        let first = nth_or(builder, pair, 0);
        builder.terminate(Terminator::Return(first));
    }));
    assert_eq!(changed, 1);
    assert_eq!(builds(&function), [2]);
}

#[test]
fn an_object_used_in_a_loop_is_not_moved_into_it() {
    let (function, changed) = replaced(generic("l", 1, |builder, p| {
        let pair = vector(builder, vec![p[0], p[0]]);
        let header = builder.create_block(&[]);
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: Vec::new(),
        });
        builder.switch_to_block(header);
        runtime(builder, "cljn_print", vec![pair]);
        builder.terminate(Terminator::Branch {
            target: header,
            arguments: Vec::new(),
        });
    }));
    assert_eq!((changed, builds(&function)), (0, vec![1]));
}

#[test]
fn only_a_function_that_just_builds_its_record_is_a_factory() {
    let module = |extra: bool| Module {
        functions: vec![
            factory(extra),
            generic("g", 1, |b, p| b.terminate(Terminator::Return(p[0]))),
        ],
        constants: pool(),
        global_count: 0,
        main: None,
    };
    let factories = record_factories(&module(false));
    assert_eq!(
        factories,
        BTreeMap::from([(FunctionId(0), vec!["x".to_owned(), "y".to_owned()])])
    );
    assert!(record_factories(&module(true)).is_empty());
}
