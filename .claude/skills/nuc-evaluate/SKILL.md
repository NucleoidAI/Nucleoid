---
name: nuc-evaluate
description: Independently evaluate a completed Nucleoid NUC candidate with mandatory behavior/integrity checks and the applicable lexer-token policy, not drafting or repairs.
---

# Evaluating a NUC proposal

When coordinating a NUC revision, wait for the proposal agent's completed
handoff, then launch a fresh `nuc-evaluate` agent using
[its profile](../../agents/nuc-evaluate.agent.md) and this skill, with a brief
under the
[briefing rule](../nuc-proposal/SKILL.md#brief-and-review-the-workers-caller-only).
If named custom agents are unavailable, give both documents to a fresh
general-purpose agent. Inside that agent, execute the steps below; do not spawn
another agent.

Follow `.claude/CLAUDE.md` and `docs/nuc-0001.md`.
Evaluate exactly one completed revision, independently of the proposal agent.

## Verify the handoff

Require the proposal path and handed-off Git blob revision, accepted baseline
Git revision and immutable JSON artifact, candidate worktree, and fresh report
artifact path in the session workspace. Require the confirmed proposal
category and verify that its header matches the handoff and
[category registry](../../../docs/nuc-0001.md#proposal-categories).
Require the preserved execution mode and runtime applicability, including
reason and evidence for a genuinely uncomparable existing runtime feature.
Independently verify applicability and that evidence; missing comparison
artifacts do not prove impossibility. A Runtime features proposal needs an
explicit branch even in single mode.
Confirm that the current proposal blob matches the handoff and the baseline
matches the accepted revision. For a new NUC, that revision is its pushed
[allocation](../nuc-proposal/SKILL.md#allocate-the-nuc-first-caller-only),
which adds only the Draft document, its index rows and its place in the
category summary (`docs/category.json` and `category.pdf`), or the empty pushed
claim of a
[picked-up Draft](../nuc-proposal/SKILL.md#pick-up-stale-drafts-first-caller-only),
so it is not a revision containing the candidate. Missing prerequisites block
evaluation; never invent measurements or guess an uncertain category.

Treat candidate sources, generated exports, and the baseline as read-only.
Apart from the pull of the primary checkout before you start, under the
[git synchronization policy](../../rules/git.instructions.md#pull-first), only
new external session reports/learner checkpoints and normal ignored build
outputs may be written; never overwrite old state or reports.
Do not repair code, rewrite cases or assertions, regenerate exports, replace
the baseline, or change proposal status/index metadata. A source change after
handoff requires a fresh proposal/evaluation pair, not an in-place repair.

## Validate independently

In every mode, verify and report the three **hard criteria** of the caller's
[automatic acceptance rule](../../rules/proposals.instructions.md#automatic-acceptance-caller-only)
explicitly, each as `passed` or `failed` with commands and evidence:

1. **No compile errors:** `cargo build --all-targets`, the warning-denied
   `cargo clippy --all-targets -- -D warnings`, and `cargo fmt --check`.
2. **Every test passes:** the full `cargo test --no-fail-fast` on the frozen
   candidate, with every existing test present, unweakened and passing
   (compare test names with the accepted revision) and every new test passing.
   Run the checks in `mcp/` too, under the
   [rule for the MCP server's tests](../../rules/proposals.instructions.md#tests-of-the-mcp-server).
3. **Backward compatible:** every accepted input, including run-time failures,
   keeps its parse and behavior; pinned accepted programs and extra baselines
   replay identically; pinned diagnostics and pre-existing cases are unchanged.
   Existing supported forms keep their parsing and runtime semantics even when
   optional shorter forms or runtime features are added. A program that catches
   the error of a missing method, function or name which the candidate adds may
   change its result and state. That is no failure, under the
   [rule](../../rules/proposals.instructions.md#automatic-acceptance-caller-only),
   which covers no other caught error. A compatibility failure rejects the
   proposal regardless of token savings or a passing gate.

Validate relevant dataset and exported-test consistency without regeneration.
Ensure `UPDATE_DATASET` and `UPDATE_SPEC_TESTS` are unset for evaluation.
Report failures explicitly rather than editing the candidate to make them pass.

The checked corpus is `nucleoid.spec.md`, `tests/reference.md`, and the
`nuc` blocks in `README.md`, `FEATURES.md` and `docs/examples.md`. Generated Rust and
synthesized training records are not scored.

### Begin with what decides

1. **Start the long runs** in the background: the builds, lints and suites that
   the criteria ask for, and the [core gate](#measure-and-decide). The gate
   replays the pinned accepted programs and the supplied extra baselines in the
   candidate, with their protected assertions, expected returns and executed
   coverage. When it has to wait for your
   [assessment](#assess-advisory-usefulness-optional), start the ignored test
   `replay_accepted_baseline_without_evaluation` in `tests/proposals.rs` first.
   Neither sees printed output, error messages or typed sessions.
2. **Read the change meanwhile.** Ask of each changed place which accepted
   program, typed session or Rust host it could now treat differently, and try
   those at both revisions.
3. **Compare both revisions over many programs:** those of the documents,
   datasets and tests, then a small table of your own, built as the
   [proposal skill](../nuc-proposal/SKILL.md#preserve-syntax-compatibility)
   describes, and after it one run of random programs, which meet what no table
   thought of. Run them as files, typed at the prompt, beside a line in the new
   form and, when the change touches state, in sessions with `.undo`, `.redo`
   and deletions.
4. **Then check what is claimed:** the statements of the NUC and the documents,
   the new tests, and the [counterparts](#judge-the-counterparts).

### Bring each check to an end

- **One clean run answers its question.** Do not ask it again with further
  seeds, sizes or tools. A new question is always allowed: when a place in the
  change calls for another family of programs, run that one, too, however late.
  Size each comparison to end within minutes, for many programs in one process
  that links both revisions.
- **Deliberate faults and cost tables are the proposer's.** Break a rule
  yourself only where you doubt that a new test would notice. Measure time and
  memory once, at growing sizes: what the NUC promises, and what the change
  newly keeps, copies or repeats, even in a program that never uses the feature.
- **A failed hard criterion decides.** Once the frozen binaries show it, shrink
  the program and look once for other breaks of its kind, since each would
  reject the next revision too. Then finish the hard criteria and the core
  gate, leave out what could only change the policy results, and say so.

## Judge the counterparts

When token comparison is required, the core gate measures each new case against
the counterpart that the proposer recorded. Whether that one is fair is yours to
judge, by the rules it was
[written under](../nuc-proposal/SKILL.md#write-the-compared-cases):

1. **Look by hand.** Take the alternatives that the NUC names, and write the few
   that a reader of `docs/README.md` would think of. Do not generate programs,
   and do not search older NUCs for how their cases were judged.
2. **Keep the fair ones.** They keep the facts of the case and pass its
   assertions and expected return at the accepted revision. One that holds a
   result written by hand or hides its work in a template is no counterpart,
   unless the recorded one does the same. Whether one counts that fits only the
   case's own data is open: most evaluations set it aside as another claim, and
   two counted it. Decide that for the case, and give your reason.
3. **Count as the gate does:** your program on as few lines as the accepted
   parser allows, the case as the document has it. Run at the accepted revision,
   `record_baseline` counts the programs that pass.

A fair program with fewer tokens than its case fails the comparison, as if it
had been recorded as the counterpart. One that is only shorter than the recorded
counterpart is noted and changes no result.

## Assess advisory usefulness (optional)

Follow [NUC 1's scoring policy](../../../docs/nuc-0001.md#advisory-usefulness-and-evaluation-cost)
and the [JSON schemas](../../../CONTRIBUTING.md#advisory-usefulnesscost-scoring).
When supplied, require the caller-owned rubric and its full Git blob pin frozen
before drafting. Verify its criterion ID, proposal path, accepted baseline and
original pin; do not replace the criterion after seeing the candidate.

After the independent checks above, you may create a **new session assessment**
outside the repository. This is permitted report writing, not candidate repair.
Bind it to the rubric blob/criterion ID, accepted baseline revision, proposal
path and exact handed-off proposal blob; identify your independent evaluator
session. Record all six check groups (behavior/integrity, syntax compatibility,
development suites, formatting, Clippy, export consistency) as `passed` or
`failed` with actual commands/results, or `unresolved` with a nonblank reason.
The core gate does not run Clippy or external checks. Missing evidence is not
passed; a known failure must be recorded even when usefulness is unknown.

Independently assess the frozen criterion as `demonstrated` or
`no_demonstrated_benefit` with real nonblank observations, or `unknown` with a
reason. Acceptance, changed-line/case/assertion counts, token skipping and
proposer claims are not demonstrated usefulness. Do not copy a proposer's
self-assessment into an independent result. The role/session declaration
records provenance, not cryptographic proof of independence; you remain
responsible for genuine checks and evidence.

Leave optional scoring variables unset when evidence is unavailable; legacy
evaluation remains valid and reports unscored usefulness, not zero. A pinned
rubric alone is also valid and unscored. Supplied malformed, stale, contradictory
or provenance-mismatched inputs must surface explicit errors; never drop them
and retry as a successful unscored fallback. A claim of passed integrity/legacy
checks that contradicts the core gate is an input error, not usable evidence.

For optional strategy learning, require the caller's policy and pre-draft
selection receipt, both raw full blob pins, trial identity and selected
approach consumed by the proposer. Verify their bindings to this
proposal/baseline/category/mode and unchanged policy; never choose a strategy
after reading the candidate or assign an older report to an arm. The original
uniform category selection, explicit requests and token matrix still apply.
All four attribution variables below are required together; partial/invalid
configuration is an error, not `not_configured`. Missing all configuration
means the trial is explicitly unattributed and cannot train a policy.

## Measure and decide

The **token non-regression gate** requires each compared case to use the same
or fewer lexer tokens than its accepted baseline.
Single-proposal requests always skip token comparison, regardless of category.
Only continuous cycles apply the
[NUC 1 matrix](../../../docs/nuc-0001.md#proposal-evaluation):

- Syntax enhancement, Utility enhancement, and Reasoning enhancement: required.
- Runtime features: required for an existing comparable feature; skipped
  entirely for a brand-new feature; skipped for a genuinely uncomparable existing
  feature with explicit reason and evidence.
- Language compatibility: skipped entirely; additive cross-language aliases and
  equivalent familiar forms may add lexer tokens or new token kinds while
  preserving every accepted form and meaning.
- Theorem prover: skipped entirely; Lean's forms tend to be longer than
  Nucleoid's, and new proof features usually have nothing to be compared with.
- Documentation: skipped.

Language compatibility advances a language-superset goal, not an assertion of
existing full compatibility, and Theorem prover sets a goal, not an assertion
that Nucleoid already proves theorems or writes Lean. Their
`language_compatibility` and `theorem_prover` skips are not advisory token
scoring, a zero-case comparison, or a passing token gate. Single mode still
takes precedence with `single_proposal`, regardless of category.
Every category/mode retains accepted-source replay, the full `cargo test`,
build, warning-denied Clippy, formatting, and the other independent checks.

Every mode still requires valid immutable accepted-corpus inputs, behavior,
case integrity, syntax compatibility, development checks, and outcome recording.
When tokens are skipped, genuinely new behavior cases may lack accepted-syntax
counterparts, but must execute assertions or explicit expected returns with
full assertion coverage. Pre-existing identities, canonical assertions, returns,
coverage, and legacy forms remain protected; never invent before-counts.

From the supplied candidate worktree, set:

- `NUC_PROPOSAL_BASELINE` to the supplied immutable baseline.
- `NUC_PROPOSAL` to the repository-relative `docs/nuc-XXXX.md` path.
- `NUC_PROPOSAL_REPORT` to the fresh session report path.
- `NUC_PROPOSAL_MODE` to the caller's `single` or `continuous` mode; explicitly
  use `single` for a one-shot request. Omitted mode defaults to `continuous`
  for existing open-ended invocations, not for explicit single requests.
- For Runtime features, `NUC_PROPOSAL_RUNTIME` to `new_feature`,
  `existing_comparable`, or `existing_uncomparable`; the last also requires
  nonblank `NUC_PROPOSAL_RUNTIME_REASON` and `NUC_PROPOSAL_RUNTIME_EVIDENCE`.
  Unset runtime inputs for other categories and reason/evidence for other
  runtime branches; inconsistent or unknown inputs are errors, not skips.
- `NUC_PROPOSAL_EXTRA_BASELINES` to the original extra-baseline source file
  when the artifact includes additional accepted-syntax cases.
- Optionally, `NUC_PROPOSAL_RUBRIC` to the absolute external session JSON path
  and `NUC_PROPOSAL_RUBRIC_REVISION` to its caller-frozen full Git blob ID
  (`git hash-object --no-filters`). They must be supplied together.
- Optionally, `NUC_PROPOSAL_ASSESSMENT` to your new absolute external assessment
  JSON path; this requires the pinned rubric. Confirm its proposal blob still
  matches the frozen handoff. Unset absent optional variables, not empty strings.
- For configured strategy learning, preserve `NUC_STRATEGY_POLICY`,
  `NUC_STRATEGY_POLICY_REVISION`, `NUC_STRATEGY_SELECTION`, and
  `NUC_STRATEGY_SELECTION_REVISION` from the pre-draft handoff. Use absolute
  external JSON paths and raw `git hash-object --no-filters` pins. Do not create
  a different receipt, change the strategy, or update the policy before this
  evaluation. Any supplied trial/category hints must match the receipt.

Run the deterministic evaluator in every mode; only its token portion is
optional:

```console
cargo test --quiet --test proposals evaluate_proposal -- --ignored --nocapture
```

When comparison is required, the metric is `tokenize(case.source.trim())`
from the runtime lexer, including `Newline`, `Indent`, and `Dedent`, excluding
only `Eof`. It is not an LLM token
count. The gate protects case identities, canonical assertions, expected
returns, and executed assertion coverage.

- **Accepted:** all behavior/integrity and independent checks pass, accepted
  syntax remains backward compatible, no required case or baseline is missing,
  and either the required comparison has every paired case `same`/`less`
  against a [fair counterpart](#judge-the-counterparts) or token checking was
  legitimately skipped under the policy.
- **Rejected:** any case is `more` when token comparison is required, or the
  candidate changes protected assertions/results/coverage, breaks accepted
  syntax compatibility, or fails behavior or development checks.
- **Blocked:** a required baseline or other evaluation prerequisite is absent.

Whether a finding fails a behavior or development check is yours to judge. The
`Automatic-Accepted` rows of the [NUC index](../../../docs/nuc-0000.md) show what
has failed one so far, apart from the counterparts:

- a wrong result, even one that the accepted revision shares, or a result that
  the NUC does not name;
- memory that a small program, or a session that ran before, now uses up;
- changed code that breaks a rule of the repository;
- a new test that cannot pass on every platform of CI, or that pins more than it
  should.

Other evaluations only recorded findings of the same kinds, so this list settles
no case. Judge each finding by what it does, say why it fails a check or is only
recorded, and search older NUCs no further for a standard.

Your decision is the policy result. The caller then applies the
[automatic acceptance rule](../../rules/proposals.instructions.md#automatic-acceptance-caller-only):
a candidate that meets every hard criterion is Accepted or Automatic-Accepted
whatever you decide, and only a failed hard criterion rejects it. Decide from
your own checks as usual, and report the hard criteria separately from the
policy findings so the caller can apply the rule without reinterpreting them.

For an [ARC-requested proposal](../../rules/proposals.instructions.md#arc-requested-proposals-caller-only),
the caller may also rely on an exact ARC match. Decide from your own checks as
usual; do not request, read, or weigh ARC results.

Never offset a required-gate increase with savings elsewhere or decide from an
aggregate. Invalid/corrupt baseline artifacts and bad policy inputs are errors,
never successful skips; no behavior or compatibility failure may be suppressed.
The report records actual mode/category/runtime applicability and rationale,
behavior checks, and `token_check.status`: `ran` includes metric and measured
cases, while `skipped` includes the reason and no measured-case list. A skipped
comparison is not zero measured cases or a passing token gate.
Read the saved report and verify that its proposal revision still matches the
handoff. If no report was produced, state that and the actual error explicitly.

The report's `advisory_score` separately records usefulness status/basis,
input blobs, independent-check eligibility, raw elapsed evaluator seconds and
scope, formula/metric, and reward or explicit unscored reason. A genuine core
rejection scores -1 regardless of usefulness; a blocked core result is unscored.
With a passed core, independent failure scores -1, unresolved checks remain
unscored, and only independently valid demonstrated usefulness earns
`1 - 0.1 * t / (t + 1)` in `[0.9, 1]`; assessed no benefit is neutral 0.
Missing/unknown usefulness is unscored, not zero. There is no token-savings
bonus or token-skip cost credit.

`t` is measured by `Instant` around actual deterministic evaluator work:
input validation, source loading, legacy/candidate checks and blob stability.
It excludes compilation, external suites/Clippy, proposal/model time, score
calculation and report writing. Do not describe this nondeterministic time as
language runtime performance, total proposal cost or model/API spending.
Early infrastructure/input failures produce no fabricated measured report.
The top-level `decision` is still the deterministic core gate's result, not a
replacement for your overall independent decision. External failures still
reject and missing independent prerequisites still block, regardless of score.
Scoring never changes category selection, acceptance or token policy; no
score is itself evidence of trained LLM weights or improved proposal quality.

## Update the attributed strategy policy

Follow [NUC 1](../../../docs/nuc-0001.md#reward-driven-proposal-strategies)
and the [update command contract](../../../CONTRIBUTING.md#reward-driven-proposal-strategies).
After the actual `evaluate_proposal` report is saved, **read and independently
check it**: final handed-off proposal blob, preserved mode/category/runtime,
receipt and policy pins/trial identity, advisory evidence/reward, and overall
independent outcome. A report's core decision never replaces that outcome.
If an early input/infrastructure failure produced no report, return that
blocker without fabricating a reward or checkpoint. Failed or unresolved
external evidence must not be reported as passed.

For a configured, genuinely pre-attributed trial, **actually invoke** the
separate learner after those checks, even in single mode:

```powershell
$env:NUC_PROPOSAL_REPORT_REVISION = (git --no-pager hash-object --no-filters -- $env:NUC_PROPOSAL_REPORT).Trim()
$env:NUC_STRATEGY_CHECKPOINT = '<fresh absolute external session JSON path>'
cargo test --test proposals learn_proposal_strategy -- --ignored --exact --nocapture
```

Use the same pinned parent policy/selection, baseline, proposal and preserved
mode/runtime inputs as evaluation. The report already exists before the
checkpoint; never run evaluation again merely to add attribution or create
self-referential hashes. This command verifies the saved report, actual final
proposal, scoring artifacts/formula and parent/receipt provenance before
writing **one new create-once checkpoint**. Candidate sources and prior
artifacts stay read-only.

Only existing verifier **scored** rewards count: useful with its unchanged
time discount, neutral 0, or genuine core/known external rejection -1.
Blocked/unscored/unknown/missing evidence do not increment trials or create
a checkpoint; record the explicit skip reason and retain the prior head.
Unconfigured/legacy reports remain unattributed; do not invoke an update with
retroactive attribution. Supplied malformed, tampered, stale, duplicate or
mismatched inputs are errors and must be returned, never silently dropped or
retried from empty state. A failed learner command cannot turn a rejected or
blocked proposal into acceptance or erase its already-saved report; pause the
caller on that process blocker.

The scope `all_attributed_trials` includes both single and continuous modes,
without overriding explicit features/categories or authorizing continuation.
This is a category-conditioned two-arm UCB1 bandit, not LLM-weight training or
full multi-step RL. Return the new checkpoint's path/raw blob pin, parent and
receipt/report pins, selected approach and verified raw reward, or an explicit
learning skip/error. Disclose cold-start/sparse/noisy/proxy limitations; no
claim of improved proposal quality follows from controlled tests or one reward.
Pins record provenance, not cryptographic evaluator authentication, proof of
pre-draft timing, or concurrent/global-head protection. The caller retains one
chain head and all immutable artifacts for validation and subsequent selection.

## Return the evidence

Return the proposal and baseline revisions, execution mode, confirmed category,
runtime applicability and rationale, decision, report path, the three hard
criteria with their evidence, independent checks including syntax
compatibility, and actual ran/skipped status with reason. When tokens ran,
include counts of `less`/`same`/`more`; include each increased, missing,
unpaired, invalid or syntax-incompatible case with its before/after counts or
reason. Keep the candidate and baseline unchanged.

Return each finding with the smallest program that shows it, what both revisions
answer, and whether it fails a check or is only recorded. For a failure, name the
files that reproduce it, seeds and scripts included, because the caller checks a
repair with them. State what you did not check. An outcome file that the caller
asks for holds this same evidence as JSON under keys of your own; it has no
schema.

Return the advisory metric/formula, usefulness basis and rubric/assessment
provenance, independent-check eligibility, raw elapsed seconds/scope, and
base/adjusted/final reward or the legitimate unscored reason. Disclose timing
exclusions and missing evidence instead of manufacturing scores.
Include learning configuration/attribution, update/skip/error status, and any
new checkpoint path/raw blob pin so the caller can use it for the next
separately authorized selection. Learning never starts a new proposal itself.
The caller owns integration and status/index updates;
outcome metadata does not trigger another pair. No commits, pushes, or merges.

## Continuous-cycle handoff (caller only)

The evaluation worker stops after returning its evidence. It never records
outcome metadata, commits, integrates a candidate, or starts another cycle.
It completes the configured attributed policy update above before returning;
the caller owns retaining that checkpoint (or old head for a legitimate skip).

The caller preserves the proposal request's
[execution mode](../nuc-proposal/SKILL.md#choose-execution-mode-caller-only).
A single-proposal request does not enter a continuous cycle: finish its normal
evaluation and outcome recording,
[clear the session's build caches](../nuc-proposal/SKILL.md#clear-build-caches-after-every-outcome-caller-only),
then stop without starting another proposal
or running the token non-regression gate (token comparison). Independent
behavior/integrity, accepted-corpus baseline, compatibility, and development
checks still apply.

When `/nuc-evaluate` coordinates an active continuous cycle, it commits and
pushes nothing itself. The
[nuc-proposal caller steps](../nuc-proposal/SKILL.md#name-outcome-commits-caller-only),
the only flow that commits NUC outcomes, record the outcome and commit and
push it. A
`Rejected` outcome, which now requires a failed hard criterion, follows the
[shared rejection workflow](../../rules/proposals.instructions.md#record-rejected-outcomes-caller-only):
its commit holds only the NUC rejection documentation and directly related
index/status metadata, using explicit paths and a path-limited commit.
Verify the committed file list; never apply or commit the rejected candidate's
runtime, executable-document, reference, dataset, or generated-export changes.
Keep implementation changes isolated and preserve unrelated staged and
unstaged work. Baselines and reports remain in the session workspace.

After recording the outcome, follow the
[continuous-cycle rule](../nuc-proposal/SKILL.md#continue-with-the-next-nuc-caller-only)
without requesting confirmation to record outcomes or continue. Before the next
cycle, [reload](../../CLAUDE.md#reload-before-another-round) this skill as well as
that one. For uncertain
category additions, selections, updates, or assignments, workers return the
question to the caller, who asks the user for confirmation under the proposal skill's
[classification rule](../nuc-proposal/SKILL.md#classify-every-proposal).
Otherwise use the existing rules and verified inputs; a missing prerequisite
or other blocker pauses the cycle with an explicit report, not a question
or invented measurement.
Required tool approvals and user stop/pause instructions still apply.
