---
name: dependency-updates
description: Update or audit Cargo dependencies, related Cranelift crates, pinned tool versions, GitHub Actions, or external corpus revisions while preserving compatibility and validation gates.
---

# Dependency updates

Read [AGENTS.md](../../../AGENTS.md) and the
[dependency-update rule](../../../.claude/rules/dependency-updates.md).

Identify the requested dependency family, current constraint/resolution, upstream
compatibility requirements, and affected callers before updating. Review the
targeted manifest/lockfile or pin diff and run the owning tests and required gates.
For backend changes, include the native correctness and Cormen evidence.

Keep unrelated upgrades out of the patch. Report blocked target versions and
baseline failures explicitly; preserve checksums, hooks, and coverage thresholds.
