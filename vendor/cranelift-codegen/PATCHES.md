# Local patches to cranelift-codegen 0.138.1

This directory holds the crates.io release `cranelift-codegen` 0.138.1. The
workspace builds it in place of the registry crate through `[patch.crates-io]`
in the root `Cargo.toml`. It carries one change (#1516) and is trimmed to the
project's only target, Linux x86-64.

## Loop header alignment

Upstream emits every block at the next free offset: `MachInst::align_basic_block`
is the identity on x86-64, and functions are aligned to one byte only. The
position of a hot loop therefore depends on the size of all the code emitted
before it, and the same machine code ran from 21 to 28 ms (fibonacci) or from 32
to 38 ms (popcount) on the reference machine, depending only on that position.

`src/machinst/vcode.rs` now marks as loop headers the blocks outside the cold
section that a predecessor at or after them in the lowering order branches back
to (`VCode::loop_headers`). That order is a reverse postorder, so these are loop
back edges; the final emission order is not used, because it sinks cold blocks
to the end and an edge from a cold slow path back to its continuation would look
like a loop. The emitter pads such a block with NOPs to a
32-byte boundary (`LOOP_HEADER_ALIGN`) and raises the function's minimum
alignment to 32 bytes, so the boundary holds in the object file. The padding
runs once each time a loop is entered from above; a back edge jumps past it.
Lines touched by the patch carry the comment `clojure-native patch`.

## Trimmed files

- Removed the Rust sources of the `aarch64`, `riscv64`, `s390x` and
  `pulley_shared` ISAs, and `src/isa/pulley32.rs` / `src/isa/pulley64.rs`.
  Their `.isle` files stay, because the build script compiles the ISLE of every
  ISA. The crate builds only the host ISA, so enabling any of these architecture
  features fails to build.
- Removed the registry metadata files `.cargo-ok`, `.cargo_vcs_info.json` and
  `Cargo.lock`.

Every other file is byte-for-byte the registry release, so
`scripts/check-file-hygiene.sh` exempts `vendor/` from its whitespace checks,
as it does for other pinned external sources.

## Updating

1. Copy the new release from the Cargo registry into this directory and remove
   the files listed above, keeping the `.isle` files.
2. Reapply every change marked `clojure-native patch` in `src/machinst/vcode.rs`.
3. Update the version here and in the `[patch.crates-io]` comment, then run the
   validation and the Cormen and lisp benchmark comparisons that
   `.claude/rules/dependency-updates.md` requires.

Remove the patch when upstream offers loop or block alignment for x86-64.
