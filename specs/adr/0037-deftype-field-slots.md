# ADR-0037 — deftype fields in the instance's slots

- Status: **Accepted** (2026-12-31), with the delivery of #1387.
- Date: 2026-12-31
- Tracking: [#1387](https://github.com/EwertonDCSilv/clojure-compiler/issues/1387)
  under epic [#1157](https://github.com/EwertonDCSilv/clojure-compiler/issues/1157).
  It complements [ADR-0036](0036-record-fixed-field-layout.md), which covers records.

## Context

A compiled `deftype` instance was a `T_HOST` object whose slot 0 held the vector
of its field values (`clojure-analyzer/src/deftypes.rs`). A method read field `i`
as `(nth (__cljn-host-object-slot this 0) i)`, and a mutable field was a
reference cell in that vector, read with `cljn_ref_get` and written with
`cljn_ref_put` (`clojure-analyzer/src/mutable_fields.rs`). In the profile of
rewrite-clj's `read-char`, the field read took about 11% and the cell about 10%.
A `T_HOST` object had exactly `HOST_SLOTS` (4) slots.

The bootstrap interpreter, which keeps its own type instances, also differed from
the JVM: a closure made in a method read a mutable field live instead of keeping
the value it saw, and a local that rebound the receiver's name, such as
`(catch Exception _ ...)` in a method whose receiver is `_`, changed the instance
the fields were read from.

## Decision

1. A `T_HOST` object has `HOST_SLOTS` slots or, when built by
   `cljn_host_object_new` from more items, one slot per item, up to
   `HOST_MAX_SLOTS` (1024). `HostObject.slots` is a flexible array; `h.hash`,
   unused by host objects, holds the slot count when it exceeds `HOST_SLOTS`,
   and `host_slot_count` reads it. The collector marks every slot, and
   `cljn_host_object_slot`/`cljn_host_object_set` check the index against it.
   The wider object has its own out-of-line constructor and marking step, so
   the constant-size path of every other host object is unchanged: a first
   version that shared them cost lisp-bench `ctak` 1.9% and `hmap` 0.9% more
   instructions.
2. Field `i` of a deftype is slot `i`. The constructor is
   `(__cljn-host-object 'class [v0 v1 ...])`, and a method reads an immutable
   field as `(__cljn-host-object-slot this i)`. `__cljn-deftype-field`, the
   hinted `(.-f x)` read, reads the slot too.
3. A mutable field has no cell. Its method binding holds the instance itself,
   marked `^{:cljn.internal/mutable-field i}` (or `mutable-long-field`): a read
   is `(__cljn-host-object-slot instance i)`, and `set!` is
   `(__cljn-host-object-set! instance i v)`, which writes through the barrier.
   A compiler thunk (a `try` body, `finally`) captures the instance, so it sees
   and makes later writes; a user closure captures the value at its creation,
   as on the JVM.
4. A `reify` (ADR of #1365) is a `deftype*`, so its methods vector and
   metadata are slots 0 and 1, and `with-meta` copies them as such.
5. The IR declares the slot read with `READS_STATE` and the slot write with
   `READS_STATE | WRITES_STATE`, neither with `MAY_ALLOCATE` nor
   `MAY_SAFEPOINT` (their `noalloc` row of `abi.tsv`): values need no root
   across them, and no pass moves a read across a write.
6. The interpreter binds a method's receiver to a hidden parameter
   (`__cljn_type_this`) and reads the fields from it; a `fn`, `fn*` or `letfn`
   in a method is wrapped in a `let` of the mutable fields no local shadows.

## Consequences

- One field read is one runtime call that does not allocate, instead of two; a
  mutable field read or write no longer goes through a cell. A deftype
  instance with mutable fields allocates one object, not one per mutable field.
- Fields of primitive type (`^long`, `^double`) stay boxed values in their
  slots. Unboxed field storage, which the issue allows when this ADR does, is
  not part of this decision.
- Field reads remain runtime calls; an inline load is possible later, since the
  receiver's class is known in its own methods.
- A closure that a macro builds in the interpreter, such as `lazy-seq`, still
  reads a mutable field live there.
