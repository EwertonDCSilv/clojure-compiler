---
paths:
  - "**"
---

# Validation and delivery

Follow [AGENTS.md](../../AGENTS.md), [CONTRIBUTING](../../CONTRIBUTING.md), and
[Tidy First](../skills/tidy-first/references/TIDY_FIRST.md). The Makefile and versioned configurations
define the executable gates.

- Classify work before editing. New compiler/runtime capability follows the issue,
  Roadmap, story-point guard, feature branch, and draft-PR workflow in `AGENTS.md`.
  Documentation and agent configuration are maintenance when they do not add
  compiler/runtime capability. A tidy remains a separate structural delivery.
- During development, run the narrowest relevant test or structural check. Run
  `make pre-commit` before commit and `make pre-push` before handoff or push.
- Add `make docs-check` for documentation/contracts, `make compatibility` for
  language/core/fixture changes, and `make reader-syntax-coverage` for reader work.
  Runtime and optimization work also follow their linked safety/performance rules.
- Coverage uses `make coverage`, the versioned per-crate/module ratchet, and 90%
  coverage of changed executable Rust lines. Do not lower thresholds or reset
  baselines merely to make a gate pass.
- Preserve hooks and lint settings. Report environmental restrictions and existing
  failures separately from failures introduced by the patch; never claim skipped
  commands passed.
- Update the changelog and inspect the final diff for unrelated work. For an
  authorized PR, use the repository template and actual TDD/validation evidence;
  preserve issue tracking and do not modify labels unless requested.
- Use short, specific commit subjects describing one coherent result. Keep
  structural changes, behavior changes, and unrelated ADRs independently reviewable.
