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
round. A requested enhancement uses the existing
[NUC strategy bandit](#learn-the-nuc-proposal-strategy). Whenever a quote is
used in `arc/dataset/`, it also triggers `/nuc-proposal` to
[propose a version without it](#propose-quote-free-spellings). Whenever a
dataset introduces new syntax, it also adds that syntax to the
[dataset grammar](#keep-the-dataset-grammar), `arc/arc.ebnf`, which it
keeps minimal. Follow `.claude/CLAUDE.md` and the
[ARC instructions](../../rules/arc.instructions.md).

You are the caller. Run this skill where you can launch agents, such as the
main conversation, not in a forked subagent. Launch each worker the steps
name, and never do a worker's dataset, proposal, or evaluation work yourself.
The [`arc-dataset` agent](../../agents/arc-dataset.agent.md) shares this
command's name but is only the worker that writes the dataset. If a named agent
is unavailable, give its profile to a fresh general-purpose agent. If you cannot
launch agents, stop and report `agent_launch_unavailable`.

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
a [single-proposal request](#prepare-the-requested-enhancement): it uses
`NUC_PROPOSAL_MODE=single`, its
[build caches are cleared](../nuc-proposal/SKILL.md#clear-build-caches-after-a-single-round-caller-only)
once its outcome is pushed, and it starts no `/nuc-proposal` cycle.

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
  [retained head](#learn-the-nuc-proposal-strategy) and its evidence carry over
  from round to round.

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
only six things change: the puzzle's dataset and its README paragraph, both
written by that agent, the dataset PDF `arc/dataset.pdf`, which it regenerates
with `bun --no-env-file run dataset:pdf`, that default, the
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

## References

The workflow and its workers may use every dataset in `arc/dataset/` as a
reference for structure, world-model idioms, properties, rules, and kinds.
The solver offers its agent every JSON instruction dataset as an example,
including the running puzzle's own annotated test pairs. That is intended
while the datasets are prepared as few-shot examples, under the
[ARC instructions](../../rules/arc.instructions.md#honest-evaluation-and-bounded-changes):
neither report it as a leak nor suggest a solver change that excludes them.
A requested
enhancement may take its idea from `docs/README.md` or the documentation it
links to, such as `docs/examples.md` and the NUCs indexed in
`docs/nuc-0000.md`, whatever their status. `nucleoid.spec.md` stays
authoritative: a dataset uses only accepted features or the frozen
candidate's, so an idea from an unaccepted NUC is still a request.

## Write the dataset

Launch the [`arc-dataset` agent](../../agents/arc-dataset.agent.md) for the
puzzle with the accepted runtime, and tell it that your scored run follows.
Pass along any [hint](#pass-the-hint) and an explicit user request to
overwrite an existing dataset.
The handoff contains one `dataset_path`, `dataset.<puzzle-id>.json`, with the
exact original training pairs in order, followed by the puzzle's test pairs.
Track that path and source puzzle,
not variants or synthesis seeds. Before an authorized replacement, preserve
the previous dataset and README paragraph in the session workspace. If the
handoff used external staging, integrate the verified single file before the
run, confirm the loader includes it among all JSON instruction datasets, and
regenerate `arc/dataset.pdf` with `bun --no-env-file run dataset:pdf` in `arc/`.
Leave the shared files of the genesis puzzle `3aa6fb7a` unchanged.

Always go with the declarative, higher-order, and most expressive solution,
and pass this requirement to every `arc-dataset` agent. Among the formulations
the training pairs confirm, the dataset takes the one that says the most with
the least: each relation stated once over every instance of a class,
higher-order operations over class populations, such as `filter`, `map`,
`reduce`, `some`, `every`, `find`, and reasoning selections, wherever they
express a rule, and no rule or property that only restates what the others
already determine. When accepted Nucleoid cannot express the rules that way,
the handoff requests the missing enhancement instead of an imperative
workaround. Check a `written` handoff's rules against this requirement before
the run, and send any that fall short back to the agent.

Design every solution with gestalt perception, and pass this requirement to
every `arc-dataset` agent too. Start by zooming out to the big picture: each
grid as a whole, the figures and groups it shows, the relations between them,
and how the whole changes from input to output. Write the declarative
statements at that level, about the objects seen first, such as whole shapes,
patterns, and regions. Do not start from pixels. A model goes down to finer
objects, single cells included, only when the big-picture formulation cannot
express what the training pairs show; a pixel-level solution is then allowed,
but the big picture is always the starting point. When you check a `written`
handoff, send back one that starts from pixels without showing why the big
picture falls short, and never steer a worker toward a finer model than the
training pairs need.

Write no quote that accepted Nucleoid can do without, and pass this requirement
to every `arc-dataset` agent too. A quote is a single- or double-quoted string
literal that the runtime lexer reads in a code field, `class_declaration`,
`declarations` or an instance's `implementation`; the JSON file's own quotes and
`#` comments are not quotes. The dataset writes a literal as a bare word
wherever the run's runtime, run as `arc/agentic/src/nucleoid/process.ts` runs
it, reads that word as the same value, as NUC 86, NUC 93 and NUC 94 read
`right` in `if $Object.repeat_direction is right:`,
`$Object.repeat_direction is right` and
`$Object.repeat_direction is right if $Object.wide else down`. The arc-dataset
profile's quoted default, `kind: str = 'default'`, is a quote that accepted
Nucleoid cannot do without, because it rejects a bare parameter default with
`SyntaxError`. Have the handoff list every quote it keeps, with the actual
result of its bare spelling. Check that list before the run, and send back a
handoff that keeps a quote a bare word would replace. The quotes that remain go
to the [quote-free proposal](#propose-quote-free-spellings).

Continue by the handoff's status:

- `written`: run the puzzle.
- `nucleoid_enhancement_required`: prepare the requested enhancement.
- `blocked`, including an existing dataset: report it and
  [end the round](#repeat-the-rounds), without a run, a progress record or a
  commit.

## Learn the NUC proposal strategy

Every ARC-requested NUC uses the existing category-conditioned UCB1 learner
under the [NUC caller protocol](../nuc-proposal/SKILL.md#select-and-consume-a-proposal-strategy)
and [command/schema contract](../../../CONTRIBUTING.md#reward-driven-proposal-strategies).
Do not add another bandit, reward formula, strategy registry, or ARC learner.
The ordered arms remain `reuse_first` and `evidence_first`; learning chooses
the proposal approach, never the feature, category, puzzle, or solver settings.

**Policy input.** Reuse the caller's latest retained policy path and raw blob
pin, including after resuming from its saved session learning result. When
there is no retained head, require `--strategy-policy <absolute-json-path>`
pointing to an explicitly supplied empty-history genesis or latest checkpoint
with all its immutable ancestors and evidence. Use the exact genesis schema
in the command contract; never create a genesis automatically. The file must
be an existing absolute external `.json` path, outside the primary checkout
and candidate worktree. Pin supplied raw bytes with
`git hash-object --no-filters` before selection.

Place `--strategy-policy` before any trailing `--hint`. It is a caller-only
input, not part of the dataset hint or solver arguments. If a head is already
retained, an explicitly supplied policy must match its path and pin; never
fork an older checkpoint or silently replace/reset history. The policy supplied
with the command starts only the invocation's first NUC: every later one, in
any round, starts from the head retained since, so the supplied policy is not
compared again. A missing policy blocks the requested enhancement with
`strategy_policy_required`, before drafting or a solver run, and
[ends the round](#repeat-the-rounds). Invalid, changed, stale, or incomplete
state does the same: it is a process blocker, not a fallback to unconfigured
learning.

Without a requested NUC, report learning as `not_applicable`: do not select an
arm, create a trial, or update a checkpoint. A dataset-only run needs no policy.

**Before drafting.** After fixing the NUC path, confirmed category, single
mode, runtime applicability, accepted revision and immutable baseline:

- Allocate a unique trial ID and fresh external session `.json` paths for the
  selection, rubric, assessment, evaluator report, checkpoint, and learning
  result. All artifacts are create-once; retain them and every policy ancestor.
- Freeze and pin a caller-owned usefulness rubric under the
  [existing scoring schema](../../../CONTRIBUTING.md#advisory-usefulnesscost-scoring).
  Bind its criterion ID, NUC path and accepted baseline. Derive the observable
  language-level benefit from the dataset handoff's `requested_change` and
  unsupported operation, not from a proposed implementation or ARC outcome.
  Use general-purpose Nucleoid evidence, never ARC grids, puzzle fixtures,
  held-out answers, or new ARC automated tests.
- Set `NUC_PROPOSAL`, `NUC_PROPOSAL_BASELINE`, `NUC_PROPOSAL_MODE=single`,
  confirmed runtime inputs when applicable, `NUC_STRATEGY_CATEGORY`,
  `NUC_STRATEGY_TRIAL_ID`, `NUC_STRATEGY_POLICY`, its original
  `NUC_STRATEGY_POLICY_REVISION`, and fresh `NUC_STRATEGY_SELECTION`.
  Preserve `NUC_PROPOSAL_RUBRIC` and `NUC_PROPOSAL_RUBRIC_REVISION` through both
  handoffs. Unset old selection pins, checkpoint outputs, assessments and
  report pins; never rely on environment state from another tool process.

Actually run the selector before dispatching the proposer:

```console
cargo test --test proposals select_proposal_strategy -- --ignored --exact --nocapture
```

Check success and pin `NUC_STRATEGY_SELECTION_REVISION` with
`git hash-object --no-filters` before drafting. Give the fresh proposer the
unchanged policy, receipt, rubric and pins, trial bindings, selected arm and
its actionable instructions. Require concrete evidence that it executed the
selected approach in its frozen handoff; a label alone is insufficient.
Never reselect, backfill attribution, or let the proposer score its own trial.

**Independent update, before the ARC run.** Pass the unchanged rubric and all
four attribution inputs (`NUC_STRATEGY_POLICY`, `NUC_STRATEGY_POLICY_REVISION`,
`NUC_STRATEGY_SELECTION`, `NUC_STRATEGY_SELECTION_REVISION`) to the fresh
evaluator with the frozen handoff, original trial/category/mode/runtime inputs,
and fresh report, assessment and checkpoint paths. Request an independent
assessment of the frozen criterion after its mandatory checks, with actual
evidence for all six check groups. Missing or unknown usefulness is explicitly
unscored, not neutral zero; never invent evidence to obtain a reward.

Require the evaluator to save and verify the actual `evaluate_proposal`
report, pin `NUC_PROPOSAL_REPORT_REVISION`, set fresh
`NUC_STRATEGY_CHECKPOINT`, and actually run the existing update command under
the [evaluator protocol](../nuc-evaluate/SKILL.md#update-the-attributed-strategy-policy):

```console
cargo test --test proposals learn_proposal_strategy -- --ignored --exact --nocapture
```

Use only the verifier's existing advisory reward: demonstrated usefulness
with its evaluator-time discount, independently assessed neutral `0`, or
genuine core/known external rejection `-1`. A legitimate unscored result
retains the parent head without an observation or checkpoint. A learner error
pauses the invocation without changing the saved independent decision.

Verify the returned checkpoint path/raw pin, parent, receipt/report bindings
and update or skip reason. Persist a new session learning-result JSON with
those artifacts and the retained head before any ARC run. Advance the caller's
one retained head only on a successful update; otherwise keep its original
path and pin. The NUC of a later round, or a later separately authorized one,
uses that head, not the genesis.

Never send the ARC run's output to the evaluator or learner. Its exact match,
difference, exit status, timeout and eventual NUC acceptance are not reward
inputs and cannot revise the already-saved score or checkpoint. The bandit
does not change acceptance criteria, train LLM weights, or authorize another
proposal or solver run. Do not claim improved proposal quality from one trial.

## Prepare the requested enhancement

Handle at most one NUC request per round, as a single-proposal request. The only
other NUC a round prepares is its
[quote-free NUC](#propose-quote-free-spellings), after the run.

1. Trigger `/nuc-proposal` for the request by following the caller steps of
   the [nuc-proposal skill](../nuc-proposal/SKILL.md), using the request's
   `requested_change` as the requested change. Check the
   [strategy policy](#learn-the-nuc-proposal-strategy) first, so that a missing
   or invalid one ends the round before anything is drafted or pushed. Confirm
   the category and runtime applicability (ask the user when either is
   uncertain), and allocate the NUC under the skill's
   [allocation step](../nuc-proposal/SKILL.md#allocate-the-nuc-first-caller-only):
   draft its number, category and proposal details from the request. Right
   before the allocation commit, pull again and check the draft against every
   NUC that `main` now records. When another NUC already uses the drafted
   number, claim the next one and renumber the draft. When a NUC of any status
   already proposes the requested concept, remove the uncommitted draft and
   its index rows, allocate nothing, report that NUC and
   [end the round](#repeat-the-rounds). Otherwise commit and push that Draft
   alone. Pin the pushed allocation as the accepted revision, record its
   immutable baseline, and create a candidate worktree from it. Complete the
   [pre-draft strategy selection](#learn-the-nuc-proposal-strategy) before
   launching a fresh `nuc-proposal` agent with the request, its evidence, and
   the pinned strategy/rubric handoff. Complete the Rust improvement pass when
   required and freeze the handoff. If the candidate's changes from the pinned
   revision, untracked files included, touch any path under `arc/`, or
   preparation is otherwise blocked, report it and end the round without a
   run; the NUC keeps its Draft.
2. Launch a fresh `nuc-evaluate` agent on the frozen handoff under the
   [nuc-evaluate skill](../nuc-evaluate/SKILL.md), with
   `NUC_PROPOSAL_MODE=single`, the unchanged scoring/strategy inputs, and fresh
   report, assessment and checkpoint paths. Complete and persist the
   [independent strategy update](#learn-the-nuc-proposal-strategy) before
   proceeding; a learning error pauses the invocation without a run. Keep its
   decision and report, including its hard-criteria evidence. Do not record
   the proposal outcome yet; it waits for the run.
3. Confirm the candidate still matches the handoff, build it with
   `cargo build --locked` in its worktree, and copy its `target/debug/nucleoid`
   executable (`nucleoid.exe` on Windows) into the session workspace.
4. Launch a fresh `arc-dataset` agent for the puzzle with that executable, the
   NUC path, the first handoff's source puzzle and annotation inputs, any hint,
   and the note that your scored run follows. Continue only on `written`. Any
   other status, including a further enhancement request, skips the run: the
   test did not pass.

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
`outcome.difference`, the number of `calls`, and `agent.usage`.

The scored run happens once. Never rerun for a pass, including after a
timeout, or change the provider, model, sampling, prompts, solver code,
dataset, or candidate around the run. The output and the log show the expected
test grid: keep them in the session workspace, never give them or anything
taken from them to an agent, and never use them to revise the dataset or
candidate.

A run that never reached the model, such as one that stops on a missing key or
dependency, scored nothing: fix its cause and make the scored run. After the
scored run, make as many further runs as help to verify the proposal, in the
same way and each with a configuration of its own, without asking and with no
limit on number or cost. Record each in the progress record with its exit
status and difference. No further run replaces the scored run, which alone
decides the outcome.

## Decide the outcome

Without a NUC, report the run's result; there is no proposal outcome, and the
dataset stays whatever the result. With the requested NUC, decide under the
[ARC-requested proposal rule](../../rules/proposals.instructions.md#arc-requested-proposals-caller-only),
which applies the
[automatic acceptance rule](../../rules/proposals.instructions.md#automatic-acceptance-caller-only):

| Hard criteria | Run | Evaluator decision | Outcome |
| --- | --- | --- | --- |
| Any failed | Any | Any | Rejected |
| All passed | Exit status `0` | Any | Accepted, on the exact match |
| All passed | Not passed or not run | Accepted | Accepted, on the evaluation |
| All passed | Not passed or not run | Rejected | Automatic-Accepted |
| Not verified | Any | Blocked | Blocked; the NUC stays Draft |

Record it with the nuc-proposal skill's caller steps, which alone commit and
push it:

- **Accepted or Automatic-Accepted:** integrate the unchanged frozen candidate,
  record its status/index metadata, and commit that integration with explicit
  paths. In the NUC's Evaluation section, record the basis, the hard-criteria
  evidence, the evaluator's decision and findings, and the run's puzzle ID,
  command, and exit status; for Automatic-Accepted also state which policy
  checks failed. Rebuild the primary runtime with `cargo build`, run the
  development checks, and report every failure, including any the evaluator
  found.
- **Rejected:** record and commit only the rejection documentation and index
  metadata under the
  [shared rejection workflow](../../rules/proposals.instructions.md#record-rejected-outcomes-caller-only).
- **Rejected or Blocked:** the dataset depends on an unaccepted feature, so
  move the round's own `dataset_path` and its README paragraph from the
  primary checkout into the session workspace. Restore any pre-existing
  dataset and paragraph saved before replacement, without overwriting later
  unrelated changes. If this round added the puzzle's reporting-list entry,
  remove only that entry when withdrawing the dataset. If it set the solver's
  default puzzle, restore the recorded previous value unless a later change
  replaced it. Preserve pre-existing entries, other datasets, genesis files,
  and unrelated workflow changes. Then regenerate `arc/dataset.pdf` with
  `bun --no-env-file run dataset:pdf`, so it no longer shows the withdrawn
  dataset. Keep the candidate isolated.

Those caller steps push the requested NUC's allocation and outcome commits
right after each, pulling first, under the
[git synchronization policy](../../rules/git.instructions.md). Those commits
hold only the NUC's own records and integration; the dataset, README,
dataset PDF, reporting-list, solver-default, and progress-record changes wait
for the round's [own commit](#commit-and-push) at its end. Never change
project versions.

## Propose quote-free spellings

Whenever a quote is used in `arc/dataset/`, trigger `/nuc-proposal` to
propose a version without it. After the outcome is decided and recorded, list
every [quote](#write-the-dataset) in the datasets that `arc/dataset/`
holds at `HEAD` and in this round's kept dataset. Check each one's bare
spelling with the accepted runtime, run as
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
  quotes.

When any quote is not expressible, prepare one quote-free NUC for all of them.
Use steps 1 and 2 of
[Prepare the requested enhancement](#prepare-the-requested-enhancement), with
its own [strategy trial](#learn-the-nuc-proposal-strategy) from the retained
head, except that its outcome waits for no run.

- **Requested change:** write each listed quote as a bare word that reads
  the same value. The words are always on, with no option, just as `is`
  values and the branches of a conditional `is` value already read words.
  Every other accepted form and meaning stays.
- **Accepted break:** the user accepts in advance the one compatibility break
  that always-on words bring. A bare word in a new word position, whose name
  is not defined, raised `ReferenceError` and now reads as its own text. A
  defined name still reads its value.
  - Existing assertions that pin exactly that error may move to the `=`
    spelling, which keeps the reference reading, or to the new reading. The
    NUC lists each one.
  - Any other compatibility break or test edit still fails a hard criterion.
- **Evidence:** each quote's dataset, field and code line, with a minimal
  general-purpose program and its actual result under the accepted runtime.
  Never give it an ARC grid.
- **Blockers:** a missing or invalid policy, or any other blocker, stops only
  this NUC. Report it and finish the round, which does not pause for it.

The quote-free NUC is never run against the puzzle. The round's one run is
over, and the datasets keep their quotes until a later invocation
respells them. Its independent strategy update therefore precedes its
outcome, which follows the
[automatic acceptance rule](../../rules/proposals.instructions.md#automatic-acceptance-caller-only)
directly, with the accepted break counting as no failure:

- A failed hard criterion rejects it.
- Otherwise the evaluator's acceptance makes it Accepted, and any other
  decision makes it Automatic-Accepted.
- Without an evaluation result it is Blocked and stays Draft.

Record the outcome with the nuc-proposal skill's caller steps, which commit
and push it. Its words need no solver change. Once it is accepted, list the
quotes it lets the datasets drop as respellings for a later invocation.

## Suggest solver changes

When a dataset or NUC handoff, or an error in the run's log, shows that the
solver would need a change, in its TypeScript or in its agent, describe that
change for the user instead of making it: the files, the change, and the
evidence for it. Base no suggestion on the expected test grid or the
difference from it, and never apply a suggestion within the invocation.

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
the run's result, and never point a worker to it. Follow the existing records,
such as `arc/docs/ARC-NUC-0ca9ddb6.md`:

- The title `# ARC-NUC-<puzzle-id> -- <Name>`, where the name is a few
  title-case words for the transformation, then the records' opening sentence.
- A status table: the puzzle; the instruction dataset, linked with its pair
  and instance counts, or why it is absent or was withdrawn; the output
  canvas; each requested NUC, linked with its outcome and basis, or `None`;
  the solver changes, `None` or suggested and not applied; the solver runs;
  and the date updated, written like `2-Nov-2026`.
- `Puzzle`: the transformation the training pairs show.
- `Gestalt overview`: the puzzle zoomed out to the big picture, as the
  [gestalt requirement](#write-the-dataset) reads it, in five bold-labeled
  points: **Whole grid**, what each input and output grid shows at a glance;
  **Figures**, the figures and groups seen first; **Relations**, how they
  relate to each other or to the canvas; **Change**, how the whole changes
  from input to output; and **World model**, the level of the dataset's
  objects and, when they are finer than the figures seen first, why the big
  picture fell short. Draw it from the training pairs and the handoff's
  big-picture formulation. Every round writes this section, or brings it
  up to date with the current dataset, and leaves earlier models to the
  dataset's history. When no dataset was kept, say so under **World model**
  and give the level the handoff proposed.
- `Dataset`: the objects, their properties, and the rules in a `nuc` block,
  linking the dataset's README paragraph for the rest. When the round
  replaced a dataset, say what changed and why, such as the user's hint.
  Name any form the round added to or removed from the
  [dataset grammar](#keep-the-dataset-grammar).
- A `Decision` section for a requested NUC: the gap, the evidence programs
  and their actual errors, and what the NUC adds. Include the selected
  proposal strategy and whether learning updated, was unscored, or blocked,
  without copying session artifacts or claiming an ARC-derived reward.
- `Runs`: one entry per run, never removed, with its date, command, runtime
  (the accepted revision or the NUC candidate), exit status or timeout,
  difference or error, and elapsed time. Without a run, say that the
  difference is unknown, not zero.
- `Open items`: blockers, open questions, the suggested solver changes, and
  the quotes in the puzzle's dataset that wait for them or for a respelling.

Describe the puzzle and dataset from the training pairs and the agent's
handoff; never read the puzzle's `test` entries for the record. From the run's
output, copy only its exit status, difference or error, and elapsed time,
never a grid or cell. Then [commit and push](#commit-and-push) the record
with the dataset.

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
   primary checkout: `arc/dataset/dataset.<puzzle-id>.json`, its paragraph in
   `arc/README.md`, its entry in `.github/workflows/arc.yml`, the default puzzle
   in `arc/agentic/arc.config.json` while it names this puzzle, `arc/arc.ebnf`
   when the [grammar step](#keep-the-dataset-grammar) changed it,
   `arc/dataset.pdf`,
   regenerated with `bun --no-env-file run dataset:pdf` right before staging,
   and `arc/docs/ARC-NUC-<puzzle-id>.md`. A withdrawn dataset, and the paragraph
   and entry withdrawn with it, stay out. The PDF shows every dataset, so when
   `arc/dataset/` also holds dataset changes this commit leaves out, such as
   another session's, leave the PDF out and report it. When a path also holds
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
round that stopped or paused, with the round's number and what ended it; the
puzzle ID and how it was chosen (given, or the default with both its
measurements), the starting revision, and hint (`null` without one); the
dataset status, `dataset_path` and source puzzle path, the reporting-workflow
path and whether its new entry was retained, withdrawn or left out of a full
list, whether `arc/dataset.pdf` was regenerated and committed, and
the `arc-dataset` agent's use of the hint; the NUC path, allocation
commit, blob, category, evaluator decision, and report path; the solver's
previous and new default puzzle IDs and whether that change was retained or
restored; the run's
command, executable, exit status or timeout, difference or error, and log
paths; the outcome and its basis; the suggested solver changes; the dataset
grammar's forms added or removed, or that it already fit, with the offline
coverage and minimality results; the progress record's path and whether it
was created or updated; the commit's hash,
paths, and push result, or why nothing was committed; and any blockers. Record
the quote check as each quote's dataset, field, code line and result, and the
quote-free NUC with the same fields as a requested NUC, or why there is none.
Use `strategy_learning`, once per requested NUC or once without one, to record
`not_applicable`, `blocked`, `updated`,
`unscored`, or `error`, with its reason; the policy input path/raw pin, trial
ID, selected arm and consumption evidence; rubric/assessment, selection and
evaluator report paths/pins; the verified advisory reward or unscored reason;
the checkpoint path/raw pin when created; and the learning-result path and
retained head path/raw pin for the next round or authorized invocation. Never
substitute the ARC score or proposal outcome for the advisory reward. Use
`null` for anything not measured, including the difference before this
dataset. Report a short summary with both records' paths and the pushed
commit, ending with any suggested solver changes and, in a loop, how many
puzzles are still available.

Then [start the next round](#repeat-the-rounds) in the same turn, since ending
the turn would end the loop. With `--continuous false`, stop instead, without
starting another puzzle or NUC. When a loop ends or pauses, close with the list
of its rounds: each puzzle with its run's result, any NUC's outcome, and its
commit or why there is none, then the solver changes that the rounds suggest.
