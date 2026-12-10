---
name: tidy-first
description: Classify a change as structural or behavioral and deliver a small behavior-preserving refactor (tidy) as its own branch and pull request before the behavior change it prepares.
---

# Tidy First

Read [AGENTS.md](../../../AGENTS.md) and the
[validation and delivery rule](../../rules/validation-and-delivery.md). The complete
policy, including branch and PR conventions and stop conditions, is in
[references/TIDY_FIRST.md](references/TIDY_FIRST.md).

## Workflow

1. **Classify the edit** before touching code:
   - **Tidy**: structure changes, observable behavior does not (a narrow rename, a
     helper extraction, removal of proven duplication, a move without semantic edits).
   - **Behavior**: an observable contract changes or a defect is fixed. Use the
     [compiler-tdd skill](../compiler-tdd/SKILL.md).
   - **Mixed**: split it before implementation. When unsure, treat it as behavior.
2. **Justify the tidy.** Name the concrete obstruction it removes for the next
   registered task. Do not tidy merely because nearby code could look cleaner. Stop if
   the tidy is larger than the behavior change, needs an abstraction with no current
   consumer, or leaves the owning subsystem.
3. **Branch.** Use an issue whose acceptance criteria describe the structural
   outcome, and branch from an up-to-date `pre-release` as
   `tidy/<issue-number>-<semantic-description>`.
4. **Record the baseline.** Run the focused characterization tests or structural check
   before editing. Runtime-adjacent tidies also run the sanitizer, compatibility, or
   Cormen A/B gate their boundary normally requires.
5. **Make only the structural change.** One objective per tidy. Typical targets are
   the function-size and modularization limits in the language code-quality rules.
6. **Compare.** Rerun the same commands and inspect the diff for accidental behavior
   changes. Update documentation and the `CHANGELOG.md` Unreleased entry as
   maintenance, not new capability. Run `make pre-commit` and `make pre-push`.
7. **Deliver and stop.** Open a separate PR titled `#<issue>: tidy <structural outcome>`
   explaining what it prepares, why behavior is unchanged, and which baseline and
   post-change commands ran. Start the behavior branch only after the tidy is merged.

## Stop conditions

Abort the tidy and open or update a behavior issue when a diagnostic, snapshot,
checksum, public API, ABI, GC behavior, fixture, or benchmark expectation must change,
or when the cleanup exposes a defect that needs a regression test. Never hide a
behavior change inside a tidy or use one to bypass the feature guard or TDD.
