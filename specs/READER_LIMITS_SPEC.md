# Reader resource limits

Tracking: [#93](https://github.com/EwertonDCSilv/clojure-compiler/issues/93).
Implementation: [`nesting.rs`](../src/compiler/clojure-reader/src/nesting.rs),
[`140_reader.c`](../src/compiler/clojure-codegen/runtime/140_reader.c) and the
command thread in
[`command_thread.rs`](../src/compiler/clojure-native-cli/src/command_thread.rs).
Executable contract:
[`tests/unit/nesting`](../src/compiler/clojure-reader/tests/unit/nesting/mod.rs),
`test_reader_nesting_is_bounded` in
[`runtime_unit.c`](../src/compiler/clojure-codegen/tests/c/runtime_unit.c) and the
nesting tests in
[`cli_commands.rs`](../src/compiler/clojure-native-cli/tests/cli_commands.rs).

The readers are recursive descent parsers. Without a bound, adversarial nesting
such as 100 000 `[` exhausts the native stack and aborts the process, where a
diagnostic is expected. This document fixes the one limit the readers enforce and
explains why they need no other.

## Nesting depth

| Reader | Limit | Exceeding it |
| --- | --- | --- |
| Compiler reader (`read`, `run`, `eval`, `build`) | `MAX_NESTING_DEPTH` = 2048 levels | E0046 `aninhamento acima do limite de 2048 níveis do reader`, spanning the first character of the form one level too deep |
| Runtime `read-string`, `clojure.edn/read-string`, `read` on a string reader | `RS_MAX_DEPTH` = 2048 levels | `{:kind :invalid-input}`, as any other malformed input |

1. **Levels.** A top-level form is level 1. Every collection (`(`, `[`, `{`, `#{`,
   `#(`, `#:ns{`) and every reader macro that wraps a form (`'`, `` ` ``, `~`,
   `~@`, `@`, `#'`, `^`, tagged literals, `#?`, `#?@`, `#_`) adds a level to
   the form it reads. A `#_` or `#?` met while skipping trivia takes its own level,
   so chains of discarded forms are bounded too.
2. **Same limit in both readers.** Depth never makes the runtime reader reject a
   form of its supported syntax that the compiler reader accepts.
3. **No configuration.** The limit is a constant. Clojure 1.12.5 has no reader
   depth option either; the JVM reader instead stops with `StackOverflowError`
   near 1156 levels on the default thread stack, and syntax-quote near 600. Every
   form the JVM oracle can read is within the native limit.

The CLI runs each command on a thread with a 1 GiB stack (`COMMAND_STACK_BYTES`).
Analysis, macroexpansion and code generation recurse over the form, and
syntax-quote expands each level into four or five, so a syntax-quoted form at
the reader limit needs far more than the 8 MiB main-thread stack. The size is
reserved address space, not committed memory.
`forms_within_the_nesting_limit_build_and_run` builds and runs a syntax-quoted
form 1500 levels deep.

## Sizes and form counts

The readers impose no limit on token, string or collection size, or on the
number of forms in an input. Reading is linear in the input, and every
allocation is bounded by a constant factor of the input already in memory, so a
size limit would reject valid programs without bounding anything the input does
not already bound. Measured on the release build with `clojure-native read`:

| Input | Time |
| --- | --- |
| One 20 MB string literal | 0.18 s |
| One 20 MB symbol | 0.14 s |
| One vector of 2 000 000 elements | 0.22 s |
| 2 000 000 top-level forms | 1.3 s |
| One map of 1 000 000 entries | 1.1 s |

The memory a source file can occupy is limited where the CLI loads it, by the
operating system.

## Cost

The depth counter costs no measurable instructions. The command thread makes the
process multithreaded, which turns off glibc's single-thread fast path in
`malloc` and `free`: `clojure-native read` of multi-megabyte inputs executes 0.2%
to 9.5% more instructions, all inside the allocator. A `build` executes 0.12% to
0.14% more instructions in total, because the C compiler dominates it. Programs the
compiler builds are unaffected, except that `read-string` counts levels.

## Change policy

Raising either limit requires the stack measurements above to be repeated for
`build` and `run` at the new depth; the two limits change together.
