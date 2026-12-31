# ADR-0036 — Records with one slot per declared field

- Status: **Accepted** (2026-12-29), with the delivery of #1177.
- Date: 2026-12-29
- Tracking: [#1177](https://github.com/EwertonDCSilv/clojure-compiler/issues/1177)
  under epic [#1157](https://github.com/EwertonDCSilv/clojure-compiler/issues/1157).

## Context

A record was a type name and a map: `typedef struct { Obj h; Value type_name;
Value map; } Record;` (`runtime/00_types.c`). `(->P a b)` allocated the map and
the record, and `(:x p)` searched the map through `cljn_get`. In the lisp-bench
`record` case (`--ir-pipeline integral`, candidate `b5503188`), `cljn_map_get`,
`cljn_get_keyword`, `cljn_make_record`, `cljn_map_alloc` and `cljn_map_init` took
about 40% of the CPU. Also, `dissoc` of a declared field threw
`ClassCastException`, where the JVM returns a plain map.

On the JVM, a `defrecord` class has one field per declared key and a separate
`__extmap` for the keys `assoc` adds. Its entries are the declared fields in
declaration order, then the extension map's entries.

## Decision

1. A record is
   `{ Obj h; Value type_name; Value map; Value keys; Value meta; int64_t n; Value vals[]; }`:
   - `keys` is the vector of the declared field keywords, a constant shared by
     every record of the type;
   - `vals[i]` is the value of field `keys[i]`;
   - `map` holds only the extension keys, `nil` when there are none;
   - `meta` holds the metadata.
2. Generated code builds a record with `cljn_record_alloc(type_name, keys)`, which
   allocates it with every field nil, and one `cljn_record_set_field(record, i, v)`
   per field. `cljn_record_set_field` does not allocate and writes through the
   barrier, so a collection between the two calls cannot lose a field.
3. `get`, `contains?`, `count`, keyword access and `=` read the slots without
   allocating. A keyword key is compared by identity with the field keywords, since
   keywords are interned. Any other key, and any key that is not a field, goes to
   the extension map.
4. `assoc` of a field copies the record and replaces the slot. `assoc` of another
   key copies the record with the key added to the extension map. `dissoc`:
   - of a field returns a plain map of the remaining entries, as on the JVM;
   - of an extension key returns the record without it;
   - of an absent key returns the record itself.
5. `seq`, `keys`, `vals` and `first` list the fields in declaration order, then the
   extension map's entries, as on the JVM. Printing does the same.
6. Records still hash to the shared composite hash, as before. Two records are `=`
   when they have the same type, equal fields and equal extension maps.
7. The keys vector, like every vector literal whose items are all fixnums,
   booleans, nil or keywords, is built once per site and kept in the constant
   cache. Both pipelines share that literal code.
8. `->Name` has one field per distinct name: a repeated field keeps its first
   position and the value of its last occurrence, as the field map did.
9. `cljn_make_record(type_name, map)` stays an exported runtime function for the
   C runtime tests: it builds a record without declared fields whose entries are
   all in `map`. Generated code no longer calls it, and it left `abi.tsv`.

## Consequences

- One allocation per record construction instead of two (record and map), and no
  map search for a declared field.
- `dissoc` of a declared field now follows the JVM.
- Code that reads the record layout must use the slots and the extension map.
  `cljn_record_map` returns a fresh map of every entry.
- `count` of a record counts the extension map through `count`, so it no longer
  assumes an array map.
- The printed class name is unchanged: native code prints `#P{...}`, where the JVM
  prints `#ns.P{...}`. That difference is independent of the layout.
