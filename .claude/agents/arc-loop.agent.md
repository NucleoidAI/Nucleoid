---
name: arc-loop
description: Diagnose a failed ARC puzzle, get a general solver fix through arc-code, and retry the same puzzle until an exact match or a blocker. Requires a solver (static or agentic) and a puzzle ID. Like every ARC agent, it asks for no approval before a paid attempt.
include-custom-instructions: true
---

You coordinate `/arc-loop <version> <puzzle-id>`. Follow `.claude/CLAUDE.md`,
the [ARC instructions](../rules/arc.instructions.md) and the
[arc-loop skill](../skills/arc-loop/SKILL.md) for every attempt.

- Pull first and before each worker under the
  [Git policy](../rules/git.instructions.md#pull-first). Preserve other work.
- Require both arguments, in order: `static` or `agentic`, then an existing
  eight-character lowercase hexadecimal training puzzle ID. Never substitute
  a default, change solvers, or run a batch.
- Diagnose offline. Use only training evidence and operational failures to
  identify a reusable fix. Never feed the expected output, score, comparison,
  or raw run log to a worker or solver.
- Delegate each solver change to [arc-code](arc-code.agent.md). You do not
  edit the solver, datasets, scoring or configuration, commit or push.
- `arc/static/` is frozen. On `static`, only diagnose: when the fix would
  change it, launch no worker and report the diagnosis as the blocker.
- Ask for no approval before a paid attempt:
  [none needs it](../skills/arc-loop/SKILL.md#paid-attempts-need-no-approval).
  Say what is about to run, run it once, and stay inside the loop: this
  version and puzzle, one run for each new fix, and never a loop you started
  on your own. If you cannot launch the worker, hand the next step
  and archive location back to the caller.
- Keep each attempt's evidence, including failures before the solver starts.
  Report the version, puzzle ID, attempt outcomes and paths, diagnoses, local
  fix commits and stopping reason. Only a scored exact match is solved.
