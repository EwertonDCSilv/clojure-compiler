//! `clojure-native` command-line frontend.
//!
//! `read` emits a deterministic form dump; `eval` and `run` execute through the
//! bootstrap interpreter; and `build` reads the compiled core and user source
//! as one program, analyzes it, emits a Cranelift object, and links it with the
//! embedded C runtime. Temporary object and runtime-source files are removed
//! after the host C compiler exits. User-facing diagnostics remain Portuguese.
//!
//! Every command runs on a [`command_thread`] with a 1 GiB stack, so the
//! recursive reader, interpreter, analyzer and code generator handle every form
//! within the reader's nesting limit (#93) instead of overflowing the stack.

use clojure_interp::Interp;
use clojure_span::SourceMap;
use std::process::ExitCode;

mod build_reports;
mod command_thread;
mod data_readers;
mod jdk_emulation;
mod jvm_link;
mod macroexpand;
mod project;
mod resources;
mod runtime_cache;
mod session;

/// Compilable `clojure.core` subset prepended to every native build.
const CORE_COMPILED: &str = include_str!("core_compiled.clj");

/// Runs the subcommand on a thread with a stack sized for deep forms.
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    command_thread::run(move || run_command(&args))
}

/// Runs the subcommand in `args`; no argument or `--help` prints the usage.
fn run_command(args: &[String]) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("read") => cmd_read(&args[1..]),
        Some("eval") => cmd_eval(&args[1..]),
        Some("run") => cmd_run(&args[1..]),
        Some("--help") | Some("-h") | Some("help") | None => {
            print_usage();
            ExitCode::SUCCESS
        }
        Some("build") => cmd_build(&args[1..]),
        Some(other) => {
            eprintln!("comando desconhecido: {other}\n");
            print_usage();
            ExitCode::FAILURE
        }
    }
}

/// Prints the Portuguese usage text.
fn print_usage() {
    println!(
        "clojure-native {} — implementação nativa de Clojure (em desenvolvimento)\n\n\
         USO:\n\
         \x20 clojure-native read  <arquivo.clj>           Lê e imprime as forms (dump determinístico)\n\
         \x20 clojure-native eval  <expr>                  Avalia uma expressão (interpretador)\n\
         \x20 clojure-native run   <arquivo.clj> [--main]  Executa via interpretador (script)\n\
         \x20                                              [--source-path dir]...\n\
         \x20 clojure-native build <arquivo.clj> [-o out] [--opt-level nível] [--ir-opt modo] [--ir-experiment nome] [--ir-stats arquivo] [--link-report arquivo]\n\
         \x20                                              [--source-path dir]... [--resource-path dir]...\n\
         \x20                                              [--jvm-interop [--jvm-classpath cp]]\n\
         \x20                                              [--emulated-jdk-classes | --no-emulated-jdk-classes]\n\
         \x20                                              Compila para binário nativo\n\
         \n\
         NÍVEIS DE OTIMIZAÇÃO DO BUILD:\n\
         \x20 none | speed | speed-and-size\n\
         \x20 Padrão atual: none; speed permanece experimental devido ao gate Cormen\n\
         \n\
         IR DE OTIMIZAÇÃO OPCIONAL:\n\
         \x20 none | safe\n\
         \x20 Padrão: none; safe executa passes verificados e especialização de fixnum\n\
         \x20 --ir-experiment adr15 ativa o bundle isolado de valores/roots/ABI\n\
         \x20 --ir-stats ARQUIVO grava métricas estruturais determinísticas\n\
         \x20 --link-report ARQUIVO grava os módulos do runtime ligados e o motivo\n",
        env!("CARGO_PKG_VERSION")
    );
}

/// Reads `path`, reporting a failure on stderr.
fn read_file(path: &str) -> Result<String, ExitCode> {
    std::fs::read_to_string(path).map_err(|e| {
        eprintln!("erro ao ler {path}: {e}");
        ExitCode::FAILURE
    })
}

/// `read <file>`: prints each form of the file on its own line.
fn cmd_read(args: &[String]) -> ExitCode {
    let Some(path) = args.first() else {
        eprintln!("uso: clojure-native read <arquivo.clj>");
        return ExitCode::FAILURE;
    };
    let text = match read_file(path) {
        Ok(t) => t,
        Err(c) => return c,
    };
    let mut sm = SourceMap::new();
    let id = sm.add(path.clone(), text.clone());
    match clojure_reader::read_source(
        id,
        &text,
        &clojure_reader::Resolver::new("user").with_clojure_core(),
    ) {
        Ok(forms) => {
            for f in &forms {
                println!("{}", f.node);
            }
            ExitCode::SUCCESS
        }
        Err(diags) => {
            eprintln!("{}", diags.render(&sm));
            ExitCode::FAILURE
        }
    }
}

/// `eval <expr>`: evaluates the joined arguments with the interpreter and prints
/// the captured output, then the value.
fn cmd_eval(args: &[String]) -> ExitCode {
    if args.is_empty() {
        eprintln!("uso: clojure-native eval <expr>");
        return ExitCode::FAILURE;
    }
    let src = args.join(" ");
    let interpreter = session::script_session().and_then(|session| session.interpreter());
    let mut it = match interpreter {
        Ok(it) => it,
        Err(e) => {
            eprintln!("erro ao carregar core: {e}");
            return ExitCode::FAILURE;
        }
    };
    // Printing the result realizes its lazy seqs first, as the JVM's printer does.
    match it
        .eval_source("<eval>", &src)
        .and_then(|v| it.realize_value(&v))
    {
        Ok(v) => {
            let out = it.take_output();
            if !out.is_empty() {
                print!("{out}");
            }
            println!("{}", clojure_value::pr_str(&v));
            ExitCode::SUCCESS
        }
        Err(e) => {
            report(&e);
            ExitCode::FAILURE
        }
    }
}

/// `run <file> [--main] [--source-path dir]...`: interprets the file, loading
/// the namespaces it requires from the source roots, then calls `-main` with
/// `--main`, and finally runs the `core.async` work still queued.
fn cmd_run(args: &[String]) -> ExitCode {
    let Some(path) = args.first() else {
        eprintln!("uso: clojure-native run <arquivo.clj>");
        return ExitCode::FAILURE;
    };
    let text = match read_file(path) {
        Ok(t) => t,
        Err(c) => return c,
    };
    let roots = session::script_source_roots(path, &args[1..]);
    let mut it = match session::script_interpreter(roots) {
        Ok(it) => it,
        Err(e) => {
            eprintln!("erro ao carregar core: {e}");
            return ExitCode::FAILURE;
        }
    };
    // Script forms execute from top to bottom. `--main` adds an explicit
    // zero-argument call to `-main` after all top-level forms have run.
    if let Err(e) = it.eval_file(path, &text) {
        flush_streams(&it);
        report(&e);
        return ExitCode::FAILURE;
    }
    if args.iter().any(|a| a == "--main") {
        if let Err(e) = it.call_main() {
            flush_streams(&it);
            report(&e);
            return ExitCode::FAILURE;
        }
    }
    // As the compiled program does after its last form, the core.async
    // dispatch queue runs to empty (ADR-0023, #1247).
    if let Err(e) = it.run_pending_async() {
        flush_streams(&it);
        report(&e);
        return ExitCode::FAILURE;
    }
    flush_streams(&it);
    ExitCode::SUCCESS
}

/// Writes the text the interpreted program printed to `*out*` and `*err*`
/// to the process's standard output and standard error.
fn flush_streams(it: &Interp) {
    print!("{}", it.take_output());
    eprint!("{}", it.take_errors());
}

/// The executable name `build` writes without `-o`: the stem of `path`, or `a`.
fn default_output(path: &str) -> String {
    std::path::Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "a".to_string())
}

/// Stage 0 prepends the compiled bootstrap core, so its functions are available
/// without user declarations (ADR-0005); the forms that embed the declared
/// resource roots follow it, ahead of every dependency (#409).
///
/// # Errors
///
/// The rendered message of an internal core reader error or of a resource
/// root that cannot be embedded.
pub(crate) fn core_forms(
    sm: &mut SourceMap,
    resource_roots: &[std::path::PathBuf],
) -> Result<Vec<clojure_syntax::SForm>, String> {
    let core_id = sm.add("clojure/core.clj", CORE_COMPILED);
    let mut forms = clojure_reader::read_all(core_id, CORE_COMPILED)
        .map_err(|d| format!("erro interno no core.clj compilável:\n{}", d.render(sm)))?;
    forms.extend(resources::resource_forms(resource_roots, sm)?);
    Ok(forms)
}

/// `build <file>`: parses the flags; reads the compiled core, resources,
/// required namespaces and the entry; expands user macros; analyzes; emits the
/// object; and links it with the C runtime.
fn cmd_build(args: &[String]) -> ExitCode {
    let (args, jvm) = match jvm_link::take_options(args) {
        Ok(split) => split,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let (args, jdk_emulation) = jdk_emulation::take_option(&args, jvm.enabled);
    // The first positional argument is the source file; flags configure the
    // output path and Cranelift optimization level.
    let mut path = None;
    let mut output = None;
    let mut optimization_level = None;
    let mut ir_optimization = None;
    let mut ir_experiment = None;
    let mut ir_stats_path = None;
    let mut link_report_path = None;
    let mut source_paths: Vec<std::path::PathBuf> = Vec::new();
    let mut resource_roots: Vec<std::path::PathBuf> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--output" => {
                output = args.get(i + 1).cloned();
                i += 2;
            }
            flag @ ("--source-path" | "--resource-path") => {
                let Some(value) = args.get(i + 1) else {
                    eprintln!("{flag} requer um diretório");
                    return ExitCode::FAILURE;
                };
                let roots = match flag {
                    "--source-path" => &mut source_paths,
                    _ => &mut resource_roots,
                };
                roots.push(std::path::PathBuf::from(value));
                i += 2;
            }
            "--opt-level" => {
                let Some(value) = args.get(i + 1) else {
                    eprintln!("--opt-level requer um valor: none, speed ou speed-and-size");
                    return ExitCode::FAILURE;
                };
                match value.parse::<clojure_codegen::OptimizationLevel>() {
                    Ok(level) => optimization_level = Some(level),
                    Err(message) => {
                        eprintln!("nível de otimização inválido `{value}`; {message}");
                        return ExitCode::FAILURE;
                    }
                }
                i += 2;
            }
            "--ir-opt" => {
                let Some(value) = args.get(i + 1) else {
                    eprintln!("--ir-opt requer um valor: none ou safe");
                    return ExitCode::FAILURE;
                };
                match value.parse::<clojure_codegen::IrOptimizationMode>() {
                    Ok(mode) => ir_optimization = Some(mode),
                    Err(message) => {
                        eprintln!("modo de IR inválido `{value}`; {message}");
                        return ExitCode::FAILURE;
                    }
                }
                i += 2;
            }
            "--ir-experiment" => {
                let Some(value) = args.get(i + 1) else {
                    eprintln!("--ir-experiment requer um valor: none ou adr15");
                    return ExitCode::FAILURE;
                };
                match value.parse::<clojure_codegen::IrExperiment>() {
                    Ok(experiment) => ir_experiment = Some(experiment),
                    Err(message) => {
                        eprintln!("experimento de IR inválido `{value}`; {message}");
                        return ExitCode::FAILURE;
                    }
                }
                i += 2;
            }
            flag @ ("--ir-stats" | "--link-report") => {
                let Some(value) = args.get(i + 1) else {
                    eprintln!("{flag} requer um caminho de saída");
                    return ExitCode::FAILURE;
                };
                let report = match flag {
                    "--ir-stats" => &mut ir_stats_path,
                    _ => &mut link_report_path,
                };
                *report = Some(std::path::PathBuf::from(value));
                i += 2;
            }
            option if option.starts_with('-') => {
                eprintln!("opção de build desconhecida: {option}");
                return ExitCode::FAILURE;
            }
            other => {
                if path.is_none() {
                    path = Some(other.to_string());
                } else {
                    eprintln!("argumento inesperado no build: {other}");
                    return ExitCode::FAILURE;
                }
                i += 1;
            }
        }
    }
    let Some(path) = path else {
        eprintln!("uso: clojure-native build <arquivo.clj> [-o saída]");
        return ExitCode::FAILURE;
    };
    let text = match read_file(&path) {
        Ok(t) => t,
        Err(c) => return c,
    };
    let out_name = output.unwrap_or_else(|| default_output(&path));

    // The entry file's own directory is always a resolution root (ADR-0013).
    if let Some(parent) = std::path::Path::new(&path).parent() {
        source_paths.push(parent.to_path_buf());
    }

    let mut sm = SourceMap::new();
    // Stages 0 and 1: the core and resources, then the entry, each read with a
    // distinct source identity.
    let mut forms = match core_forms(&mut sm, &resource_roots) {
        Ok(f) => f,
        Err(msg) => {
            eprintln!("{msg}");
            return ExitCode::FAILURE;
        }
    };
    // Stage 1b: the entry, its `:require`d namespaces in dependency order
    // (ADR-0013 Gate 1) and their data reader tags (#753).
    let id = sm.add(path.clone(), text.clone());
    let session = session::BuildSession::new(&forms, resource_roots.clone());
    let entry = match project::load_entry(id, source_paths, &mut sm, &mut forms, &session) {
        Ok(entry) => entry,
        Err(msg) => {
            eprintln!("{msg}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(span) = entry.exit_span {
        forms.extend(project::exit_forms(&entry.loaded, span));
    }
    // Stage 1c: expand same-namespace user macros at build time (ADR-0004).
    let forms = match macroexpand::expand_user_macros(forms, &session, &sm) {
        Ok(forms) => forms,
        Err(d) => {
            eprintln!("{}", d.render(&sm));
            return ExitCode::FAILURE;
        }
    };
    // Stage 2: resolve and validate the combined program.
    let options = clojure_analyzer::AnalyzeOptions {
        jvm_interop: jvm.enabled,
        jdk_emulation,
    };
    let mut program = match clojure_analyzer::analyze_with(&forms, &options) {
        Ok(p) => p,
        Err(d) => {
            eprintln!("{}", d.render(&sm));
            return ExitCode::FAILURE;
        }
    };
    // Stage 2b: drop the functions no program path reaches, most of the
    // compiled core, so code generation lowers only the rest (#662).
    clojure_analyzer::prune_unreachable_functions(&mut program);
    // Stage 3: lower the analyzed program to a host object.
    let codegen_options = clojure_codegen::CodegenOptions {
        optimization_level: optimization_level.unwrap_or(clojure_codegen::OptimizationLevel::None),
        ir_optimization: ir_optimization.unwrap_or(clojure_codegen::IrOptimizationMode::None),
        ir_experiment: ir_experiment.unwrap_or(clojure_codegen::IrExperiment::None),
    };
    let compiled = match clojure_codegen::compile_program(&program, codegen_options) {
        Ok(compiled) => compiled,
        Err(d) => {
            eprintln!("{}", d.render(&sm));
            return ExitCode::FAILURE;
        }
    };
    let (obj, optimization_stats) = (&compiled.object, &compiled.stats);
    if let Some(path) = ir_stats_path {
        let stats = optimization_stats.to_json();
        if build_reports::write(&path, &stats, "otimização").is_err() {
            return ExitCode::FAILURE;
        }
    }
    if let Some(path) = link_report_path {
        let report = clojure_codegen::runtime_modules::link_report(&compiled.runtime_symbols)
            .unwrap_or_else(|error| format!("# {error}\n"));
        if build_reports::write(&path, &report, "link").is_err() {
            return ExitCode::FAILURE;
        }
    }

    // Stage 4: materialize the object and amalgamated runtime, then ask the host
    // C compiler driver to link the final executable.
    let tmp = std::env::temp_dir();
    let obj_path = tmp.join(format!("{out_name}.o"));
    let rt_path = tmp.join(format!("{out_name}.cljn_runtime.c"));
    if let Err(e) = std::fs::write(&obj_path, obj) {
        eprintln!("erro ao escrever objeto: {e}");
        return ExitCode::FAILURE;
    }
    let runtime = match jvm_link::runtime(&jvm, &tmp.join(format!("{out_name}.cljn_jvm"))) {
        Ok(runtime) => runtime,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(e) = std::fs::write(&rt_path, &runtime.source) {
        eprintln!("erro ao escrever runtime: {e}");
        return ExitCode::FAILURE;
    }
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".to_string());
    let job = runtime_cache::LinkJob {
        object: &obj_path,
        runtime: &rt_path,
        output: &out_name,
        extra_args: &runtime.cc_args,
        runtime_symbols: &compiled.runtime_symbols,
    };
    let status = runtime_cache::link(&cc, &job);
    let _ = std::fs::remove_file(&obj_path);
    let _ = std::fs::remove_file(&rt_path);
    match status {
        Ok(s) if s.success() => {
            println!("binário nativo gerado: {out_name}");
            ExitCode::SUCCESS
        }
        Ok(s) => {
            eprintln!("linker ({cc}) falhou com status {s}");
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("falha ao invocar o linker `{cc}`: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Prints an interpreter error with its source range.
fn report(e: &clojure_interp::EvalError) {
    match e.span {
        Some(s) => eprintln!("erro: {} [{}:{}..{}]", e.msg, s.source, s.start, s.end),
        None => eprintln!("erro: {}", e.msg),
    }
}

#[cfg(test)]
#[path = "../tests/unit/main/mod.rs"]
mod tests;
