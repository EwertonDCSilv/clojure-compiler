---
paths:
  - "**/Cargo.toml"
  - "Cargo.lock"
  - ".github/workflows/**"
  - ".github/dependabot.yml"
  - "scripts/**"
  - "benchmarks/**"
---

# Dependency and tool updates

- Inspect workspace/crate manifests, `Cargo.lock`, the declared Rust version, and
  the owning API before selecting a version. Check upstream release notes and
  compatibility constraints; a newer release is not by itself a security fix.
- Update one coherent dependency family at a time. Keep the related Cranelift
  crates compatible; inspect `cargo tree` before attributing changes to one crate.
- Use targeted Cargo updates and review the lockfile diff. Preserve registry
  checksums, tool download verification, and the project's existing version policy;
  do not copy Python or npm pinning rules into Cargo manifests.
- Run focused crate tests, `make pre-commit`, and `make pre-push`. Backend/runtime
  changes additionally need compatibility, GC/ABI checks, and the applicable
  Cormen comparison; follow the [performance rule](performance.md).
- Distinguish minimum-version compatibility from a successful build on the current
  compiler. Do not silently raise the declared Rust requirement.
- A GitHub Actions update must preserve triggers, permissions, gates, and artifact
  contracts. A pinned external corpus update must explicitly identify its revision
  and intentional checksum changes.
- Resolve regressions within scope or report the blocked upgrade. Do not use
  `--no-verify`, broad lint suppressions, weaker coverage, or fixture demotions to
  make an upgrade appear green. Do not perform unrelated bulk updates.
