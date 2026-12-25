# compat_analysis

Static and differential compatibility analysis of a Clojure code base against
`clojure-native`. The tool finds what stops a library or test suite from
compiling and running natively. It masks each failure and continues, so one
run reports every blocker, not just the first. It uses the Python 3.9+
standard library only. The entry point is `scripts/compat-analysis.py`. The
workflow that uses it is the
[compat-analysis skill](../../.claude/skills/compat-analysis/SKILL.md).

```sh
python3 scripts/compat-analysis.py --config target.json --out DIR \
    [--stages scan,catalog,mask,run,diff] [--no-jvm] [--only NAME,...]
```

The configuration format is documented in the `cli.py` module docstring. The
output directory receives `report.md`, `report.json`, `work/` (overlays,
probes, mains and logs) and `cache/` (probe results).

## Stages

| Stage | Module | What it does | Needs |
| --- | --- | --- | --- |
| `scan` | `reader`, `project`, `scan`, `lint` | Reads every namespace in the entries' require closure with source positions. Resolves each symbol against lexical scope, the `ns` form and the clojure.core inventory. Records one `Ref` per capability use in run-time, macro-time, emitted or macro-helper context. Runs the structural rules. | nothing |
| `catalog` | `catalog` | Turns every distinct capability into a one-line probe and builds the probes in batches. A failing line is removed and the batch is rebuilt until it compiles. Each capability is classified as `supported`, `unsupported`, `lead` (low confidence) or `inconclusive`. | compiler |
| `mask` | `mask` | Builds each entry over an overlay of the source roots. Each failing top-level form becomes a stub that keeps its name and line count (level 1), or `nil` (level 2). A `do` or a `(do ~@body)` wrapper is unwrapped. Requires of missing namespaces are removed. Every call site of a macro whose expansion failed is masked at once. Repeats until the entry builds or nothing is left to mask. | compiler |
| `run` | `runner` | Runs the masked build. Test namespaces use the compiler's own `clojure.test` (#1065), one test at a time, and restart after a crash. The same tests then run on the JVM with the real `clojure.test`. The tool compares the results per test, or compares program output after normalising function and object identities. | compiler, JVM |
| `diff` | `differential` | Calls every core function the code base uses on a fixed pool of representative values, on both sides. Each divergence is classified as `wrong-value`, `native-throws`, `jvm-throws`, `native-abort`, `native-rejects` or `print-order`. | compiler, JVM |

The configuration key `engine` selects the native side of `mask` and `run`.
`aot`, the default, builds the target as described above. `bootstrap` (#1203)
skips the masked build. It runs the unmasked entry on the build-time
interpreter (`clojure-native run --source-path ...`) and compares it with the
JVM in the same way. Run the configuration once per engine to measure
Bootstrap/AOT parity on a library.

`report` renders every stage. Known issue numbers come from
`data/known-issues.json`. Each entry maps a diagnostic regex or rule name to a
GitHub issue.

## Structural rules

| Rule | Detects |
| --- | --- |
| `protocol-subclass-dispatch` | Code that constructs a JDK class, such as `BufferedReader`, while a protocol is extended only to a superclass, such as `java.io.Reader`. The emulated `StringReader`, `PushbackReader` and `LineNumberingPushbackReader` already dispatch through their superclasses (#1056). |

## Limits

- Resolution is lexical and approximate. Macros of other libraries are not
  expanded, so symbols they bind can show up as unresolved. Check unresolved
  entries before you report them.
- A probe tests a capability in isolation. `supported` means the probe line
  compiled. It does not mean the capability behaves like the JVM; the `diff`
  stage covers behaviour.
- `lead` entries, mostly instance methods without a type hint, need manual
  confirmation.
- A masked failure hides the code behind it. When both sides fail on
  `cljcompat: masked`, the run is blocked by the masks, not by a divergence.

## Regenerating data

`data/clojure-core.tsv` is the clojure.core inventory: public vars and special
forms, each with its kind and dynamic flag. To regenerate it with the target
Clojure version:

```sh
java -cp clojure-1.12.5.jar:spec.alpha.jar:core.specs.alpha.jar clojure.main \
  scripts/compat_analysis/data/export-core-vars.clj \
  > scripts/compat_analysis/data/clojure-core.tsv
```

After an issue is opened or closed, edit `data/known-issues.json` by hand.

## Tests

`make test-compat-analysis` runs `tests/scripts/compat_analysis.py`. These are
offline unit contracts for the reader, the namespace model, the scanner, the
rules, the probes, the mask stubs, diagnostic parsing and divergence
classification.
