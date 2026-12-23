//! Thread that runs a CLI command with a stack sized for the reader's nesting
//! limit (#93).
//!
//! The reader, interpreter, analyzer and code generator recurse over a form, so
//! a form at [`clojure_reader::MAX_NESTING_DEPTH`] needs far more than the
//! 8 MiB main-thread stack. See `specs/READER_LIMITS_SPEC.md`.

use std::process::ExitCode;

/// Stack reserved for the thread that runs a command.
///
/// INVARIANT: large enough for the recursion of every pipeline stage on a form
/// nested [`clojure_reader::MAX_NESTING_DEPTH`] levels deep, including a syntax
/// quote, whose expansion is several times deeper than its source; the CLI
/// tests check that bound in a debug build. Only the pages a command touches
/// are committed.
const COMMAND_STACK_BYTES: usize = 1 << 30;

/// Stack the build-time interpreter may use on the command thread before a
/// macro body's recursion throws `java.lang.StackOverflowError` (#1126).
///
/// INVARIANT: half of [`COMMAND_STACK_BYTES`], so the interpreter's frames
/// between two budget checks and the pipeline below it always fit.
const INTERPRETER_STACK_BYTES: usize = COMMAND_STACK_BYTES / 2;

/// `interp` with the stack budget of the command thread, which runs every
/// interpreter the CLI creates.
pub(crate) fn budgeted(mut interp: clojure_interp::Interp) -> clojure_interp::Interp {
    interp.set_stack_budget(INTERPRETER_STACK_BYTES);
    interp
}

/// Runs `command` on a thread with a [`COMMAND_STACK_BYTES`] stack and returns
/// its exit code, or failure when it panics or the thread cannot start.
pub(crate) fn run(command: impl FnOnce() -> ExitCode + Send + 'static) -> ExitCode {
    let thread = std::thread::Builder::new()
        .name("clojure-native".into())
        .stack_size(COMMAND_STACK_BYTES)
        .spawn(command);
    match thread.map(|handle| handle.join()) {
        Ok(Ok(code)) => code,
        // The panic hook already reported a panicking command.
        Ok(Err(_)) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("erro ao iniciar o comando: {error}");
            ExitCode::FAILURE
        }
    }
}
