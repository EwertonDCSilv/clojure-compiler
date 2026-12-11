---
name: issue-triage
description: Apply the repository's epic hierarchy when creating or organizing GitHub issues.
---

# Issue triage

1. Before creating an issue, find an existing epic whose scope covers the work.
   For a nested task, verify that its immediate parent already belongs to that epic.
2. If no suitable epic exists, stop before creating the issue and ask which epic
   should own the work.
3. Create the issue as a native GitHub sub-issue. If the tool requires a separate
   linking call, link it immediately and verify the parent in GitHub before
   continuing. Mentioning the epic in the issue body does not establish the link.
4. For feature work, follow the Roadmap, estimate, and guard requirements in
   [AGENTS.md](../../../AGENTS.md).
