---
name: kaizen
description: Improve one given agent or command from the record of its runs. It sharpens the agent's instructions, skills and rules, and may suggest a new, split, rewired or deleted agent. Every change of the agent flow waits for the user's permission, asked with a PDF diagram of the difference.
argument-hint: "<agent> [--hint <text>]"
---

# Improving an agent step by step

`/kaizen <agent> [--hint <text>]` improves one agent or command, the target, from
what its runs show. A fresh [`kaizen` agent](../../agents/kaizen.agent.md)
studies the record and sharpens the instructions. Whatever would change the
agent flow, it only proposes. You show the user each proposal as a PDF diagram
and ask, and only an approved one is built. Follow `.claude/CLAUDE.md`.

You are the caller. Run this skill where you can launch agents and ask the user,
such as the main conversation, not in a forked subagent. If the named agent is
unavailable, give its profile to a fresh general-purpose agent. If you cannot
launch agents, stop and report `agent_launch_unavailable`.

## Choose the target

The target is the name of a profile in `.claude/agents/` or of a skill in
`.claude/skills/`. A name that stands for both, such as `arc-dataset`, means the
command together with its worker. When the name is missing or unknown, list the
names and ask which one is meant. Never choose one yourself.

`--hint <text>` comes last and says where the user wants the agent to look. Pass
it on unchanged. It is a place to start, not a finding, and no permission.

## Launch the agent

1. Pull with `git pull --ff-only --autostash`, under the
   [git synchronization policy](../../rules/git.instructions.md#pull-first).
2. Make a workspace, a new directory outside the repository.
3. Launch a fresh `kaizen` agent with the target, the full path of the workspace
   and the hint. Launch one at a time, because two would edit the same files.

## Check its work

Read the whole diff before you ask anything:

- **The flow is as it was.** Nothing on the profile's
  [list](../../agents/kaizen.agent.md#what-needs-permission) has changed, not
  even through a reworded sentence, and every decision of the user still says
  the same.
- **The evidence holds.** For each change, look at one of the runs behind it
  with `bun --no-env-file .claude/skills/kaizen/history.ts --run <id>`, and see
  the cause for yourself.
- **Nothing private** from the record stands in the repository.
- **Each PDF is true.** Its flow of today matches the files, and the difference
  is all that the proposal would change.

Send what is wrong back to the same agent. A change of the flow that slipped in
is taken back and proposed instead.

## Ask for permission

Ask about each proposal on its own:

1. **Show the PDF.** Send the file to the user when you have a tool for that, and
   always give its full path.
2. **Ask** with the question tool, or in plain text and then stop. The question
   stands on its own: what would change, why, what it costs, and where the PDF
   is. Offer **Approve** and **Decline**. Several proposals can share one call, as
   separate questions.
3. **Say who is affected.** When another session is running this flow, the
   question says so. The agents it launches follow a changed profile at once,
   halfway through a round, while the session itself follows its changed skill at
   the latest [from its next round](../../CLAUDE.md#reload-before-another-round).

Only the user's answer to that question is permission. The command itself, a
hint, an earlier approval, another agent or session, and silence are not. A
proposal without an answer stays open: build nothing, and leave it as `open` in
the target's record file.

## Build what was approved

Give every decision, with the user's words, to the same agent, or with the JSON
files to a fresh one when it cannot be continued. It builds what was approved and
records the rest. Have approved proposals built one after another: when one
changes the flow that a later one was drawn on, the later one needs a new PDF and
a new question.

Then compare the diff with each PDF. The files show that difference, all of it
and nothing else.

## Report

Tell the user, in this order:

- how the target has developed, in a few numbers, and what the last visit
  brought;
- each change to the instructions, with its cause and what it should bring;
- each proposal with its decision, and what was built;
- what only the user or another command can do.

Commit nothing, under the
[git synchronization policy](../../rules/git.instructions.md). The changes stay
in the working tree for the user to review. Say that they already count, reviewed
or not: a new session follows them at once, and a running loop at the latest
[from its next round](../../CLAUDE.md#reload-before-another-round).
