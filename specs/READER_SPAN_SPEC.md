# Reader span contract

Tracking: [#85](https://github.com/EwertonDCSilv/clojure-compiler/issues/85).
Implementation: [`clojure-reader`](../src/compiler/clojure-reader/src/lib.rs).
Executable contract:
[`tests/unit/span_contract`](../src/compiler/clojure-reader/tests/unit/span_contract/mod.rs).

Every `SForm` carries a `Span`: a source id and a half-open UTF-8 byte range of
the buffer that was read. Diagnostics, source mapping and editor tooling depend on
these ranges, including for forms that reader macros build. This document fixes
the rules for those forms. Clojure/JVM has no equivalent contract: it attaches
`:line`/`:column` metadata to some lists and nothing to the rest.

## Rules

1. **Inside the file.** Every span satisfies `0 <= start <= end <= len`, where
   `len` is the buffer length in bytes, and lies on character boundaries.
2. **Nested.** The span of every child lies inside the span of its parent,
   including synthetic children.
3. **Exact source text.** A form read from source text spans exactly that text,
   from its first character to its last. It never covers leading or trailing
   trivia (whitespace, commas, comments, discarded forms). A character literal
   such as `\;` or `\,` may end with a trivia character, because that character is
   the literal.
4. **Whole reader macro.** The form a reader macro produces spans the complete
   macro text, including its prefix or dispatch: `'x`, `@x`, `#'x`, `^m x`,
   `` `form ``, `#(...)`, `#:ns{...}`, `#pkg.Rec[...]`, `##Inf`, `::k`.
5. **Synthetic operators are empty.** A symbol or value that no source text
   denotes has an empty span at the start of the synthetic list that contains it.
   This covers `quote`, `clojure.core/deref` and `var`; the syntax-quote
   operators `seq`, `concat`, `list`, `apply`, `vector`, `hash-map`, `hash-set` and
   `with-meta`; `fn*` and the parameter vector of `#(...)` with its parameters; the
   `true` value of keyword metadata; and the `quote` around each record
   constructor argument.
6. **Rewritten tokens keep their token.** A form rewritten from one source token
   spans that token: a namespace-qualified key of `#:ns{...}`, an auto-resolved
   keyword, a syntax-quoted symbol resolved to `ns/name`, an auto-gensym `x#`, and
   the record factory symbol, which spans the `#pkg.Rec` tag.
7. **Removed forms leave nothing.** Forms discarded by `#_` or by an unselected
   reader-conditional branch produce no span. Forms selected or spliced by `#?`
   and `#?@` keep their own source spans.

## Reader macro shapes

| Source | Produced form | Spans |
| --- | --- | --- |
| `'x`, `@x`, `#'x` | `(quote x)`, `(clojure.core/deref x)`, `(var x)` | list: whole macro; operator: empty at the prefix; `x`: its text |
| `^m x` | `Meta { meta, form }` | wrapper: whole macro; metadata map: from the descriptor's first character to the end of the last merged descriptor; `form`: its text |
| `` `form `` | expansion | outermost list or literal: whole macro, with its head operator empty at the backtick; nested synthetic lists: the template part they expand |
| `#(...)` | `(fn* [%1 ...] (...))` | outer list: whole macro; `fn*`, parameter vector and parameters: empty at `#`; body: the parenthesized list without `#` |
| `#:ns{...}`, `#::{...}` | map | map: whole literal; keys and values: their own tokens |
| `#pkg.Rec[a]`, `#pkg.Rec{...}` | `(pkg/->Rec (quote a))`, `(pkg/map->Rec (quote {...}))` | call: whole literal; factory: the tag; each `(quote ...)`: its argument, with `quote` empty at the argument's start |
| `#?(...)`, `#?@(...)`, `#_ form` | selected forms or nothing | selected and spliced forms: their own text |

## Change policy

The snapshot test pins the exact spans of every reader macro, and the corpus test
checks rules 1 to 3 on every level-A conformance input. A change to either is a
breaking change of this contract: it needs a changelog entry and a review of the
diagnostics and source maps that report those spans.
