# Deterministic reader generation

This first slice (#765) implements a versioned syntax grammar and a generator
independent of both Clojure runtimes. Grammar v1 emits one readable form from a
fixed set of literals and symbols, plus lists, vectors, maps, and sets. Map keys
and set members use distinct keywords within each collection. A map entry has
exactly one key and one recursively generated value.

Generate a small corpus or replay an individual case from the repository root.

```bash
python3 tests/fuzzing/generate.py --seed 42 --cases 8
python3 tests/fuzzing/generate.py --seed 42 --case 3
python3 -m unittest discover -s tests/fuzzing
```

The generator emits JSON Lines. The seed initializes PCG32 and the case index
selects its stream, so replay uses the same bytes independent of generation
order. Each record carries the versions, limits, and source. A grammar or
generator change that affects replay needs a version change. The default bounds
are four levels of collection nesting, 64 AST nodes, and eight entries per
collection. Use `--max-depth`, `--max-nodes`, or `--max-collection-size`
to override them. Keys and values count toward the node budget separately.

The default remains grammar v1. Select v2 explicitly with
`--grammar-version 2`. Version 2 adds reader forms for quote, deref, var quote,
regex literals, and metadata-bearing vectors, plus numeric and escape variants.
Generated quote, deref, and var quote prefixes consume one AST node and one level of depth,
with one required child regardless of the collection-width limit.

```bash
python3 tests/fuzzing/generate.py --grammar-version 2 --seed 42 --cases 256
python3 tests/fuzzing/generate.py --grammar-version 2 --seed 42 --case 3
```

The grammars describe reader forms. Executable programs with contextual arity
and scope rules, subprocess runners, normalization, shrinking, and production
coverage are separate phases.
