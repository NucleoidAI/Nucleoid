# A round that needs a NUC

Most rounds of [`/arc-dataset`](SKILL.md) need no NUC. Read this file in full
when one does, and again after every compaction while it works on the NUC. There
are two cases:

- **The requested NUC.** The dataset handoff returns
  `nucleoid_enhancement_required`.
  [Prepare the enhancement](#prepare-the-requested-enhancement) before the run,
  and [decide its outcome](#decide-the-outcome) after it. A round handles at most
  one such request.
- **The quote-free NUC.** The
  [quote check](SKILL.md#propose-quote-free-spellings) finds a quote that no NUC
  covers. [Prepare it](#prepare-the-quote-free-nuc) after the run.

Each is a single-proposal request. It uses `NUC_PROPOSAL_MODE=single`, its
[build caches are cleared](../nuc-proposal/SKILL.md#clear-build-caches-after-every-outcome-caller-only)
once its outcome is pushed, and it starts no `/nuc-proposal` cycle.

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

If a head is already retained, an explicitly supplied policy must match its path
and pin; never fork an older checkpoint or silently replace/reset history. The
policy supplied with the command starts only the invocation's first NUC: every
later one, in any round, starts from the head retained since, so the supplied
policy is not compared again. A missing policy blocks the requested enhancement
with `strategy_policy_required`, before drafting or a solver run, and
[ends the round](SKILL.md#repeat-the-rounds). Invalid, changed, stale, or
incomplete state does the same: it is a process blocker, not a fallback to
unconfigured learning.

**Before drafting.** After fixing the NUC path, confirmed category, single
mode, runtime applicability, accepted revision and immutable baseline:

- Allocate a unique trial ID and fresh `.json` paths for the selection, rubric,
  assessment, evaluator report, checkpoint, and learning result. All artifacts
  are create-once. Keep them and every policy ancestor outside the repository, in
  a folder that outlives the session and never in a temporary one, because the
  next trial needs all of them.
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

Require the evaluator to save and verify the actual `evaluate_proposal` report,
to pin it, and to actually run the update command under the
[evaluator protocol](../nuc-evaluate/SKILL.md#update-the-attributed-strategy-policy),
which also says what earns a reward. A legitimate unscored result retains the
parent head without an observation or checkpoint. A learner error pauses the
invocation without changing the saved independent decision.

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
   [end the round](SKILL.md#repeat-the-rounds). Otherwise commit and push that
   Draft alone. Pin the pushed allocation as the accepted revision, record its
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

Then [run the puzzle](SKILL.md#run-the-puzzle) with that executable.

## Decide the outcome

Decide the requested NUC under the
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
  move the round's own `dataset_path` and its README entry from the
  primary checkout into the session workspace. Restore any pre-existing
  dataset and entry saved before replacement, without overwriting later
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
for the round's [own commit](SKILL.md#commit-and-push) at its end. Never change
project versions.

## Prepare the quote-free NUC

Prepare one quote-free NUC for all the quotes that the
[quote check](SKILL.md#propose-quote-free-spellings) found not expressible. Use
steps 1 and 2 of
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

## Add the NUC to the record and the report

- **Progress record:** a `Decision` section for a requested NUC gives the gap,
  the evidence programs and their actual errors, and what the NUC adds. Include
  the selected proposal strategy and whether learning updated, was unscored, or
  blocked, without copying session artifacts or claiming an ARC-derived reward.
- **Result record:** the NUC path, allocation commit, blob, category, evaluator
  decision, report path, outcome and its basis, for the requested and for the
  quote-free NUC. `strategy_learning`, once for each NUC, records `blocked`,
  `updated`, `unscored`, or `error`, with its reason; the policy input path/raw
  pin, trial ID, selected arm and consumption evidence; rubric/assessment,
  selection and evaluator report paths/pins; the verified advisory reward or
  unscored reason; the checkpoint path/raw pin when created; and the
  learning-result path and retained head path/raw pin for the next round or
  authorized invocation. Never substitute the ARC score or proposal outcome for
  the advisory reward.
