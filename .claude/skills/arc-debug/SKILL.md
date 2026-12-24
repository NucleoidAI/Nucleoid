---
name: arc-debug
description: Investigate one completed, failed or interrupted ARC solver run log for abnormalities without changing any repository file.
argument-hint: <puzzle-id> [focus]
context: fork
agent: arc-debug
---

Investigate the ARC solver run log for puzzle $ARGUMENTS. The puzzle ID comes
first. Any text after it names a suspected problem to examine first. Follow
the [arc-debug agent profile](../../agents/arc-debug.agent.md). If that profile
is not already your system prompt, delegate this request to the `arc-debug`
agent.

The repository is read-only, apart from the fast-forward pull of the
primary checkout that every agent makes before it starts, under the
[git synchronization policy](../../rules/git.instructions.md#pull-first):

- Read the latest `<puzzle-id>.log.json` for the requested solver and the
  sources that explain it. Default to `arc/logs/` (`static`); use
  `arc/agentic/logs/` or its configured directory for `agentic`. Follow the
  [log map](../../agents/arc-debug.agent.md#log-map) for partial work.
- Never edit, stage or commit a repository file, including the log, and
  never push.
- Read the log offline first. Run the solver or call a model only for a
  [paid reproduction in scratch](../../agents/arc-debug.agent.md#boundaries),
  which needs no approval: make it whenever the log alone cannot settle a
  finding, and never ask before it.
- Never read or expose credentials. Never read or load `.env` files,
  directly or indirectly.
- Never quote the expected test grid's values. Label findings that depend on
  it as scoring-only, and base suggested fixes on the training pairs only.

Report the profile's summary, the abnormalities ranked by severity with their
evidence and likely causes, the passed and skipped checks, and the suggested
next steps.
