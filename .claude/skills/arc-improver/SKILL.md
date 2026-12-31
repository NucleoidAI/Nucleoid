---
name: arc-improver
description: Improve the agentic ARC solver, one cause after another. It takes what the user names, or the cause that most progress records name, has a fresh arc-improver agent change a copy of the solver against it and measure the change with paid runs, reports to the user, and goes on until three causes in a row bring no gain. Kept changes stay uncommitted.
argument-hint: "[<area> | <puzzle-ids> | <finding>]"
disable-model-invocation: true
---

# Improving the agentic solver, one cause after another

`/arc-improver [<area> | <puzzle-ids> | <finding>]` improves the solver in
`arc/agentic/`. You choose a cause that holds it back. A fresh
[`arc-improver` agent](../../agents/arc-improver.agent.md) studies that cause,
changes a copy of the solver against it, measures the change with paid runs and
keeps it only when it brings a gain. You report to the user and
[go on](#go-on-with-the-next-cause) with the next cause. Follow
`.claude/CLAUDE.md` and the [ARC instructions](../../rules/arc.instructions.md).

You are the caller. Run this skill where you can launch agents, such as the main
conversation, not in a forked subagent. The agent shares this command's name but
is only the worker for one cause. If it is unavailable, give its profile to a
fresh general-purpose agent. If you cannot launch agents, stop and report
`agent_launch_unavailable`.

Only the user starts this command, by typing it. Apart from your pulls you change
nothing in the repository: the agent makes every change and every run. Stage,
commit and push nothing.

## Start from the checkout as it is

Before each cause:

1. **Pull** with `git pull --ff-only --autostash`, under the
   [git synchronization policy](../../rules/git.instructions.md#pull-first).
   Before every cause after the first, then
   [reload the instructions](../../CLAUDE.md#reload-before-another-round).
2. **See what became of the changes kept so far.** The next agent copies the
   checkout as it is then, so its change is measured on top of those that are
   still there. Meanwhile the user may have committed, edited or taken back one:
   `git log` shows a commit, and `git apply -R --check <patch>` fails when a
   change is no longer there as it was. What the user did counts. Never bring a
   change back, and tell the user which later ones were measured with it.

## Choose the cause

What the user named comes first:

- **A finding** is the first cause.
- **An area**, one of the [four](../../agents/arc-improver.agent.md#where-to-improve)
  that the agent works in, or **puzzles** limit the count below, for every cause
  until the command ends. When no record names a cause there, give the agent the
  area or the puzzles themselves, once.

Otherwise, and for every later cause, take the one that most progress records
name:

1. **List the suggestions.** The progress records in `arc/docs/` suggest solver
   changes under `Open items`. Let a script print the title of each such item,
   with the sentences that have the word `suggest` in them, for all records. Read
   an item in full where these say too little. Keep the list in a file of the
   session workspace, and add the records that later pulls bring.
2. **Strike what no longer counts.** A suggestion drops out when
   - it is meant for the frozen `static`;
   - the solver follows it by now, as the file it names shows;
   - it has been measured: a change that answers it was kept or taken back, or no
     run showed its cause. For earlier sessions the
     [Verification](../../../arc/agentic/README.md#verification) in the solver's
     README tells you, and for this one the agents' reports;
   - a later record takes it back;
   - the agent [has to leave it alone](../../agents/arc-improver.agent.md#what-stays-as-it-is).
     Name these in your report.
3. **Count the records.** A cause is what goes wrong in the runs, not the change
   against it, so all suggestions against the same fault belong together, and a
   record counts once for each cause. The cause with the most records comes next,
   and in a tie the one that the newest record names.

Choose by this count alone. Open no output and no log of a run, and weigh no score
and no difference: they come from the expected test grids, and those never decide
what changes in the solver.

## Launch the agent

Launch one agent at a time, and a fresh one for each cause. Its profile holds
every step, so the message names only what it cannot know:

- the cause: what goes wrong in the runs, and the user's words when the user named
  it
- the records that name it, all of them, by path
- what was measured against it before, how that ended, and what the user has taken
  back
- a workspace of its own outside the repository, in a folder that outlives the
  session and never in a temporary one, because a wait for the key can last days
  and the user may need the patch much later
- the [changed instruction files](../../CLAUDE.md#reload-before-another-round)
  that it has to read before it starts

Pass on nothing that an earlier agent saw in its logs. This one draws a second
group of puzzles of its own, which has to be new to it.

## Wait for the key

When the key is at its limit and the reset is not near, the agent hands back
before it is done. It names the runs that are missing and the time of the reset,
which stood in the provider's answer. That can be days away, and no other cause
can go on meanwhile, because all need the same key:

1. Tell the user what you wait for and until when, and that the session has to
   stay open until then.
2. Start a background command that looks at the clock every few minutes and ends
   after the reset, since a single long sleep stands still while the computer
   sleeps. Then end your turn. The session stays free for the user, and the end of
   the command wakes it.
3. Send the same agent on with its missing runs, because it knows its copies, its
   results and the logs that it may not open yet. Name the instruction files that
   have changed meanwhile. Only when it cannot be continued, give a fresh one its
   handoff and its workspace.

## Report the change

When the agent has handed back, see that its report is complete, that its decision
follows from its numbers, and that its patch is all that changed in the solver.
Have the same agent complete what is missing. Then report this change on its own,
so that the user can judge it on its own:

- the cause, and how many records name it
- the change and its files, kept or taken back, and why
- the matches before and after, with the second group and the six puzzles of
  `arc/smoke.ps1` apart, how often chance gives as large a lead, and whether the
  matches show the gain or only another number
- all runs, the failed and the refused ones included, and their cost
- for a kept change, the full path of its patch: `git apply -R <patch>` in the
  root of the checkout takes back this change alone. Say which earlier changes it
  was measured with, which of them can now go only after it, because both touch
  the same lines, and whether `arc/process.pdf` then has to be regenerated
- what the agent leaves to others

A kept change stays uncommitted for the user's review. Say that it already counts:
the next `/arc-dataset` round in this checkout runs with it, reviewed or not.

## Go on with the next cause

Go on without asking, in the same turn as the report, because ending the turn
would end the loop. Stop only when

- three causes in a row have brought no gain, because the change was taken back or
  no run showed the cause;
- no cause is left;
- the user stops the command, or asked for one cause only;
- a blocker would meet the next cause as well, such as a runtime that does not
  build. Report it, and leave everything where it is.

Then close with the list of all causes: the change against each, kept, taken back
or not made, what the user has done with it since, and the patches of those that
still wait for review. Name the causes that are left, with the number of their
records.
