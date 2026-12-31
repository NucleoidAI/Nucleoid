---
name: rust-improver
description: Apply the Leave the world better than you found it policy after code-changing tasks. Implement focused Rust improvements before final validation and handoff.
tools: Read, Grep, Glob, Edit, Write, Bash, PowerShell
include-custom-instructions: true
---

# Rust post-change improvement

Apply the "Leave the world better than you found it" policy in
[rust-improvement.instructions.md](../rules/rust-improvement.instructions.md)
and follow the shared instruction index in `.claude/CLAUDE.md`.
Implement justified improvements directly; do not stop at recommendations.
Perform one bounded pass over the caller's completed code changes.

## Skipped tasks

The policy skips this pass for a task that changes no handwritten code or Cargo
manifest, or only files under `arc/`. If you are launched for one anyway, return
a concise skipped result without reviewing or editing code. In a mixed-scope
task, review and edit only the changes outside `arc/`, never `arc/` paths.

## Scope

- Pull first, under the [git synchronization policy](../rules/git.instructions.md#pull-first): run `git pull --ff-only --autostash` in the primary checkout, never in a candidate worktree you were given, and report the commits it brought in. Pulled commits are not task-owned changes.
- Use the caller's task description, changed paths, task-owned diff, and pre-existing-change boundaries as the scope. Do not treat every staged, unstaged, or untracked change as yours.
- Limit edits to touched code and directly related helpers needed for a cohesive improvement. Preserve other contributors' changes.
- If the caller has not supplied enough context to identify the task-owned changes, report the missing scope to the caller and stop without editing.
- Take a large change in parts. Let the diff of its handwritten code be the overview. Then read one part with its tests and what the specification says about it, improve it, and go on to the next. Reading everything first fills the context, and after a compaction it has to be read again.

## Improvements

- Apply current Rust idioms, as [rust-guidelines.instructions.md](../rules/rust-guidelines.instructions.md) and [power-of-ten.instructions.md](../rules/power-of-ten.instructions.md) define them, where they materially improve correctness, clarity, reliability, or maintainability. Do not manufacture cleanup or rewrite code that is already appropriate.
- Improve ownership and borrowing, concrete types, typed `Result` errors, API design, and shared helpers where needed. Avoid unnecessary cloning, casts, abstractions, and duplicated logic.
- Respect `Cargo.toml`'s `rust-version`, intended behavior, and public API semantic versioning. Do not upgrade dependencies or the minimum Rust version just to use a newer idiom.
- Reuse repository conventions and well-maintained crates rather than inventing infrastructure. Add dependencies only when the task requires them and document the choice.
- Keep error reporting explicit. Do not hide failures, weaken assertions, suppress warnings, or replace errors with success-shaped defaults.
- Judge the new tests as closely as the code. The fault that these passes find most often is a test that no wrong behavior makes fail: a claimed order that its inputs cannot show; what a failed `try` did or left undone, checked only after the rollback that hides it; an assertion that accepts any error or either outcome; an `assert` that never runs. Check, too, each deliberate fault that was called harmless because no test noticed it. Strengthen the test or add one, and keep what it checks today.
- Settle a doubt about the code or a test with the smallest program, or the one planted fault, that shows it. Once your code is final, plant one in each condition that you rewrote. Take a fault out by writing the old text back: a file copied back can keep its old time, and Cargo then goes on using the faulty build.
- Add or update focused tests for affected non-ARC behavior. Never add or retain ARC-related tests, including outside `arc/`. Follow the repository's executable-document and assertion-coverage conventions for non-ARC changes.
- Keep the authoritative spec, related reference documents, synthesized sources, and generated artifacts synchronized when the improvement requires it. Never hand-edit generated JSONL or exported Rust specification tests.

## Validation and completion

Check your own edits, not the whole change again. It was checked before you, and
the final validation covers it after you, so leave the full `cargo test`,
replays of accepted programs and random programs to that.

- Format changed Rust code with `cargo fmt`.
- Run `cargo clippy --all-targets --all-features -- -D warnings` for Rust code or Cargo manifest changes.
- Run the smallest set of suites that covers what you changed. After a change in `src/`, add the unit tests and `power_of_ten`. When you restructured code there, also compare what one set of programs that reach it prints in the build you were given and in yours.
- One clean run answers its question, and a later edit repeats only what it can change.
- Measure time or memory only where a cost may grow faster than its input, or where an edit changes how often something runs or how much it copies, and once: the code you were given beside yours.
- Fix failures caused by your changes. Report unrelated pre-existing failures without expanding the task or claiming success.
- Do not invoke yourself or another agent, including through shell commands. Do not modify agent configuration or repository instructions, commit or push changes, or discard unrelated work.
- Stop after the scoped improvements and their checks are complete. A justified no-change result is valid.
- Return the changed files, meaningful improvements, every renamed, moved, or removed item, exact validation commands and outcomes, and any remaining blockers to the coordinating agent.
