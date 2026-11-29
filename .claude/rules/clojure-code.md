---
paths:
  - "src/**/*.clj"
  - "examples/**/*.clj"
  - "benchmarks/**/*.clj"
  - "scripts/**/*.clj"
---

# Clojure code quality

These rules are mandatory for every new or modified Clojure function, macro, and
namespace maintained by this project: compiled stdlib namespaces under
`src/stdlib/`, the bootstrap cores (`clojure-native-cli/src/core_compiled.clj`,
`clojure-interp/src/core.clj`), examples, benchmarks, and oracle scripts. They
complement [Documentation](documentation.md) and
[LANGUAGE_SCOPE](../../specs/LANGUAGE_SCOPE.md).

They do **not** apply to pinned external sources (Exercism references, Pedestal
upstream copies) or conformance `input.*` files, whose bytes are part of a contract.

## Function size and shape

- One function, one responsibility. A function whose docstring needs "and then"
  to describe consecutive phases is split into named steps.
- Target at most **20 lines** per `defn`/`defn-` body. A new function above
  **35 lines**, or an existing one that grows past that limit, requires an explicit
  justification in the PR description.
- Keep nesting at most **3 levels** of `let`/`if`/`cond`/`loop`/`fn`. Flatten with
  `cond`, `case`, `when-let`/`if-let`, threading macros (`->`, `->>`, `some->`),
  and extracted private functions.
- Keep `let` blocks short and meaningful: at most about **6 bindings**; extract a
  helper when intermediate values form a separate computation.
- Accept at most **4 positional parameters**. Use a map with destructuring for
  options or related data, and avoid boolean flag arguments that switch behavior.
- Prefer `reduce`, `map`/`filter`, and sequence functions over hand-written
  `loop`/`recur` when the native subset supports them; when `loop` is required for
  performance or subset reasons, keep its body small and comment the reason.

## Modularization

- Keep one domain per namespace (`cljn.http.request`, `cljn.pedestal.route`). Split a
  namespace that mixes concerns, and never create `util`, `common`, or `misc`
  namespaces.
- Target at most **400 lines** per namespace file; a new file above **600 lines**
  requires a recorded justification.
- Order each namespace top-down: header, `ns`, private validation helpers, then
  public API. Private helpers use `defn-` and stay close to their callers.
- Do not duplicate logic across the two bootstrap cores silently. When the same var
  must exist in both, keep the semantics aligned or document the difference.

## Purity and testability

- Keep data transformation pure. Isolate I/O, process interaction, dynamic
  bindings, and exceptions in thin edge functions that call pure helpers.
- Validate arguments at the public boundary and fail with the namespace's stable
  error shape (for example `{:kind :invalid-input}` in `cljn.io`). Do not scatter
  ad-hoc error maps.
- Avoid global mutable state (`def` of atoms, `alter-var-root`) unless the
  namespace's contract requires it, and document it with a `;; INVARIANT:` comment.
- Every new public behavior is covered by an executable conformance case or a
  native E2E test at the appropriate level (see [TDD and conformance](tdd-and-conformance.md)).
  Pure helpers make those cases small and isolated.

## Mandatory documentation

- Every namespace file begins with a `;;` header comment block, as in
  `src/stdlib/cljn/io.clj`, stating its responsibility, how it is loaded,
  its error contract, and its relation to the runtime primitives. Use an `ns`
  docstring only where the native reader and analyzer are verified to accept it.
- Every public `defn`, `defmacro`, `defmulti`, `defprotocol` (and its methods), and
  `defrecord` has a docstring placed where the native compiler accepts it. The
  docstring states:
  1. what the function returns, naming arguments in backticks;
  2. eagerness or laziness and short-circuit behavior;
  3. supported arities and argument types;
  4. failure behavior (thrown value or `ex-data` `:kind`);
  5. observable differences from Clojure/JVM, when any exist.
- Every `defn-` has a one-line docstring describing its role; longer helpers or
  helpers with non-obvious invariants document them fully.
- Never claim laziness, chunking, metadata preservation, numeric-tower behavior, or
  JVM exception identity unless the current implementation provides it.
- Use `;;` comments for non-obvious algorithms and data shapes (for example the
  `[:cljn-path "..."]` representation), not to restate code.
- `make docs-check` enforces docstrings for `core_compiled.clj`; the same standard is
  required elsewhere by review.

## Idioms and lints

- Code must pass `scripts/lint-clojure.sh` (clj-kondo, fail level `warning`). Do not
  add inline `#_:clj-kondo/ignore` or relax `.clj-kondo/config.edn` to pass a change.
- Use only forms supported by the native compiler and documented in
  [LANGUAGE_SCOPE](../../specs/LANGUAGE_SCOPE.md) and
  [STANDARD_LIBRARY_SCOPE](../../specs/STANDARD_LIBRARY_SCOPE.md).
- Name functions for their domain meaning; predicates end with `?`, side-effecting
  operations end with `!` when the namespace convention uses it, conversions use
  `a->b`.
- Use two-space indentation and the standard Clojure layout from `.editorconfig`;
  close parentheses on the last line of the form.

## Existing debt

Existing functions above these limits are grandfathered. A behavioral change must
not grow them in net lines; extract the touched responsibility in a preceding tidy
under [Tidy First](../skills/tidy-first/references/TIDY_FIRST.md) when it reduces risk. No automated
function-length gate exists yet; reviewers enforce these limits.

## Review checklist

- Each new or modified function has one responsibility, ≤ 35 lines, ≤ 3 nesting
  levels, and ≤ 4 positional parameters, or a recorded justification.
- Pure logic is separated from effects and is exercised by executable cases.
- Every public var has an accurate docstring covering result, eagerness, arities,
  failures, and JVM differences; every namespace has its header.
- clj-kondo is clean without new suppressions.
