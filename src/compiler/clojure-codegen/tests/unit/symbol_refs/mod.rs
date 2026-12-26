//! Unit tests for symbol_refs.rs: a generated function declares each symbol
//! it calls or addresses once, and every function has its own declarations.

use crate::runtime_imports::capture_clif;
use crate::{compile_program, CodegenOptions};
use clojure_analyzer::{Ast, Callee, FnMethod, Function, Prim, Program};

fn prim(prim: Prim, args: Vec<Ast>) -> Ast {
    Ast::call(Callee::Prim(prim), args, None)
}

/// `(defn name [x] body)`, where `body` reads `x` as local 0.
fn function(name: &str, body: Ast) -> Function {
    let method = FnMethod::new(vec!["x".to_owned()], None, body, None);
    Function::of_methods(name.to_owned(), vec![method], 1, false, None)
}

/// `(+ x (+ x (+ x 1)))`: three slow paths call `cljn_add`, and every root
/// push and call reads or writes `gc_sp`.
fn repeated_runtime_calls() -> Ast {
    let x = || Ast::Local(0);
    let inner = prim(Prim::Add, vec![x(), Ast::Int(1)]);
    let middle = prim(Prim::Add, vec![x(), inner]);
    prim(Prim::Add, vec![x(), middle])
}

/// The CLIF text of every function of `functions`, then of `main`.
fn clif_of(functions: Vec<Function>) -> Vec<String> {
    let program = Program {
        functions,
        main_body: vec![Ast::Nil],
        main_local_count: 0,
        global_count: 0,
    };
    let (compiled, texts) = capture_clif(|| compile_program(&program, CodegenOptions::default()));
    compiled.expect("compiles");
    texts
}

/// The external names of the preamble declarations of `clif` whose
/// definition starts with `kind` (`fn` or `gv`), one per declaration.
fn declared_names(clif: &str, kind: &str) -> Vec<String> {
    clif.lines()
        .map(str::trim)
        .filter(|line| line.starts_with(kind) && line.contains(" = "))
        .filter_map(|line| line.split_whitespace().find(|word| word.starts_with("u")))
        .map(str::to_owned)
        .collect()
}

/// Asserts that no name of `names` is declared twice in `clif`.
fn assert_unique(clif: &str, names: &[String]) {
    let mut sorted = names.to_vec();
    sorted.sort();
    let before = sorted.len();
    sorted.dedup();
    assert_eq!(before, sorted.len(), "a symbol is declared twice:\n{clif}");
}

/// #509: repeated calls of `cljn_add` and repeated uses of `gc_sp` and
/// `gc_stack` refer to one declaration each.
#[test]
fn each_symbol_is_declared_once_per_function() {
    let texts = clif_of(vec![function("user__f", repeated_runtime_calls())]);
    let clif = &texts[0];
    let functions = declared_names(clif, "fn");
    let globals = declared_names(clif, "gv");
    assert!(!functions.is_empty() && !globals.is_empty(), "{clif}");
    assert_unique(clif, &functions);
    assert_unique(clif, &globals);
}

/// #509: the cache belongs to one function: a second function that calls the
/// same runtime symbols declares them again, in its own preamble.
#[test]
fn functions_have_independent_declarations() {
    let texts = clif_of(vec![
        function("user__f", repeated_runtime_calls()),
        function("user__g", repeated_runtime_calls()),
    ]);
    let first = declared_names(&texts[0], "fn");
    let second = declared_names(&texts[1], "fn");
    assert_eq!(first, second, "{}\n{}", texts[0], texts[1]);
}

/// #482: a generated function declares the runtime functions it calls as
/// `colocated`, so Cranelift emits a direct `call rel32` to them.
#[test]
fn runtime_functions_are_colocated() {
    let texts = clif_of(vec![function("user__f", repeated_runtime_calls())]);
    let clif = &texts[0];
    let declarations: Vec<&str> = clif
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("fn") && line.contains(" = "))
        .collect();
    assert!(!declarations.is_empty(), "{clif}");
    for declaration in declarations {
        assert!(declaration.contains("colocated"), "{declaration}");
    }
}

/// #482: the object calls `cljn_add` through a PC-relative branch
/// relocation (`R_X86_64_PLT32`), not through its GOT entry. Each function
/// has its own `.text.<name>` section.
#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
#[test]
fn runtime_calls_are_direct_branch_relocations() {
    use cranelift_object::object::elf::{
        R_X86_64_GOTPCREL, R_X86_64_PLT32, R_X86_64_REX_GOTPCRELX,
    };
    use cranelift_object::object::read::elf::ElfFile64;
    use cranelift_object::object::{
        Endianness, Object, ObjectSection, ObjectSymbol, RelocationFlags, RelocationTarget,
    };

    let program = Program {
        functions: vec![function("user__f", repeated_runtime_calls())],
        main_body: vec![Ast::Nil],
        main_local_count: 0,
        global_count: 0,
    };
    let bytes = crate::compile_object(&program).expect("compiles");
    let file = ElfFile64::<Endianness>::parse(&*bytes).expect("ELF object");
    let mut types = Vec::new();
    let text = file
        .sections()
        .filter(|section| section.name().is_ok_and(|name| name.starts_with(".text")));
    for (_, relocation) in text.flat_map(|section| section.relocations()) {
        let RelocationTarget::Symbol(index) = relocation.target() else {
            continue;
        };
        let symbol = file.symbol_by_index(index).expect("symbol");
        if symbol.name() != Ok("cljn_add") {
            continue;
        }
        if let RelocationFlags::Elf { r_type } = relocation.flags() {
            types.push(r_type);
        }
    }
    assert!(types.contains(&R_X86_64_PLT32), "{types:?}");
    for indirect in [R_X86_64_GOTPCREL, R_X86_64_REX_GOTPCRELX] {
        assert!(!types.contains(&indirect), "{types:?}");
    }
}
