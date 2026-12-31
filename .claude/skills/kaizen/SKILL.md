---
name: kaizen
description: Improve one given agent or command, or all of them in turn, each from the record of its runs. It sharpens the agent's instructions, skills and rules, and may suggest a new, split, rewired or deleted agent. Every change of the agent flow waits for the user's permission, asked with a PDF diagram of the difference.
argument-hint: "<agent> | all [--hint <text>]"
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
command together with its worker. The word `all` means every target,
[one after another](#visit-all-of-them). When the name is missing or unknown, list
the names and ask which one is meant. Never choose one yourself.

`--hint <text>` comes last and says where the user wants the agent to look. Pass
it on unchanged. It is a place to start, not a finding, and no permission.

## Launch the agent

1. Pull with `git pull --ff-only --autostash`, under the
   [git synchronization policy](../../rules/git.instructions.md#pull-first).
2. Make a workspace, a new directory outside the repository, and beside it, for
   your own check, a copy of the files that the agent
   [may change](../../agents/kaizen.agent.md#improve-the-instructions).
3. Launch a fresh `kaizen` agent with the target, the full path of the workspace
   and the hint. Launch one at a time, because two would edit the same files.

## Check its work

Compare the files with your copy, because `git diff` also shows the changes that
were there before. Read the whole difference before you ask anything:

- **The flow is as it was.** Nothing on the profile's
  [list](../../agents/kaizen.agent.md#what-needs-permission) has changed, not
  even through a reworded sentence, and every decision of the user still says
  the same.
- **The evidence holds.** For each change, look at one of the runs behind it
  with `bun --no-env-file .claude/skills/kaizen/history.ts --run <id>`, and see
  the cause for yourself. Count again the numbers that carry a change, and look
  up in the source what a new passage says about code.
- **No passage reaches too far.** Where one lists, limits or forbids something,
  look for a rule, a past decision or a case that it leaves out. A second reader
  sees that best.
- **Nothing is lost.** Each demand of the old text stands in the new one, or the
  report says why it went.
- **Nothing private** from the record stands in the repository, and nothing about
  how the user behaves.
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

## Visit all of them

With `all`, visit one target after another. The sections above hold for each
visit, the hint included, but ask, build and report only once, after the last one.

1. **List the targets that are due:** those without a file in `records/`, and
   those that have run on a later day than the newest heading there. The last run
   is the last line under "Runs of the agent" in `history.ts <target>`, with its
   start in UTC. A command without an agent of its name shows only under "Sessions
   that ran", where it was typed, and work on another machine only in `git log`,
   by what it committed, such as a NUC or a dataset. The day of the visit itself
   does not count, because the heading tells no hour, and an open proposal or
   outcome makes no difference.
2. **Put them in order.** A command comes before the agents it launches, because
   its visit leaves questions for theirs. Of two that do not launch each other,
   the one with more runs since its last visit comes first. `kaizen` comes last.
   It is due whenever the round had a visit, because visits are its runs.
3. **Visit the first one.** Tell the agent which targets still follow, and to
   leave to their visits what lies only in their files. Pass on what it leaves.
4. **Write down**, after your check and in a file beside the workspaces, what is
   done, what is open and which proposals wait, each with the ID of its agent and
   its full paths, and what the report needs. A compaction may lose all the rest.
5. **Start over** with the next target and a fresh agent, until none is left.
   [Reload](../../CLAUDE.md#reload-before-another-round) before each one, and make
   a new workspace and a new copy, so that your check shows this visit alone.
6. **Ask about all proposals** after the last visit. First compare each one with
   the files again. When a later visit has changed what it was drawn on, its agent
   draws it anew. Make several calls when the tool does not take all questions in
   one, and give each decision to the agent that made the proposal.

The report follows the same order and names the targets that were left out, with
the reason.
