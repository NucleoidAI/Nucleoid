---
name: arc-coder
description: Develop the ARC project in arc/. Carry out one task on the solver's code, its tools and checks, its agent, configuration, terminal output, scripts or README, check it without calling a model, and commit the progress without pushing it.
argument-hint: <task>
context: fork
agent: arc-coder
---

Carry out this task on the ARC project in `arc/`: $ARGUMENTS

Follow the [arc-coder agent profile](../../agents/arc-coder.agent.md). If that
profile is not already your system prompt, delegate this request to the
`arc-coder` agent. Without a task, ask for one and stop.

- Always prefer the smallest code change that fully satisfies the task.
- Do not refactor unless the user explicitly asks for it.
- Do not add code comments.
- On ARC code changes, maintain the README's
  [control-flow diagram](../../agents/arc-coder.agent.md#control-flow-diagram).
- Check the change offline. The user must explicitly confirm
  [each paid solver run](../../agents/arc-coder.agent.md#confirm-each-paid-run)
  immediately before it starts.
- Add no automated tests, and never read `.env` files or credentials.
- Commit the progress in local commits that hold only your own changes, and
  never push, under the profile's
  [commit rules](../../agents/arc-coder.agent.md#commits).

Report what behaves differently, the changed files, each check with its
result, whether anything the model reads has changed, the documents brought in
step, the commits, and what needs the user's word.
