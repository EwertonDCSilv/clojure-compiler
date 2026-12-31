# Repository Instructions

These instructions apply to every AI-assisted change in this repository. Treat the
linked specifications as requirements, not optional background reading.

## Shared agent configuration

Codex reads this file directly. Claude imports it through `CLAUDE.md`; Cursor and
GitHub Copilot use their repository instruction adapters. Keep common policy here
and in the linked rules, rather than maintaining separate policies for each tool.

Before editing or reviewing, read the rules relevant to the affected paths and task:

| Task or paths | Rule |
| --- | --- |
| Compiler crates, stdlib, CLI, or module boundaries | [Project structure](.claude/rules/project-structure.md) |
| Behavior changes, tests, or conformance fixtures | [TDD and conformance](.claude/rules/tdd-and-conformance.md) |
| Codegen, runtime, rooting, exceptions, or native I/O | [Runtime safety](.claude/rules/runtime-safety.md) |
| Documentation, comments, Rust APIs, C ABI, or Clojure docstrings | [Documentation](.claude/rules/documentation.md) |
| Optimizations, generated code, or benchmark results | [Performance](.claude/rules/performance.md) |
| Cargo dependencies, tool versions, Actions, or pinned external sources | [Dependency updates](.claude/rules/dependency-updates.md) |
| Validation, commits, issues, or pull requests | [Validation and delivery](.claude/rules/validation-and-delivery.md) |
| Writing or reviewing any Rust source (`*.rs`) | [Rust code quality](.claude/rules/rust-code.md) |
| Writing or reviewing maintained Clojure source (`*.clj`) | [Clojure code quality](.claude/rules/clojure-code.md) |
| Writing or reviewing the C runtime, C harnesses, or fuzzers | [C runtime code quality](.claude/rules/c-code.md) |

The three language code-quality rules are mandatory for every new or modified
function in their language, in addition to the task rules above. They set limits
on function size, nesting, and parameters; require modular, testable structure;
and require docstrings or contract comments on public and non-trivial items.

Reusable skills live in `.claude/skills/`; long-form workflow policies they apply
live in each skill's `references/` directory. `.agents/skills/` contains relative
symlinks to the same skill directories for Codex discovery. Cursor and Copilot can
also discover these repository skill locations. Read the applicable `SKILL.md`
before following its workflow; skill discovery does not replace mandatory rules.

| Skill | Use when |
| --- | --- |
| [compiler-tdd](.claude/skills/compiler-tdd/SKILL.md) | Implementing or fixing compiler, runtime, CLI, or stdlib behavior |
| [runtime-gc-safety](.claude/skills/runtime-gc-safety/SKILL.md) | Changing roots, allocation, ABI, unwinding, or native resource ownership |
| [compiler-documentation](.claude/skills/compiler-documentation/SKILL.md) | Writing or reviewing technical contracts and docstrings |
| [compiler-performance](.claude/skills/compiler-performance/SKILL.md) | Evaluating optimizations or generated-code performance |
| [dependency-updates](.claude/skills/dependency-updates/SKILL.md) | Updating dependencies, toolchain pins, or external corpus versions |
| [issue-triage](.claude/skills/issue-triage/SKILL.md) | Creating or organizing GitHub issues |
| [tidy-first](.claude/skills/tidy-first/SKILL.md) | Classifying a change and delivering a behavior-preserving refactor first |
| [compat-analysis](.claude/skills/compat-analysis/SKILL.md) | Measuring what blocks an external library or test suite under clojure-native |

## General working rules

- Inspect the owning code, callers, tests, and applicable specification before
  choosing a solution. Keep the smallest complete change and reuse existing code.
- Preserve unrelated tracked and untracked work. Do not reset, clean, or rewrite
  another contributor's changes to simplify the task.
- Keep compiler semantics in the owning pipeline layer. Do not introduce
  application-specific shortcuts into the reader, analyzer, or codegen.
- Treat code and executable fixtures as evidence; issue state, README counts, and
  accepted ADRs alone do not prove that a capability is implemented.
- Communicate in the user's language. Report the result, actual checks, remaining
  limitations, and any baseline failure without claiming unexecuted validation.
- Continue work within the authorized scope. Ask for missing information only when it
  affects a necessary decision; do not request the same authorization repeatedly.
- Keep configuration repository-local. Do not change global agent settings, models,
  credentials, or permission policies as part of routine project work.

## Book references

Use the following books as technical references for implementation and review.
Before choosing a non-trivial compiler algorithm or explaining generated machine
code, consult the relevant sections when the local PDF is available. Read only the
material needed for the task, rather than loading complete books into context.

| Reference | Local PDF | Apply to |
| --- | --- | --- |
| *Engineering a Compiler*, Keith D. Cooper and Linda Torczon, second edition | [PDF](<books/Engineering a Compiler.pdf>) | Frontend design, intermediate representations, control/data-flow analysis, instruction selection, scheduling, and register allocation |
| *Writing a C Compiler*, Nora Sandler (2024) | [PDF](<books/Sandler Nora - Writing a C Compiler - 2024.pdf>) | Incremental compiler construction, parsing, semantic analysis, lowering, function calls, and optimization |
| *Modern X86 Assembly Language Programming*, Kusswurm | [PDF](books/Modern-X86-Assembly-Language-Programming_-32-bit-64-bit-SSE-and-AVX-Kusswurm-2014_compressed.pdf) | x86/x86-64 instructions, addressing, registers, SIMD, and assembly-level performance investigation |
| *Computer Architecture: A Quantitative Approach*, Hennessy and Patterson, 5th edition | [PDF](<books/Computer Architecture A Quantitative Approach (5th edition).pdf>) | Processor design, memory hierarchy, parallelism, and performance modeling |
| *SBCL User Manual*, Andrew W. Appel et al. | [PDF](<books/SBCL User Manual.pdf>) | SBCL-specific implementation details, compiler behavior, and runtime system |

- Cite the title and consulted chapter or section when a book informs a design,
  review finding, or technical explanation. Include page numbers only after checking
  the local edition; do not invent citations or claim unread material was consulted.
- Adapt the principles to Clojure semantics, Cranelift, the host ABI, and this
  runtime's GC model. Do not copy C semantics, platform-specific calling conventions,
  or historical processor performance assumptions without verification.
- Books supplement the repository specifications and ADRs. They do not override
  project contracts, active fixtures, TDD, or measured correctness/performance gates.
- `books/` is a local, Git-ignored library. If a PDF is absent, disclose that limit
  when relevant and proceed using the available project references; do not download,
  redistribute, or add the PDFs to version control as part of a coding task.

## Required references

Before editing code, tests, fixtures, or technical documentation, read:

- `.claude/skills/compiler-documentation/references/DOCUMENTATION_STYLE.md` for
  documentation language, structure, contracts, and the `INVARIANT:`, `SAFETY:`,
  `ABI:`, and `GC:` markers;
- `.claude/skills/compiler-tdd/references/TDD_WORKFLOW.md` for the required
  Red–Green–Refactor development cycle;
- `specs/TESTING_STRATEGY.md` and the relevant subsystem spec or ADR;
- `CONTRIBUTING.md` for local hooks, linters, and validation commands.

If implementation and a document disagree, verify the executable behavior. Correct
stale documentation in the same change, but do not silently claim planned behavior as
implemented.

## Issue hierarchy

Before creating any GitHub issue, identify its owning epic and follow the
[issue-triage skill](.claude/skills/issue-triage/SKILL.md). Every new issue must
be a native GitHub sub-issue within the hierarchy of an existing epic.

## Feature delivery workflow

This workflow is mandatory for every new feature implemented by an AI assistant,
regardless of the model, tool, or editor integration:

1. Before implementation starts, the feature must have an open issue in
   `EwertonDCSilv/clojure-compiler` and that issue must be an item in the public
   [`clojure-compiler Roadmap`](https://github.com/users/EwertonDCSilv/projects/2).
   If either record is missing, stop feature implementation and register it first.
2. Before creating an implementation branch or editing repository files, run
   `make agent-feature-guard ISSUE=<issue-number>`. The Roadmap item must have a
   numeric `Story points` estimate of at most 8. Missing estimates and values above 8
   block implementation.
3. Never implement an epic, roll-up, or issue above 8 story points directly. Stop and
   refine its scope first, preferably by creating independent sub-issues with their own
   acceptance criteria, Roadmap items, and estimates of at most 8 points. Implement
   those task issues on their own branches.
4. Create the implementation branch from an up-to-date `pre-release` using exactly
   `feature/<issue-number>-<semantic-description>`. Use a lowercase, hyphenated
   description of the behavior, for example `feature/8-pedestal-syntax-support`.
5. Keep the feature scope aligned with its issue. Update the issue and project item
   before materially widening the implementation.
6. Commit and push the implementation only on that feature branch. Never implement a
   new feature directly on `pre-release` or `master`.
7. After the required gates pass, open a pull request from the feature branch to
   `pre-release`. The pull request must reference the issue and preserve its project
   tracking.
8. Merge feature work into `pre-release` only through that pull request. Do not bypass
   review history with a direct feature push to `pre-release` or `master`.

## Pull request base branch

Every pull request targets `pre-release`, including feature, tidy, fix, documentation,
maintenance, and dependency-update pull requests. `master` receives work only through
a promotion pull request from `pre-release` to `master`. GitHub closes issues from
`Closes #<issue>` only when the commit reaches the default branch (`master`), so the
issue closes when its work is promoted, not when the pull request merges into
`pre-release`.

## AI pull requests

AI agents open feature pull requests as drafts unless the user explicitly requests a
ready-for-review PR. Use `.github/PULL_REQUEST_TEMPLATE.md` without removing its issue,
scope, validation, or TDD sections. The PR must close the linked issue, name the exact
validation commands that actually ran, and disclose any TDD exception or baseline
failure. Do not claim unexecuted checks as passing.

Match the established AI PR convention when publishing a scoped delivery:

- title: `#<issue>: <behavior> (<measurable result>)`, for example
  `#125: cljn.io byte-streams (19 casos ativos)`; omit the parenthesized result only
  when no truthful concise metric exists;
- body: begin with the delivery slice and parent issue when applicable, then use
  `## Runtime`/`## Funções` when relevant and a `## Resultado` section with exact
  fixture, validation, sanitizer, and benchmark evidence; end with `Closes #<issue>`;
- labels: do not add, remove, or invent GitHub labels unless the user explicitly asks.
  The established Claude PRs use issue references and body tags, not PR labels.

Bug fixes, documentation, maintenance, release, and investigation branches may use
their established workflow. Work that adds user-visible or compiler/runtime capability
is a feature and must follow the workflow above.

## Tidy First

Before editing, classify the change as structural (`tidy`) or behavioral. Follow the
[tidy-first skill](.claude/skills/tidy-first/SKILL.md) and its
[policy](.claude/skills/tidy-first/references/TIDY_FIRST.md) whenever a small
preparatory refactor would reduce the risk or review cost of a following task.

AI agents must:

- keep a tidy behavior-preserving, limited to one structural objective, and useful
  independently of the following change;
- use `tidy/<issue-number>-<semantic-description>` for a tracked tidy and open a
  separate PR targeting `pre-release`;
- record the same focused characterization or structural check before and after the
  edit;
- merge the tidy before branching the behavior change from refreshed `pre-release`;
- stop and reclassify the work as behavioral if diagnostics, APIs, ABI, GC behavior,
  fixtures, snapshots, checksums, benchmark expectations, or user-visible semantics
  must change.

Do not mix tidy and behavior changes in one branch, commit, or PR. Do not use a tidy to
bypass the feature guard, TDD, issue scope, changelog, or validation requirements.

## Documentation requirements

- Every change intended for commit must update the appropriate section under
  [`CHANGELOG.md`](CHANGELOG.md) `Unreleased`. Keep entries user- and
  contributor-relevant, group them as Added, Changed, Deprecated, Removed, Fixed,
  Security, or Performance, and move them to a dated version section when releasing.
  A change whose sole purpose is changelog or release bookkeeping is exempt from
  adding a second self-referential entry.
- Write technical documentation, docstrings, and source comments in concise English.
  Keep compiler diagnostics, CLI messages, and user-visible snapshots in Portuguese.
- Write the project's GitHub wiki in English, as technical documentation. Quote
  Portuguese diagnostics and CLI output verbatim. Issues and pull requests may stay
  in Portuguese.
- Follow `.claude/skills/compiler-documentation/references/DOCUMENTATION_STYLE.md` whenever adding or changing a crate, module,
  public API, internal invariant, native ABI function, or compiled-core function.
- Document current behavior only. Mark future behavior as **Planned** and link its spec
  or ADR.
- Keep documentation synchronized with the contract changed by the code. Do not mix
  unrelated documentation cleanup into a functional change.
- Rust crates/modules require `//!`; public items, fields, and variants require `///`.
  Add `Errors`, `Panics`, `Safety`, and executable `Examples` only when applicable.
- C runtime fragments require subsystem headers and immediate contract comments for
  exported `cljn_*` functions. State allocation, rooting, ownership, failure behavior,
  ABI constraints, and meaningful complexity.
- Clojure `defn` forms in compiled core require docstrings covering semantics,
  eagerness/laziness, limits, and relevant JVM differences.
- Never edit generated `target/doc` output or reformat byte-exact fixtures and pinned
  external sources.

## Test-driven development

Behavior-changing work must follow `.claude/skills/compiler-tdd/references/TDD_WORKFLOW.md`:

1. **Red:** add the smallest test that expresses the missing behavior or reproduces
   the bug. Run it and confirm it fails for the intended reason.
2. **Green:** implement only enough production code to make that test pass.
3. **Refactor:** improve the code and documentation while keeping the focused and
   neighboring tests green.
4. **Integrate:** add or update the appropriate end-to-end or conformance contract,
   then run the broader gates required by the affected subsystem.

Do not weaken assertions, delete regression tests, bless snapshots, change fixture
checksums, or convert `active` cases to `xfail` merely to obtain a green run. An
unexpected conformance pass must be investigated and promoted when it represents
implemented behavior.

Documentation-only, test-infrastructure, and behavior-preserving refactors do not need
an artificial failing test. They do require the closest structural check,
characterization test, or lint gate before and after the change.

## Validation

- During development, run the narrowest relevant test (`cargo test -p <crate>` or the
  specific integration/conformance case).
- Before commit, run `make pre-commit`.
- Before handoff or push, run `make pre-push`.
- Run `make test-runtime-sanitize` for GC, allocation, pointer, exception, ABI, or I/O
  runtime changes.
- Run `make compatibility` for reader, analyzer, language semantics, compiled core, or
  fixture-status changes.
- Run `make docs-check` for documentation and public-contract changes.
- Never claim a gate passed unless it was executed. Report baseline failures and keep
  unrelated working-tree changes out of the patch.

## Code Review Rules

- Flag behavior changes that lack evidence of a failing-first regression or feature
  test, unless the TDD exception is explicitly justified.
- Flag documentation that violates `.claude/skills/compiler-documentation/references/DOCUMENTATION_STYLE.md`, describes planned
  behavior as implemented, or omits a changed public/ABI/GC contract.
- Flag a commit that changes the repository without updating the `Unreleased`
  changelog, except for changelog-only or release-bookkeeping commits.
- Flag weakened tests, unexplained snapshot/checksum changes, hidden conformance
  regressions, unrooted live `Value` objects, and Rust/C ABI mismatches.
- Flag new or modified functions that exceed the size, nesting, or parameter limits
  of the applicable language code-quality rule without a recorded justification,
  grandfathered functions that grow in net lines, logic that cannot be unit-tested
  without widening visibility or the ABI, and public or non-trivial items without
  the required docstring or contract comment.
