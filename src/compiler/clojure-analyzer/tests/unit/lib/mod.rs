//! Unit tests for lib.rs.

use super::*;

fn prog(src: &str) -> Program {
    let forms = clojure_reader::read_all(0, src).expect("lê");
    analyze(&forms).expect("analisa")
}
fn err(src: &str) -> Diagnostics {
    let forms = clojure_reader::read_all(0, src).expect("lê");
    analyze(&forms).unwrap_err()
}

#[test]
fn satisfies_lowers_the_protocol_method_id_and_value() {
    let program = prog("(defprotocol P (p [x])) (satisfies? P 7)");
    let Ast::Call { callee, args, .. } = program.main_body.last().unwrap() else {
        panic!("expected protocol query");
    };
    assert!(matches!(
        callee,
        Callee::Prim(Prim::Query(QueryOp::Satisfies))
    ));
    assert!(matches!(args.as_slice(), [Ast::Int(id), Ast::Int(7)] if *id > 0));
}

/// Query shape errors stay distinct from errors while analyzing the value.
#[test]
fn satisfies_rejects_invalid_protocols_and_propagates_value_errors() {
    for (query, code, message) in [
        ("(satisfies?)", "E0100", "requer protocolo e valor"),
        ("(satisfies? P)", "E0100", "requer protocolo e valor"),
        ("(satisfies? 0 nil)", "E0100", "deve nomear um protocolo"),
        (
            "(satisfies? Missing nil)",
            "E0100",
            "protocolo não resolvido",
        ),
        ("(satisfies? P missing)", "E0101", "missing"),
    ] {
        let diagnostics = err(&format!("(defprotocol P (p [x])) {query}"));
        assert_eq!(diagnostics.items[0].code, code, "{query}");
        assert!(diagnostics.items[0].message.contains(message), "{query}");
    }
}

#[test]
fn analyzes_fn_and_main() {
    let p = prog("(ns h.core)\n(defn fib [n] (if (< n 2) n (+ (fib (- n 1)) (fib (- n 2)))))\n(defn -main [] (println (fib 10)))\n(-main)");
    assert_eq!(p.functions.iter().filter(|f| !f.is_lambda).count(), 2);
    assert_eq!(p.main_body.len(), 1);
}

#[test]
fn closure_captures() {
    // `adder` captures `n`, so its generated lambda has one capture.
    let p = prog("(defn adder [n] (fn [x] (+ x n)))");
    let lam = p.functions.iter().find(|f| f.is_lambda).unwrap();
    assert_eq!(lam.methods[0].params, vec!["x"]);
    // The MakeFn inside `adder` must materialize exactly one capture.
    if let Ast::MakeFn {
        captures, arity, ..
    } = &p
        .functions
        .iter()
        .find(|f| f.name == "user__adder")
        .unwrap()
        .methods[0]
        .body
    {
        assert_eq!(*arity, 1);
        assert_eq!(captures.len(), 1);
        assert!(matches!(captures[0], Ast::Local(_)));
    } else {
        panic!("corpo de adder deveria ser MakeFn");
    }
}

#[test]
fn higher_order_call_value() {
    let p = prog("(defn ap [f x] (f x))");
    let ap = p.functions.iter().find(|f| f.name == "user__ap").unwrap();
    assert!(matches!(ap.methods[0].body, Ast::CallValue { .. }));
}

#[test]
fn fn_as_value_is_fnref() {
    let p = prog("(defn inc1 [x] (+ x 1))\n(defn use [] (ap inc1 5))\n(defn ap [f x] (f x))");
    let usef = p.functions.iter().find(|f| f.name == "user__use").unwrap();
    if let Ast::Call { args, .. } = &usef.methods[0].body {
        assert!(matches!(args[0], Ast::FnRef(_)));
    } else {
        panic!("esperava Call");
    }
}

#[test]
fn macros_expand() {
    let p = prog("(defn f [n] (cond (< n 0) -1 :else 1))");
    // `cond` expands to nested conditional expressions.
    assert!(matches!(p.functions[0].methods[0].body, Ast::If(..)));
}

#[test]
fn unresolved_is_error() {
    assert_eq!(err("(defn f [] (nope 1))").items[0].code, "E0101");
}

#[test]
fn extend_protocol_distinguishes_literal_nil_from_a_record_named_nil() {
    let program = prog(
        "(defprotocol P (value [x]))
         (defrecord Nil [])
         (extend-protocol P nil (value [x] 0) Nil (value [x] 1))",
    );
    let keys: Vec<_> = program
        .main_body
        .iter()
        .filter_map(|expr| match expr {
            Ast::RegisterMethod { key, .. } => Some(key.as_ref()),
            _ => None,
        })
        .collect();
    assert_eq!(keys.len(), 2);
    assert!(matches!(keys[0], Ast::Int(1010)));
    assert!(matches!(keys[1], Ast::Keyword(name) if name == "Nil"));
}

#[test]
fn extend_type_accepts_literal_nil_with_the_existing_dispatch_key() {
    let program = prog("(defprotocol P (value [x])) (extend-type nil P (value [x] nil))");
    assert!(matches!(
        &program.main_body[0],
        Ast::RegisterMethod { key, .. } if matches!(key.as_ref(), Ast::Int(1010))
    ));
}

#[test]
fn extend_protocol_unknown_target_retains_the_source_diagnostic() {
    let source = "(defprotocol P (value [x])) (extend-protocol P Missing (value [x] x))";
    let diagnostics = err(source);
    assert_eq!(diagnostics.items.len(), 1);
    let diagnostic = &diagnostics.items[0];
    assert_eq!(
        diagnostic.message,
        "tipo desconhecido em extend-type: Missing"
    );
    assert_eq!(diagnostic.span.unwrap().start, 28);
}

#[test]
fn a_record_name_as_a_value_is_its_dispatch_key_unless_shadowed() {
    let program = prog("(defrecord Node [a]) (def k Node) (def s (let [Node 1] Node))");
    let values: Vec<_> = program
        .main_body
        .iter()
        .filter_map(|expr| match expr {
            Ast::DefGlobal { value, .. } => Some(value.as_ref()),
            _ => None,
        })
        .collect();
    assert!(matches!(values[0], Ast::Keyword(name) if name == "Node"));
    assert!(!matches!(values[1], Ast::Keyword(_)));
}

#[test]
fn an_unknown_capitalized_name_is_still_unresolved() {
    let diagnostics = err("(defrecord Node [a]) (def k Other)");
    assert!(format!("{diagnostics:?}").contains("Other"));
}

/// Body of the single method of top-level function `name`.
fn body_of<'p>(program: &'p Program, name: &str) -> &'p Ast {
    let function = program.functions.iter().find(|f| f.name == name).unwrap();
    &function.methods[0].body
}

#[test]
fn binary_max_and_min_calls_lower_to_primitives() {
    let p = prog("(defn hi [a b] (max a b)) (defn lo [a b] (min a b))");
    assert!(matches!(
        body_of(&p, "user__hi"),
        Ast::Call { callee: Callee::Prim(Prim::Max), args, .. } if args.len() == 2
    ));
    assert!(matches!(
        body_of(&p, "user__lo"),
        Ast::Call { callee: Callee::Prim(Prim::Min), args, .. } if args.len() == 2
    ));
}

#[test]
fn a_local_max_or_a_user_max_is_not_the_primitive() {
    let p = prog("(defn f [max a] (max a 1)) (defn min [a b] a) (defn g [a b] (min a b))");
    assert!(matches!(body_of(&p, "user__f"), Ast::CallValue { .. }));
    assert!(matches!(
        body_of(&p, "user__g"),
        Ast::Call { callee: Callee::Fn(name), .. } if name == "user__min"
    ));
}

#[test]
fn core_zero_and_seq_calls_use_native_intrinsics() {
    let p = prog("(defn z [x] (clojure.core/zero? x)) (defn s [x] (seq x))");
    assert!(matches!(
        body_of(&p, "user__z"),
        Ast::Call { callee: Callee::Prim(Prim::Query(QueryOp::ZeroP)), args, .. } if args.len() == 1
    ));
    assert!(matches!(
        body_of(&p, "user__s"),
        Ast::Call { callee: Callee::Prim(Prim::Query(QueryOp::Seq)), args, .. } if args.len() == 1
    ));
}

#[test]
fn shadowed_zero_and_seq_calls_keep_the_user_binding() {
    let p = prog("(defn f [zero? x] (zero? x)) (defn seq [x] x) (defn g [x] (seq x))");
    assert!(matches!(body_of(&p, "user__f"), Ast::CallValue { .. }));
    assert!(matches!(
        body_of(&p, "user__g"),
        Ast::Call { callee: Callee::Fn(name), .. } if name == "user__seq"
    ));
}

/// Comparisons keep the inline primitive with two arguments and the arity
/// diagnostic with none (#644); the one and three-or-more argument calls are
/// covered by the `variadic-comparison-calls` conformance case, because they
/// need the compiled core.
#[test]
fn comparison_calls_keep_the_primitive_and_reject_no_arguments() {
    for (src, prim) in [
        ("(< 1 2)", Prim::Lt),
        ("(<= 1 2)", Prim::Le),
        ("(= 1 2)", Prim::Eq),
    ] {
        assert!(
            matches!(
                prog(src).main_body.last(),
                Some(Ast::Call { callee: Callee::Prim(p), .. }) if *p == prim
            ),
            "{src}"
        );
    }
    for src in ["(<)", "(=)", "(>=)"] {
        let diagnostics = err(src);
        assert_eq!(diagnostics.items[0].code, "E0105", "{src}");
    }
}

/// `http-server-open` takes a port and an optional IPv4 host (#645).
#[test]
fn http_server_open_accepts_an_optional_host() {
    for (src, argc) in [
        ("(http-server-open 0)", 1),
        ("(http-server-open 0 \"0.0.0.0\")", 2),
    ] {
        assert!(
            matches!(
                prog(src).main_body.last(),
                Some(Ast::Call { callee: Callee::Prim(Prim::HttpServerOpen), args, .. })
                    if args.len() == argc
            ),
            "{src}"
        );
    }
    for src in ["(http-server-open)", "(http-server-open 0 \"h\" 1)"] {
        assert_eq!(err(src).items[0].code, "E0105", "{src}");
    }
}

#[test]
fn process_stop_primitives_take_no_arguments() {
    for (src, prim) in [
        ("(process-stop-handler!)", Prim::ProcessStopHandler),
        ("(process-stop-requested?)", Prim::ProcessStopRequested),
    ] {
        assert!(
            matches!(
                prog(src).main_body.last(),
                Some(Ast::Call { callee: Callee::Prim(p), args, .. }) if *p == prim && args.is_empty()
            ),
            "{src}"
        );
    }
    for src in ["(process-stop-handler! 1)", "(process-stop-requested? 1)"] {
        assert_eq!(err(src).items[0].code, "E0105", "{src}");
    }
}

/// `()` evaluates to the empty list, like `'()` (#734).
#[test]
fn the_empty_list_literal_evaluates_to_the_empty_list() {
    for source in ["()", "^:m ()"] {
        let program = prog(source);
        assert!(
            matches!(
                program.main_body.last(),
                Some(Ast::Call { callee: Callee::Prim(Prim::List), args, .. }) if args.is_empty()
            ),
            "{source}"
        );
    }
}

/// Integer literals outside the 63-bit fixnum lower to a boxed-Long constructor,
/// in code and in quoted data (ADR-0026, #888).
#[test]
fn integer_literals_outside_the_fixnum_range_build_boxed_longs() {
    for (source, high, low) in [
        ("4611686018427387904", 0x4000_0000, 0),
        ("-4611686018427387905", -0x4000_0001, 0xFFFF_FFFF),
        ("9223372036854775807", 0x7FFF_FFFF, 0xFFFF_FFFF),
        ("-9223372036854775808", -0x8000_0000, 0),
    ] {
        let program = prog(source);
        assert!(
            matches!(
                program.main_body.last(),
                Some(Ast::Call { callee: Callee::Prim(Prim::Query(QueryOp::LongFromHalves)), args, .. })
                    if matches!(args.as_slice(), [Ast::Int(h), Ast::Int(l)] if *h == high && *l == low)
            ),
            "{source}"
        );
    }
    let quoted = prog("'[1 (4611686018427387904)]");
    let Some(Ast::VecLit(items)) = quoted.main_body.last() else {
        panic!("vetor citado esperado");
    };
    let Ast::Call { args, .. } = &items[1] else {
        panic!("lista citada esperada");
    };
    assert!(matches!(
        &args[0],
        Ast::Call {
            callee: Callee::Prim(Prim::Query(QueryOp::LongFromHalves)),
            ..
        }
    ));
}

/// `letfn*` analyzes like `letfn`; a malformed one is E0115, not E0101 (#728).
#[test]
fn letfn_star_is_a_special_form() {
    prog("(letfn* [f (fn g [n] n)] (f 3))");
    let diagnostics = err("(letfn* [f 1] (f))");
    assert_eq!(diagnostics.items[0].code, "E0115");
}

/// An unsupported `deftype*` is E0100 naming the form, not E0101 (#731).
#[test]
fn an_unsupported_deftype_star_is_e0100() {
    let diagnostics = err("(deftype* a/T a.T [x] :implements [clojure.lang.IType] :load-ns true)");
    assert_eq!(diagnostics.items[0].code, "E0100");
    assert!(diagnostics.items[0]
        .message
        .starts_with("deftype* não suportado"));
}

#[test]
fn jdk_emulation_is_on_by_default() {
    assert_eq!(
        AnalyzeOptions::default().jdk_emulation,
        JdkEmulation::Enabled,
        "emulation is on by default (#893)"
    );
}

#[test]
fn an_if_with_a_literal_test_keeps_only_the_branch_it_takes() {
    let p = prog(concat!(
        "(defn c [n] (cond (< n 0) -1 :else 1))",
        "(defn k [] (if :a 1 2)) (defn s [] (if \"\" 1 2)) (defn z [] (if 0 1 2))",
        "(defn t [] (if true 1 2)) (defn f [] (if false 1 2)) (defn n [] (if nil 1 2))",
    ));
    // `cond` expands as on the JVM, `(if :else 1 (cond))`; the test is folded.
    let Ast::If(_, _, otherwise) = body_of(&p, "user__c") else {
        panic!("cond keeps its first test");
    };
    assert!(matches!(**otherwise, Ast::Int(1)), "{otherwise:?}");
    for (name, taken) in [("k", 1), ("s", 1), ("z", 1), ("t", 1), ("f", 2), ("n", 2)] {
        assert!(
            matches!(body_of(&p, &format!("user__{name}")), Ast::Int(v) if *v == taken),
            "{name}"
        );
    }
}

#[test]
fn an_if_with_a_literal_test_still_analyzes_the_branch_it_drops() {
    // The JVM compiles both branches: an unresolved name in the dead one is an error.
    err("(defn f [] (if :else 1 nao-existe))");
}

#[test]
fn an_if_whose_test_is_not_a_literal_keeps_both_branches() {
    let p = prog("(defn f [x] (if x 1 2)) (defn g [] (if [] 1 2))");
    assert!(matches!(body_of(&p, "user__f"), Ast::If(..)));
    assert!(matches!(body_of(&p, "user__g"), Ast::If(..)));
}

/// The call `(+ a 1)` at each position of `src` read as source `source`.
fn call_spans(source: clojure_span::SourceId, src: &str) -> Vec<Option<clojure_span::Span>> {
    let forms = clojure_reader::read_all(source, src).expect("lê");
    let program = analyze(&forms).expect("analisa");
    program
        .main_body
        .iter()
        .filter_map(|ast| match ast {
            Ast::Call { span, .. } | Ast::CallValue { span, .. } | Ast::Apply { span, .. } => {
                Some(*span)
            }
            _ => None,
        })
        .collect()
}

/// #493: each call keeps the byte range and source of its own form, also after
/// multi-byte UTF-8 text and in a second source.
#[test]
fn calls_carry_the_span_of_their_form() {
    let src = "\"ção\" (+ 1 2)\n(+ 1 2)";
    assert_eq!(
        call_spans(0, src),
        [
            Some(clojure_span::Span::new(0, 8, 15)),
            Some(clojure_span::Span::new(0, 16, 23)),
        ]
    );
    assert_eq!(
        call_spans(3, "(+ 1 2)"),
        [Some(clojure_span::Span::new(3, 0, 7))]
    );
}

/// #493: indirect calls and `apply` carry their form's span too.
#[test]
fn value_calls_and_apply_carry_the_span_of_their_form() {
    let src = "(def g inc) (g 1) (apply g [1])";
    assert_eq!(
        call_spans(0, src),
        [
            Some(clojure_span::Span::new(0, 12, 17)),
            Some(clojure_span::Span::new(0, 18, 31)),
        ]
    );
}

/// #493: a call written inside a macro keeps the span of its own form, not the
/// span of the macro call that expanded around it.
#[test]
fn a_call_inside_a_macro_keeps_its_own_span() {
    let forms = expand_all(&clojure_reader::read_all(0, "(when (< 0 1) (+ 1 2))").expect("lê"));
    let program = analyze(&forms).expect("analisa");
    let Some(Ast::If(_, then, _)) = program.main_body.last() else {
        panic!("expected when to expand to if");
    };
    let call = match then.as_ref() {
        Ast::Do(items) => items.last().expect("when body"),
        other => other,
    };
    let Ast::Call { span, .. } = call else {
        panic!("expected the call in the then branch");
    };
    assert_eq!(*span, Some(clojure_span::Span::new(0, 14, 21)));
}

/// The analyzed lambda `Function` that `MakeFn` names.
fn lambda<'p>(program: &'p Program, ast: &Ast) -> &'p Function {
    let Ast::MakeFn { lambda, .. } = ast else {
        panic!("expected a fn value, got {ast:?}");
    };
    program
        .functions
        .iter()
        .find(|f| &f.name == lambda)
        .expect("lambda")
}

/// #1405: `def`, `fn` values, their functions and each arity carry the span of
/// their own form, after multi-byte UTF-8 text.
#[test]
fn functions_and_defs_carry_the_span_of_their_form() {
    use clojure_span::Span;
    let program = prog("\"ção\" (def f (fn [x] x))\n(fn ([y] y) ([y z] z))");
    let Ast::DefGlobal { value, span, .. } = &program.main_body[1] else {
        panic!("expected def");
    };
    assert_eq!(*span, Some(Span::new(0, 8, 26)));
    let Ast::MakeFn { span, .. } = value.as_ref() else {
        panic!("expected fn value");
    };
    assert_eq!(*span, Some(Span::new(0, 15, 25)));
    let single = lambda(&program, value);
    assert_eq!(single.span, Some(Span::new(0, 15, 25)));
    assert_eq!(single.methods[0].span, Some(Span::new(0, 15, 25)));
    let multi = lambda(&program, &program.main_body[2]);
    assert_eq!(multi.span, Some(Span::new(0, 27, 49)));
    let arities: Vec<_> = multi.methods.iter().map(|m| m.span).collect();
    assert_eq!(
        arities,
        [Some(Span::new(0, 31, 38)), Some(Span::new(0, 39, 48))]
    );
}

/// #1405: a `defn` function carries the span of the `defn` form, in its source.
#[test]
fn a_defn_function_carries_the_span_of_its_form() {
    let forms = expand_all(&clojure_reader::read_all(4, "(defn g [x] x)").expect("lê"));
    let program = analyze(&forms).expect("analisa");
    let g = program
        .functions
        .iter()
        .find(|f| !f.is_lambda)
        .expect("defn g");
    assert_eq!(g.span, Some(clojure_span::Span::new(4, 0, 14)));
}

/// The body of the method of `(deftype T [^long pos ^long other] R (step [_ x]
/// body))`, after the compiled-core stand-in of `__cljn-deftype-long`.
fn long_field_method(body: &str) -> String {
    let program = prog(&format!(
        "(ns clojure.core) (defn __cljn-deftype-long [v] v) (defn __cljn-bigint-literal [s] s) (ns user)
         (defprotocol R (step [r x]))
         (deftype T [^:unsynchronized-mutable ^long pos
                     ^:unsynchronized-mutable ^long other]
           R (step [_ x] {body}))"
    ));
    let method = program
        .functions
        .iter()
        .find(|function| function.name.starts_with("__impl"))
        .expect("the method of step");
    format!("{method:?}")
}

/// #1385: `set!` of a `^long` field stores a value that is a Long by
/// construction without `__cljn-deftype-long`: a literal, a `^long` field,
/// a core `inc`, `dec`, `+`, `-` or `*` of those, or a core `(long x)`.
#[test]
fn a_proven_long_is_stored_without_the_field_coercion() {
    for value in [
        "(inc pos)",
        "(dec pos)",
        "(+ pos 1)",
        "(- pos other)",
        "(* 2 (inc other))",
        "other",
        "7",
        "(long x)",
    ] {
        let method = long_field_method(&format!("(set! pos {value})"));
        assert!(!method.contains("__cljn-deftype-long"), "{value}: {method}");
    }
}

/// #1385: a value that is not a Long by construction keeps the coercion: a
/// parameter, a double, a BigInt literal, a quotient, an unknown operand and a
/// local that shadows a core arithmetic function.
#[test]
fn an_unproven_value_keeps_the_field_coercion() {
    for body in [
        "(set! pos x)",
        "(set! pos 2.5)",
        "(set! pos 12345678901234567890)",
        "(set! pos (/ pos 2))",
        "(set! pos (inc x))",
        "(let [inc (fn [v] v)] (set! pos (inc pos)))",
        "(let [long (fn [v] v)] (set! pos (long x)))",
    ] {
        let method = long_field_method(body);
        assert!(method.contains("__cljn-deftype-long"), "{body}: {method}");
    }
}
