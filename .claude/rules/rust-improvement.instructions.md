---
applyTo: "**"
---

# Leave the world better than you found it

When adding a feature, review the code you touch and apply current Rust best practices, as [rust-guidelines.instructions.md](rust-guidelines.instructions.md) and [power-of-ten.instructions.md](power-of-ten.instructions.md) define them, where needed. Adopt improved idioms and methods incrementally, including ownership and borrowing, concrete types, typed errors, and maintainable APIs, so the codebase improves continuously.

Keep improvements focused on touched code and directly related helpers, proportional to the feature. Preserve intended behavior, respect public API semantic versioning, and cover affected non-ARC behavior with appropriate tests. For ARC-related changes, follow the no-tests policy in [arc.instructions.md](arc.instructions.md). Avoid unrelated rewrites, and follow the existing `cargo fmt` and warning-denied `cargo clippy` conventions.

## Required post-change agent

For code-changing tasks not covered by the skip rules below, the coordinating agent must delegate one synchronous pass to `rust-improver` before final validation and handoff. This applies to features, bug fixes, and refactors.

Skip documentation-, generated-data-, and agent-configuration-only tasks when no handwritten code or Cargo manifest has changed.

Never trigger `rust-improver` for changes under `arc/`, including handwritten
ARC code changes. When every task-owned changed path is under `arc/`, skip the
pass entirely. In a mixed-scope task, run the pass only for the changes outside
`arc/`, and leave `arc/` paths out of the changed paths and diff you provide.
Determine this from the task-owned diff, not unrelated pre-existing worktree
changes. This exception skips only the improvement agent, not applicable
formatting, type checking, linting, or other validation.

Use the `rust-improver` profile at `.claude/agents/rust-improver.agent.md`, which Claude Code and Copilot both load as a custom agent.

Provide the requested behavior, changed paths, task-owned diff, boundaries of pre-existing changes, and validation already performed, with each deliberate fault that no test noticed. Ask for no check beyond those in its profile: it checks its own edits, and the final validation that follows covers the whole change. The agent must apply justified Rust improvements directly, not merely suggest them. Await its completion, inspect its changes, and ensure final validation covers the resulting code before handing the task back.

Only the coordinating agent invokes this pass. Delegated workers, including `rust-improver`, must not invoke it or trigger another improvement pass because of their own edits. Run it once per code-changing task, not once per edit. If the profile is unavailable or the pass is blocked, report that explicitly rather than silently skipping it.
