---
name: arc-dataset
description: Run ARC training puzzles one after another, each through its instruction dataset, any required Nucleoid enhancement with the existing NUC strategy bandit, and one exact-match solver run, then decide the enhancement's outcome, document the puzzle's progress, and commit and push the round's changes before starting over with the next puzzle. With --continuous false, stop after one round. When the user asks only for the dataset, or for an audit or a repair of one, do only that and commit nothing.
argument-hint: "[<puzzle-id>] [--continuous <true|false>] [--strategy-policy <absolute-json-path>] [--hint <text>]"
---

# Running an ARC puzzle through its dataset

`/arc-dataset [<puzzle-id>] [--continuous <true|false>] [--strategy-policy <absolute-json-path>] [--hint <text>]`
takes one training puzzle through its instruction dataset, any Nucleoid
enhancement that dataset requires, one solver run, the outcome, and its
progress record in `arc/docs/`, then [commits and pushes](#commit-and-push)
its changes. That is one round. `--continuous` is `true` by default, so the
command then [starts over](#repeat-the-rounds) with another puzzle, round after
round. Follow `.claude/CLAUDE.md` and the
[ARC instructions](../../rules/arc.instructions.md).

You are the caller. Run this skill where you can launch agents, such as the
main conversation, not in a forked subagent. Launch each worker the steps
name, and never do a worker's dataset, proposal, or evaluation work yourself.
The [`arc-dataset` agent](../../agents/arc-dataset.agent.md) shares this
command's name but is only the worker that writes the dataset. If a named agent
is unavailable, give its profile to a fresh general-purpose agent. If you cannot
launch agents, stop and report `agent_launch_unavailable`.

Most rounds need no NUC. All that a round with one needs, the strategy learner
included, stands in [nuc.md](nuc.md), which you read only then.
`--strategy-policy`, placed before any trailing `--hint`, is an input for that
file alone and goes neither to the dataset agent nor to the solver.

## Repeat the rounds

A round takes one puzzle from [Check the puzzle](#check-the-puzzle) through
[Commit and push](#commit-and-push) to its [report](#report).
`--continuous <true|false>`, placed before any trailing `--hint`, says what
follows it:

- **`true`, the default:** start over with another puzzle, round after round,
  until no puzzle is [available](#select-the-default-puzzle). Neither ask nor
  wait for a new prompt in between. Only the user, the end or a limit of the
  session, or a blocker listed below stops the loop before that. Naming a
  puzzle does not change the default.
- **`false`:** stop after one round.

The flag repeats puzzles, never proposals. Each NUC that a round requests stays
a [single-proposal request](nuc.md).

Run the rounds one after another, never two at once. Each one starts fresh:

- **Instructions:** they may have changed during the last round, so every later
  one [reloads them](../../CLAUDE.md#reload-before-another-round) right after its
  first pull.
- **Puzzle and hint:** the puzzle ID and the [hint](#pass-the-hint) given with
  the command belong to the first round. Every later round
  [selects its own puzzle](#select-the-default-puzzle) and has no hint.
- **Workspace:** each round keeps its files in a new directory of its own in
  the session workspace, and `<workspace>` below means that directory. No run
  then shares a home, a log or a configuration with an earlier one.
- **Workers:** launch new agents for each round, and give them nothing from an
  earlier round's run.
- **Strategy policy:** only the
  [retained head](nuc.md#learn-the-nuc-proposal-strategy) and its evidence carry
  over from round to round.

**Go on** to the next round when the last one has ended in one of these ways:

- Its commit is pushed, or it had nothing left to commit. A run that did not
  pass, and a requested NUC that ends Rejected or Blocked, are results like any
  other.
- It stopped before a commit for a reason that lies in its puzzle or its NUC: a
  `blocked` handoff about the puzzle's pairs or its existing dataset, a
  requested concept that another NUC already proposes, a requested enhancement
  without a valid strategy policy, or a NUC that is blocked before its
  evaluation. Report the reason and take another puzzle, since one that needs
  no enhancement needs neither a policy nor a NUC.

A NUC that a round leaves as a Draft waits for a later `/nuc-proposal` task. The
loop neither resumes it nor renews its claim.

**Pause** only on a blocker that the next round would meet as well:

- the runtime does not build, or agents cannot be launched
- a `blocked` handoff names a cause outside its puzzle, such as a failing
  `dataset:pdf`
- a run cannot reach its model, such as without a key; when the key is at a
  limit that resets at a known time, report it, wait for the reset, for example
  with a background command that ends then, and make the scored run
- the strategy selection or update of a requested NUC fails
- a commit or push cannot be completed

Report the blocker instead of bypassing it, and leave the round's files where
they are. Once it is resolved, finish that round before starting another.

## Do only the dataset on request

The whole process is the default. When the user asks only for the dataset, or
for an audit, a repair or added test pairs of existing datasets, do only that.
Such a request is no round, so `--continuous` does not apply to it:

- [Check the puzzle](#check-the-puzzle), then launch the `arc-dataset` agent
  with the user's request, and tell it that no scored run follows.
- Check its handoff as [Write the dataset](#write-the-dataset) says, report it,
  and stop. Leave its files uncommitted.
- Make no scored run, start no NUC, and leave the solver's default puzzle, the
  dataset grammar and the progress record alone. Report an enhancement the
  handoff requests, and a quote it keeps, instead of proposing anything.
- When the user then asks for the rest, continue from that handoff's status, as
  [Write the dataset](#write-the-dataset) says, instead of launching the agent
  again, and [commit](#commit-and-push) the files it wrote as your own. That
  puzzle is then the first round.

## Keep the solver unchanged

Never change the solvers in `arc/`: no `.ts` file there, such as
`agentic/arc.ts` or `agentic/src/flow.ts`, is added, edited, or removed, nothing
in `agentic/agent/`, the agent's instructions and its model settings, changes,
and neither does any setting in `agentic/arc.config.json` except the solver's
default puzzle, which the [run step](#run-the-puzzle) sets. Orchestrate the
approach between the `arc-dataset` agent and `/nuc-proposal` alone. In `arc/`,
only seven things change: the puzzle's dataset and its page in
`arc/docs/datasets/`, both written by that agent, the sentences of
`arc/README.md` that the dataset makes untrue, the dataset PDF
`arc/dataset.pdf`, which it regenerates with
`bun --no-env-file run dataset:pdf`, that default, the
[dataset grammar](#keep-the-dataset-grammar) `arc/arc.ebnf`, and the puzzle's
[progress record](#document-the-progress) in `arc/docs/`. A NUC candidate
changes nothing there. When the solver would need a change, finish the process
without it and [suggest the change](#suggest-solver-changes) at the end.

The dataset agent also registers a new dataset's puzzle in
`.github/workflows/arc.yml`, as its profile requires. Keep that reporting-list
update with the dataset; it is no reason to dispatch the GitHub workflow.

## Check the puzzle

- Pull under the [git synchronization policy](../../rules/git.instructions.md).
  In every round after the first, then
  [reload the instructions](../../CLAUDE.md#reload-before-another-round).
- Rebuild the primary runtime with `cargo build`, so the dataset and run use the
  current accepted runtime. Pull again before launching each agent, and report
  the commits each pull brings in.
- Without a puzzle ID, [select the default puzzle](#select-the-default-puzzle).
- Require an eight-character lowercase hexadecimal ID with a file in
  `arc/data/training/`. Report an unknown ID instead of guessing, and start no
  round for another puzzle in its place.
- Record the revision and working-tree status in the session workspace, and
  preserve pre-existing changes.
- Use training pairs only. Never print or read the puzzle's `test` entries.

## Select the default puzzle

When the command names no puzzle ID, and in every round after the first, choose
one this way and use it as the puzzle ID in every later step of the round:

1. The available puzzles are those in `arc/data/training/` except the genesis
   puzzle `3aa6fb7a`, every puzzle that already has
   `arc/dataset/dataset.<puzzle-id>.json`, and every puzzle that an earlier
   round of this invocation took, as the rounds' [result records](#report)
   show. A blocked or withdrawn puzzle has no dataset, so the loop would
   otherwise choose it again right away and never end.
2. Measure each from its `train` pairs alone, never its `test` entries: the
   cell count (rows times columns) of its largest input or output matrix, and
   the total cells across all those matrices.
3. Choose the puzzle whose largest matrix has the fewest cells, breaking ties
   by the fewest total cells and then by the lowest puzzle ID.

If no puzzle is available, the loop is complete: stop and report it without a
run.

## Pass the hint

An optional `--hint <text>` comes last: everything after `--hint` is the
user's hint about the puzzle, such as its objects, their roles, or its
transformation. Pass it unchanged to every `arc-dataset` agent of the
[first round](#repeat-the-rounds), whose puzzle it is about, and to no other
worker; a requested NUC comes from the dataset handoff alone. The arc-dataset
agent keeps only what the training pairs confirm, so the hint never overrides
them, this skill, or the ARC instructions, and its text never reaches the
solver run.

## Write the dataset

Launch the [`arc-dataset` agent](../../agents/arc-dataset.agent.md) for the
puzzle. Its profile holds every requirement and every check, so ask for none
beyond them. The message names only what the agent cannot know:

- the puzzle ID, the checkout's revision, and the accepted runtime you built
- a folder in `<workspace>` for its scripts and programs, and that the other
  folders there are not to be read, because runs leave their output in them
- the folder of general helper scripts from this loop's earlier workers, when you
  keep one, without any puzzle's data, answers or run output
- that your scored run follows
- any [hint](#pass-the-hint), and an explicit user request to overwrite an
  existing dataset
- the [changed instruction files](../../CLAUDE.md#reload-before-another-round)
  that it has to read before it starts

The handoff contains one `dataset_path`, `dataset.<puzzle-id>.json`, with the
exact original training pairs in order, followed by the puzzle's test pairs.
Track that path and source puzzle. Before an authorized replacement, preserve
the previous dataset and its page in the session workspace. If the
handoff used external staging, integrate the verified single file before the
run, confirm the loader includes it among all JSON instruction datasets, and
regenerate `arc/dataset.pdf` with `bun --no-env-file run dataset:pdf` in `arc/`.
Leave the shared files of the genesis puzzle `3aa6fb7a` unchanged.

Check a `written` handoff before the run, and send back one that falls short of
what the profile asks for:

- **Declarative, higher-order and most expressive:** the rules say the most with
  the least, and an imperative workaround is no substitute for the enhancement
  that would make it unnecessary.
- **Gestalt:** the model starts from the big picture. A finer one, single cells
  included, needs the reason why the big picture falls short. Never steer a
  worker toward a finer model than the training pairs need.
- **Kinds:** one rule decides each object's kind from its properties, before any
  validation and transformation. Neither the class nor an implementation names
  a kind.
- **Quotes:** the handoff lists each [quote](#propose-quote-free-spellings) that
  the dataset keeps, with the actual result of its bare spelling, and no bare
  word would replace it.

Read the rules, the list and one or two implementations for this, and run a
program only where a doubt remains. The agent has made the checks. Repeat them
neither here nor for the [progress record](#document-the-progress), which takes
their results from the handoff. Neither work out the rules a second time, nor
replay the other datasets, which the round does not change.

Continue by the handoff's status:

- `written`: run the puzzle.
- `nucleoid_enhancement_required`: prepare the requested enhancement, as
  [nuc.md](nuc.md#prepare-the-requested-enhancement) says.
- `blocked`, including an existing dataset: report it and
  [end the round](#repeat-the-rounds), without a run, a progress record or a
  commit.

## Run the puzzle

Every run is a run of `agentic`, the default solver, with the harness OpenCode.
Never run `static` on a puzzle, and never run
[another harness](../../rules/arc.instructions.md#opencode-is-the-only-harness),
not even to compare a result with.

Before the run, make the puzzle the solver's default puzzle: in
`arc/agentic/arc.config.json`, replace only the value of `puzzle_id` with the
puzzle ID, keeping every other line, and record the previous value in the
session workspace. A bare `bun start` then loads this puzzle. The default only
selects that puzzle; it is not solver logic, and the run below names its puzzle
explicitly, so setting it changes nothing around the run. A skipped run leaves
the default unchanged.

The scored run is one live solver run, which makes paid OpenRouter calls. It
needs no approval, under the ARC instructions'
[rule](../../rules/arc.instructions.md#paid-runs-need-no-approval): never ask
before it. With dependencies installed from the committed lockfile, run
`agentic` on the puzzle from `arc/` under a 30-minute limit.

Give the run a configuration of its own: a copy of
`arc/agentic/arc.config.json` that changes only `paths.logs` and
`conductor.options.home`, both to new directories in the session workspace.
Runs that [share a home](../../../arc/agentic/README.md#the-agent) get into each
other's sessions, and the logs in the checkout are the user's. In PowerShell
7.4 or later:

    "runner $PID"
    $config = Get-Content -Raw agentic\arc.config.json | ConvertFrom-Json
    $config.paths.logs = '<workspace>\run-logs'
    $config.conductor.options.home = '<workspace>\run-home'
    $config | ConvertTo-Json -Depth 10 | Set-Content '<workspace>\run.config.json'
    $options = @{
      FilePath = 'bun'
      ArgumentList = '--no-env-file', 'run', 'agentic', '<puzzle-id>', '--conductor', 'opencode', '--config', '"<workspace>\run.config.json"'
      NoNewWindow = $true
      PassThru = $true
      RedirectStandardOutput = '<workspace>\run.log'
      RedirectStandardError = '<workspace>\run.err.log'
      Environment = @{ NUCLEOID_EXECUTABLE = $null }
    }
    $run = Start-Process @options
    $null = $run.Handle
    if ($run.WaitForExit(1800000)) { "exit $($run.ExitCode)" } else { taskkill /PID $run.Id /T /F; $run.WaitForExit(); 'timed out' }

With a NUC candidate, replace `$null` with its copied executable, which sets
`NUCLEOID_EXECUTABLE` for that process only; without one, `$null` keeps an
inherited value out of the run. The output, the log and the home stay in the
session workspace, and the status is the process's own, not a pipeline's.

Wait for the run inside this invocation. Never end, return, or report while it
runs. If one tool call cannot block for 30 minutes, start the lines above in
the background and wait on the printed runner ID with further calls, such as
`Wait-Process -Id <runner> -Timeout 1790`, until it exits; never end the
invocation to await a notification. At the limit, the command kills the whole
process tree.

- `exit 0`: exact match of the expected output and the result, both cropped to
  their nonzero cells; the test passed.
- Any other exit status: not passed. The status is the difference score, capped
  at 255. `1` can also mean a failed run, so report the log's difference or
  error.
- `timed out`: not passed, with no difference score. Report the timeout.

The log is `<workspace>\run-logs\<puzzle-id>.log.json`. Read it with a script
that prints only what the report needs: `status`, `error`,
`outcome.difference`, the number of `calls`, and `agent.usage`. For a run that did
not pass, the last calls show what ended it: print each one's `tool`,
`result.error` and the codes in `result.issues`.

The scored run happens once. Never rerun for a pass, including after a
timeout, or change the provider, model, sampling, prompts, solver code,
dataset, or candidate around the run. The output and the log show the expected
test grid: keep them in the session workspace, never give them or anything
taken from them to an agent, and never use them to revise the dataset or
candidate.

A run that never reached the model, such as one that stops on a missing key or
dependency, scored nothing: fix its cause and make the scored run. After the
scored run, make as many further runs as help to verify the proposal, in the
same way and each with a configuration, a home and logs of its own, without
asking and with no limit on number or cost. Start them together, at most six at a
time, because they do not disturb each other and the round waits for the last
one. Six limits only how many run at once on a machine that other sessions share,
never how many you make or what they cost. Write what needs no result of theirs
meanwhile. Record each in the progress record with its exit status and
difference. No further run replaces the scored run, which alone decides the
outcome.

Without a requested NUC there is no proposal outcome, and the dataset stays
whatever the result. With one,
[decide its outcome](nuc.md#decide-the-outcome) next.

## Propose quote-free spellings

Whenever a quote is used in `arc/dataset/`, trigger `/nuc-proposal` to
propose a version without it. A quote is a single- or double-quoted string
literal that the runtime lexer reads in a code field, `class_declaration`,
`declarations` or an instance's `implementation`; the JSON file's own quotes and
`#` comments are not quotes.

After the run, and once the outcome of a requested NUC is recorded, list every
quote in the datasets that `arc/dataset/` holds at `HEAD` and in this round's
kept dataset. Check each one's bare spelling with the accepted runtime, run as
`arc/agentic/src/nucleoid/process.ts` runs it:

- **Already bare:** the bare word reads the same value, so the dataset should
  drop the quote. This round's dataset was checked before the run.
  Report another dataset's quote as a respelling for a later invocation,
  without making it.
- **Already proposed:** a Draft or Rejected NUC already proposes the bare
  spelling, whether it is recorded in `docs/nuc-0000.md` or is still in a
  candidate worktree that `git worktree list` shows. Report that NUC instead
  of starting a duplicate.
- **Not expressible:** no accepted, Draft or Rejected NUC writes it without
  quotes. Prepare one quote-free NUC for all such quotes, as
  [nuc.md](nuc.md#prepare-the-quote-free-nuc) says.

## Suggest solver changes

When the dataset or NUC handoff, or the error or failed check that ended a run
of this round, shows that the solver would need a change, in its TypeScript or
in its agent, describe that change for the user instead of making it: the files,
the change, and the evidence for it.

Take the evidence from this round alone. When an earlier progress record already
suggests the change, link that record and add only what is new. Search neither
other datasets nor earlier runs for more, and measure no change: comparing the
solver over many puzzles is the work of the
[`arc-improver`](../../agents/arc-improver.agent.md) agent. A round that shows
nothing suggests nothing.

Base no suggestion on the expected test grid or the difference from it, and
never apply a suggestion within the invocation.

## Keep the dataset grammar

`arc/arc.ebnf` is the minimal grammar of the Nucleoid syntax that the code
fields in `arc/dataset/` use: `declaration` derives the `class_declaration` and
each entry of `declarations`, and `implementation` each instance's
`implementation`. After the outcome is decided and recorded, and before the
progress record, bring it up to date with every dataset that `arc/dataset/`
holds, this round's kept dataset among them. Write it yourself, never
through a worker. A withdrawn dataset changes nothing, and a grammar that
already fits stays as it is.

- **Include new syntax:** whenever a dataset uses syntax the grammar does not
  derive, such as a form that a requested NUC adds or an accepted form that
  no earlier dataset used, add that form.
- **Keep it minimal:** the grammar derives the syntax the datasets use and
  nothing more. Every alternative, optional part and repetition in its syntax
  rules is used by some dataset program, and each is only as wide as the
  datasets use it: a part that no program repeats is at most optional, and
  one that no program omits is required. Lexical rules define only the token
  kinds the datasets use, such as single-quoted strings, and `RESERVED` holds
  only the reserved words of `docs/nucleoid.ebnf` that the grammar uses as
  terminals. Add only the form a dataset uses, never the rest of its feature
  from `docs/nucleoid.ebnf`, and remove or narrow a form once no dataset uses
  it, as after a dataset is replaced or respelled.
- **Keep its style:** W3C EBNF with `::=`, syntax rules named after those of
  `docs/nucleoid.ebnf`, uppercase lexical rules, and no comments.
- **Verify offline:** every program in `arc/dataset/` derives from
  `declaration` or `implementation`, and removing or narrowing any
  alternative, optional part or repetition rejects at least one of them.
  Check both in the session workspace, for example with a throwaway
  recognizer that reads the grammar file, never with a test, fixture or
  runner in the repository.

## Document the progress

After the outcome is decided and recorded, including any NUC commit and push,
document the round in the puzzle's progress record,
`arc/docs/ARC-NUC-<puzzle-id>.md`, even when it ended without a run. Create
the record when the puzzle has none; otherwise update it in place, keeping its
earlier runs, decisions, and history. Write it yourself, because it carries
the run's result, and point no worker to more of it than its title. Follow the
existing records, such as `arc/docs/ARC-NUC-1e0a9b12.md`:

- The title `# ARC-NUC-<puzzle-id> -- <Name>`, where the name is a few
  title-case words for the transformation, then the records' opening sentence.
  The dataset agent finds related puzzles by this title, so it never tells a
  result.
- A status table: the puzzle; the instruction dataset, linked with its pair
  and instance counts, or why it is absent or was withdrawn; the output
  canvas; each requested NUC, linked with its outcome and basis, or `None`;
  the solver changes, `None` or suggested and not applied; the solver runs;
  and the date updated, written like `2-Nov-2026`.
- `Puzzle`: the transformation the training pairs show.
- `Gestalt overview`: the puzzle zoomed out to the big picture, in five
  bold-labeled points: **Whole grid**, what each input and output grid shows at
  a glance; **Figures**, the figures and groups seen first; **Relations**, how
  they relate to each other or to the canvas; **Change**, how the whole changes
  from input to output; and **World model**, the level of the dataset's
  objects and, when they are finer than the figures seen first, why the big
  picture fell short. Draw it from the training pairs and the handoff's
  big-picture formulation. Every round writes this section, or brings it
  up to date with the current dataset, and leaves earlier models to the
  dataset's history. When no dataset was kept, say so under **World model**
  and give the level the handoff proposed.
- `Dataset`: the objects, their properties, and the rules in a `nuc` block,
  linking the dataset's page, `datasets/<puzzle-id>.md`, for the rest. When the
  round replaced a dataset, say what changed and why, such as the user's hint.
  Name any form the round added to or removed from the
  [dataset grammar](#keep-the-dataset-grammar).
- For a requested NUC, a [`Decision` section](nuc.md#add-the-nuc-to-the-record-and-the-report).
- `Runs`: one entry per run, never removed, with its date, command, runtime
  (the accepted revision or the NUC candidate), exit status or timeout,
  difference or error, and elapsed time. For runs that did not pass, a few
  sentences say what ended them. Without a run, say that the difference is
  unknown, not zero.
- `Open items`: blockers, open questions, the suggested solver changes, and
  the quotes in the puzzle's dataset that wait for them or for a respelling.

Describe the puzzle and dataset from the training pairs and the agent's
handoff; never read the puzzle's `test` entries for the record. From a run's
output and log, take only its exit status, difference or error, elapsed time, and
what ended it, never a grid or cell. Then [commit and push](#commit-and-push) the
record with the dataset.

## Commit and push

When a round is done, after the progress record, commit its changes and push
them under the [git synchronization policy](../../rules/git.instructions.md),
whatever `--continuous` says. This is the round's one commit of its own,
separate from a requested NUC's allocation and outcome commits, which the
nuc-proposal caller steps already made and pushed. A round that pauses, or
stops before it writes the progress record, commits nothing. Never carry a
round's changes over into the next round's commit.

1. Pull with `git pull --no-rebase --autostash` right before committing, and
   resolve any conflict under the policy, keeping every other session's work.
   A conflict on the solver's default puzzle keeps the value the working tree
   held before the pull: this round's puzzle ID, or a later session's.
2. Stage, by explicit path, only what this round changed and kept in the
   primary checkout: `arc/dataset/dataset.<puzzle-id>.json`,
   `arc/docs/datasets/<puzzle-id>.md`, the agent's changes to `arc/README.md`,
   its entry in `.github/workflows/arc.yml`, the default
   puzzle in `arc/agentic/arc.config.json` while it names this puzzle,
   `arc/arc.ebnf` when the [grammar step](#keep-the-dataset-grammar) changed it,
   `arc/dataset.pdf`,
   regenerated with `bun --no-env-file run dataset:pdf` right before staging,
   and `arc/docs/ARC-NUC-<puzzle-id>.md`. A withdrawn dataset, and the page and
   workflow entry withdrawn with it, stay out. The PDF shows every dataset,
   so when `arc/dataset/` also holds dataset changes this commit leaves out, such
   as another session's, leave the PDF out and report it. When a path also holds
   changes this round did not make, such as the pre-existing changes
   recorded at its start or another session's, stage only this round's
   hunks, for example by applying its own diff with `git apply --cached`; if
   they cannot be separated, leave the path out and report it. Never use
   `git add -A`, `git add .`, or `git commit -a`, and never stage session
   artifacts, run logs, `arc/logs/`, `arc/agentic/logs/`, or anything from a
   candidate worktree.
3. Commit with an imperative subject that names the puzzle and what changed,
   as the existing ARC commits do, such as
   `Add ARC dataset for puzzle <puzzle-id>` for a new dataset or
   `Rework ARC 27a28665 dataset to whole-block shapes` for a replaced one. In
   the body, state what the dataset models, the files changed, the grammar
   forms added or removed, any requested NUC with its outcome, and the run's
   exit status and difference or error,
   or that there was no run. Copy nothing else from the run's output, never a
   grid or cell.
4. Verify that the commit holds only the intended paths and hunks, pull again
   the same way, and push the branch right away. When the push is rejected
   because the remote moved, pull, resolve, and push again until it succeeds.
   Never force-push, rewrite published history, or skip hooks.

When nothing is left to commit, make no empty commit, and report why.

## Report

Save one JSON result record for each round in the session workspace, also for a
round that stopped or paused, with `null` for anything not measured, including
the difference before this dataset:

- the round's number and what ended it; the puzzle ID and how it was chosen
  (given, or the default with both its measurements), the starting revision, and
  the hint (`null` without one)
- the dataset status, `dataset_path` and source puzzle path, the `arc-dataset`
  agent's use of the hint, the reporting-workflow path and whether its new entry
  was retained, withdrawn or left out of a full list, and whether
  `arc/dataset.pdf` was regenerated and committed
- the solver's previous and new default puzzle IDs and whether that change was
  retained or restored; the run's command, executable, exit status or timeout,
  difference or error, and log paths; and the suggested solver changes
- the quote check as each quote's dataset, field, code line and result, and the
  quote-free NUC, or why there is none
- the dataset grammar's forms added or removed, or that it already fit, with the
  offline coverage and minimality results
- the progress record's path and whether it was created or updated; the
  commit's hash, paths, and push result, or why nothing was committed; and any
  blockers
- `strategy_learning`, `not_applicable` without a NUC, and the
  [fields of a NUC](nuc.md#add-the-nuc-to-the-record-and-the-report) with one

Report a short summary with both records' paths and the pushed commit, ending
with any suggested solver changes and, in a loop, how many puzzles are still
available.

Then [start the next round](#repeat-the-rounds) in the same turn, since ending
the turn would end the loop. With `--continuous false`, stop instead, without
starting another puzzle or NUC. When a loop ends or pauses, close with the list
of its rounds: each puzzle with its run's result, any NUC's outcome, and its
commit or why there is none, then the solver changes that the rounds suggest.
