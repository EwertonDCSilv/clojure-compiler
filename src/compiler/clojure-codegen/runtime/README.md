# Runtime C modules

[Project README](../../../README.md) ·
[Architecture guide](../../../docs/architecture.md) ·
[Runtime specification](../../../specs/RUNTIME_SPEC.md)

The native runtime is physically split by subsystem. `clojure-codegen` concatenates the
fragments with `include_str!`; `runtime_all.c` and the compatibility entry point
`../runtime.c` provide the same ordering to C-native tools, as one translation unit with
internal `static` visibility.

The default native build also compiles the runtime per module (#1210):
`runtime_modules::module_source` gives each module of `runtime_modules::MODULES` its own
translation unit, the shared fragments `00_types.c`, `01_abi.c` and `02_internal.c` followed
by the module's fragments, under `CLJN_SPLIT_RUNTIME`. There the internal entry points of
`02_internal.c`, marked `CLJN_INTERNAL`, are hidden globals. A function or object that one
module defines and another uses belongs in `02_internal.c`; a codegen unit test checks this
against `make runtime-inventory`, and `tests/runtime_c.rs` compiles every module on its own.
`make runtime-modules-check` runs these checks with the link-report, symbol and
executable-size contracts of `clojure-native-cli/tests/link_report.rs`; it is the
promotion gate of the module model and a stage of `make pre-release-check` (#1215).

On x86-64 every runtime object is compiled with `-mpopcnt`, and `cljn_set_args`, the
first runtime entry of a generated `main`, refuses a CPU without POPCNT with a
diagnostic and status 1 ([ADR-0032](../../../../specs/adr/0032-runtime-minimum-isa-popcnt.md), #1381).

The order is dependency-sensitive:

| Module | Responsibility |
| --- | --- |
| `00_types.c` | headers, tagged values, object layouts and forward declarations |
| `02_internal.c` | prototypes of the internal entry points one module uses from another, `static` in the single translation unit and hidden globals in the per-module build (#1210) |
| `01_abi.c` | prototypes of the entry points and data objects generated code imports, generated from `abi.tsv` by `make runtime-abi` (#1209) |
| `10_gc.c` | shadow stack, allocation entry point, collection budgets, tracing and finalization |
| `11_gc_heap.c` | heap of size-class slabs with sticky mark and allocation bitmaps, per-slab bitmap sweeping, card bytes and the large-object list (#1316, ADR-0035) |
| `12_gc_generations.c` | young and old generations (ADR-0035): dirty-card re-tracing, minor and major collections, their policy and the `CLJN_GC_VERIFY` write-barrier check (#1173, #1174) |
| `20_values_and_functions.c` | strings, boxed 64-bit Longs (ADR-0026), cons cells, functions, calls and the weak keyword intern table |
| `25_bigint.c` | arbitrary-precision integers shared by `clojure.lang.BigInt` and `java.math.BigInteger` (ADR-0027): limb arithmetic, comparison, hashing, parsing and decimal text |
| `26_bigint_division.c` | `quot` and `mod` over BigInts with Knuth's algorithm D, and the Long division contract of ADR-0026 |
| `27_bigint_conversion.c` | integer tower conversions (correctly rounded doubles, range-checked `long`) and the promoting `+' -' *'` |
| `28_ratio.c` | `clojure.lang.Ratio` (ADR-0027): exact `/`, rational arithmetic, comparison, equality, the DECIMAL64 double value and `a/b` text |
| `29_bigdec.c` | `java.math.BigDecimal` (ADR-0027): `bigdec`, scaled arithmetic, exact `/`, comparison, equality, hashing, `BigDecimal.toString` text and the exact dispatch of the numeric slow paths |
| `30_vector.c` | persistent vector trie |
| `40_hash_collections.c` | hashing, HAMT nodes and walkers shared by sets and maps |
| `41_hash_sets.c` | flat and hash sets |
| `42_hash_maps.c` | array and hash maps |
| `50_sorted_collections.c` | persistent LLRB maps and sets |
| `59_collection_metadata.c` | metadata wrappers sharing collection, symbol and list storage |
| `60_records_and_dispatch.c` | records, protocols and generic collection dispatch |
| `70_transients.c` | transient vectors and boxed transient maps/sets |
| `80_core_operations.c` | arithmetic, equality, predicates, names and mutable references |
| `81_long_bits.c` | 64-bit Long bit operations and the `long`, `int`, `unchecked-long` and `unchecked-int` coercions of clojure.lang.RT (`cljn_bits`, #890) |
| `82_math.c` | `java.lang.Math` statics over libm doubles with Java's NaN, infinity and -0.0 results (`cljn_math`, #996) |
| `83_sequence_operations.c` | sequence emptiness, first/rest, seq/count and byte/object-array views |
| `86_hasheq.c` | the JVM's `hash` (Clojure's hasheq with Murmur3) of scalars, the integer steps of collection hashes and `System/identityHashCode` (`cljn_hasheq`, #1074, #1078) |
| `89_double_text.c` | the `Double.toString` text of doubles that printing uses: shortest round-trip digits, at least two, and the JVM's plain or `E` layout (#619) |
| `90_print.c` | value rendering and string conversion; the `print-method` hook for records and host objects (#391) |
| `95_strings.c` | string search, replacement, ASCII case and trimming for `clojure.string` |
| `97_string_builder.c` | mutable `java.lang.StringBuilder` buffers with UTF-16 lengths |
| `98_host_objects.c` | instances of registered host classes: the Throwable family and `StackTraceElement`; UUID text generation and `UUID/fromString` parsing (`cljn_uuid_parse`) |
| `99_lazy_filter.c` | direct lazy sequence allocation and deferred filter cursors |
| `99_regex_syntax.c` | `java.util.regex.Pattern` subset (ADR-0022): program types and limits, escapes and classes, error classification |
| `99_regex_parse.c` | regex grammar: quotes, flags, groups, quantifiers and alternation into a parse tree |
| `99_regex_program.c` | Thompson construction of regex programs serialized as T_BYTES (`cljn_regex_compile`) |
| `99_regex_match.c` | priority NFA (Pike VM) matching with captures (`cljn_regex_find`, `cljn_regex_matches`) |
| `100_exceptions.c` | native throw, catch and finally |
| `102_stack_guard.c` | native stack limit, catchable `StackOverflowError` and the SIGSEGV fallback (`cljn_set_stack_overflow_hook`, `cljn_throw_stack_overflow`) |
| `105_class_hierarchy.c` | JVM class parents of native values and `isa?` over class names (`cljn_class_isa`, `cljn_class_code`) |
| `110_multimethods.c` | multimethod registration and invocation, and the `get-method` lookup (`cljn_multi_method`, #1002) |
| `120_test_introspection.c` | GC observations used only by tests |
| `150_http.c` | strict HTTP/1.x request parser and response serializer |
| `155_http_connections.c` | persistent connections of the HTTP provider: epoll set, connection table, request framing and FIFO queue (ADR-0025) |
| `160_server.c` | loopback HTTP provider: listener, accept and respond over persistent connections, stop signals |
| `170_process.c` | child processes of `clojure.java.shell/sh` (fork, exec, piped stdin/stdout/stderr) the process id and platform names (#993), and `System/exit` and `Thread/sleep` (`cljn_process_control`, #606) |

Fragments are not independent libraries and must not define duplicate runtime state.
[RUNTIME_MODULE_INVENTORY.md](../../../../specs/RUNTIME_MODULE_INVENTORY.md) maps each
fragment to the symbols it defines, the fragments it refers to and its platform
libraries; regenerate it with `make runtime-inventory` after adding, moving or
reconnecting a fragment, and `make runtime-inventory-check` reports a stale copy.
When adding or moving a module, update both `runtime_all.c` and the
`embed_runtime_modules!` invocation in `src/lib.rs`, preserving their common order.

Run the dedicated gates with:

```bash
make test-runtime
make test-runtime-sanitize
```

Run these commands from the repository root. The underlying
`scripts/test-runtime-c.sh` entry point remains available for low-level debugging.
