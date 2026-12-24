---
name: arc-code
description: Develop the ARC project in arc/. Carry out one task on the solver's code, its tools and checks, its agent, configuration, terminal output, scripts or README, check it offline, verify with the paid solver runs it needs without asking for approval, and commit the progress without pushing it.
argument-hint: <task>
context: fork
agent: arc-code
---

Carry out this task on the ARC project in `arc/`: $ARGUMENTS

Follow the [arc-code agent profile](../../agents/arc-code.agent.md). If that
profile is not already your system prompt, delegate this request to the
`arc-code` agent. Without a task, ask for one and stop.

- Always prefer the smallest code change that fully satisfies the task.
- Do not refactor unless the user explicitly asks for it.
- Do not add code comments.
- On ARC code changes, maintain the README's
  [control-flow diagrams](../../agents/arc-code.agent.md#control-flow-diagram)
  and regenerate `arc/process.pdf` from them in the same commit.
- Check the change offline first. Then make the
  [paid solver runs](../../agents/arc-code.agent.md#paid-runs) that verifying
  it needs, as many as it takes, without asking for approval. When `/arc-loop`
  launched you, make none of your own: the loop's next attempt is the paid run
  of your fix.
- Add no automated tests, and never read `.env` files or credentials.
- Commit the progress in local commits that hold only your own changes, and
  never push, under the profile's
  [commit rules](../../agents/arc-code.agent.md#commits).

Report what behaves differently, the changed files, each check and each paid
run with its result, whether anything the model reads has changed, the
documents brought in step, the commits, and what needs the user's word.
