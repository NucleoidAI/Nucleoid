---
applyTo: "**"
---

# Language proposals

Every added or updated `docs/nuc-XXXX.md` requires a fresh `nuc-proposal`
agent followed by a separate fresh `nuc-evaluate` agent for that revision,
including process-only changes. Follow their profiles in `.claude/agents/`,
their respective `SKILL.md` files in `.claude/skills/`, and the process in
`docs/nuc-0001.md`.

The proposal agent drafts and prototypes; it cannot decide acceptance. The
evaluation agent independently checks the frozen handoff and measures tokens
when required by the execution-mode policy; it cannot rewrite the candidate.
Only the caller orchestrates the two stages and decides the outcome under the
[automatic acceptance rule](#automatic-acceptance-caller-only): every proposal
that compiles, passes every test and stays backward compatible is accepted,
whatever the policy checks found, and those policy results are recorded in its
documentation.

Record an immutable accepted-syntax baseline before rewriting the runtime or
executable documents. Evaluate each proposal in its own candidate worktree;
do not reuse agents or combine pending proposals. Preserve case identities,
canonical assertions, expected results, and executed assertion coverage.
When token comparison is required, new cases need behavior-equivalent
accepted-syntax baselines. A legitimate skip permits genuinely new behavior
without a counterpart, but still executes assertions/explicit expected returns
and verifies coverage. Pre-existing cases and legacy syntax stay protected.

`tests/proposals.rs` counts tokens with the runtime lexer, including layout
markers and excluding `Eof`. When required, the token policy passes only if
every paired case uses the same or fewer tokens; any increase fails it,
regardless of savings elsewhere, and missing required comparisons fail it too.
A failed token policy is a recorded policy result, not a rejection. All modes
require valid immutable accepted-corpus inputs and behavior/integrity,
compatibility, and development checks.
Keep reports in the session workspace and do not apply rejected candidates.
Evaluation outcome metadata does not recursively trigger another agent.

## Automatic acceptance (caller only)

Every NUC is accepted when its frozen candidate meets all three **hard
criteria**, regardless of the policy checks (the evaluator's overall decision,
the token non-regression gate, counterpart fairness, independent behavior
findings, advisory scores and an ARC solver run). The independent evaluator
verifies them and reports each one explicitly, and the caller re-checks them
on the integrated tree before committing:

1. **No compile errors.** `cargo build --all-targets` succeeds, and so does the
   warning-denied `cargo clippy --all-targets -- -D warnings` that the
   repository treats as a build error; `cargo fmt --check` passes.
2. **Every test passes.** The full `cargo test` passes on the candidate: every
   existing test is present, unweakened and passing, including the core gate's
   replay of pinned accepted sources and supplied extra baselines, and every
   new test passes. Never edit an existing test's assertions, pinned
   diagnostics or sealed case bytes to make a candidate pass; count-only pins
   that follow from added cases may change. The tests of the MCP server in
   `mcp/` belong to this criterion, under
   [their own rule](#tests-of-the-mcp-server).
3. **Always backward compatible.** Every input the accepted parser accepts,
   including forms that fail at run time, keeps its parse and behavior; every
   pre-existing case keeps its identity, canonical assertions, expected return
   and executed coverage; and no accepted output changes. Only inputs that were
   errors at the accepted revision may change, as the proposal documents.
   That includes a program that catches the error of a missing method, function
   or name which the NUC adds. The program no longer gets that error, so its
   result and state may change: `try: 5.toFixed(1) catch: "no"` gave `"no"`
   until NUC 285 and gives `"5.0"` since. By the user's decision that is no
   break, and the NUC lists it under Backwards Compatibility. The decision
   covers no other caught error, such as the one that an existing method raises
   for a wrong argument.

Then decide:

- **Accepted:** the hard criteria pass and every policy check passes (the
  evaluator's overall decision is Accepted, or an
  [ARC-requested](#arc-requested-proposals-caller-only) or
  [user-requested](#user-requested-proposals-caller-only) basis applies).
- **Automatic-Accepted:** the hard criteria pass but a policy check failed. This
  adds the status `Automatic-Accepted` to NUC 1's status list. It is an accepted
  status: integrate the unchanged frozen candidate exactly as for Accepted, and
  its behavior becomes accepted language behavior.
- **Rejected:** any hard criterion fails. Record the failing criterion as the
  reason under the [rejection workflow](#record-rejected-outcomes-caller-only).
- **Blocked:** a prerequisite is missing, so the hard criteria cannot be
  verified; the NUC stays Draft and a `/nuc-proposal` cycle pauses.

Record the policy results in the documentation of every Accepted and
Automatic-Accepted NUC: in its Evaluation section, the evaluator's overall
decision and findings, the token check status with per-case counts when it ran,
any ARC run evidence and the advisory score, plus the hard-criteria evidence.
For Automatic-Accepted, state in the Abstract and in both NUC index entries
(`Automatic-Accepted: <failed policy check>`) which policy check failed, and
repeat it in the outcome commit body. Never repair a candidate in place to meet
a hard criterion; a revision needs a fresh proposal/evaluation pair.

A previously Rejected NUC may be revisited under this rule. Port its isolated
candidate onto the current accepted revision with a fresh single-mode
proposal/evaluation pair and the Rust improvement pass; if the ported candidate
meets every hard criterion, record it Automatic-Accepted (or Accepted when the
new evaluation passes every policy check), keeping its original evaluation and
adding the new one. If a later accepted NUC already implements its behavior,
record it Automatic-Accepted without integrating code and name that NUC. If a
hard criterion fails, for example because accepted tests pin its syntax as an
error, it stays Rejected and the outcome metadata states why. Commit each
revisited NUC separately.

## Tests of the MCP server

The MCP server in `mcp/` is a package of its own, so the `cargo test` at the
repository root does not run its tests. Its guide, hints and notes tell language
models what Nucleoid accepts, and its tests pin those statements against the
runtime. Whenever a candidate changes `src/`, `mcp/`, `Cargo.toml`, `README.md`,
`FEATURES.md`, `docs/README.md` or `docs/examples.md`:

- The proposer, the evaluator and the caller on the integrated tree also run
  `cargo test --no-fail-fast`, the warning-denied
  `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` in `mcp/`.
  They count toward hard criteria 1 and 2, and each report names their result.
- When the candidate makes a statement of the server untrue, such as a hint
  that calls a now accepted form an error, the proposer corrects the guide, hint
  or note and the test that pins it in the same candidate, and the NUC lists
  each one. Only a statement about an input that was an error at the accepted
  revision may change this way. Any other failing test there is a failed hard
  criterion.
- A candidate that changes none of these paths skips the checks, and the report
  says so.

## Advisory usefulness and cost evidence

Follow [NUC 1's advisory scoring policy](../../docs/nuc-0001.md#advisory-usefulness-and-evaluation-cost).
When scoring is requested, the caller freezes a create-once usefulness rubric
outside the repository and pins its full Git blob before drafting. Pass the
unchanged criterion, proposal/baseline binding, path and pin through preparation
and evaluation. The proposer does not assess its own benefit.

After independently checking the frozen candidate, the evaluator may create a
new session assessment binding its identity, criterion ID/rubric blob, accepted
baseline, proposal path and handed-off proposal blob. Require real nonblank
criterion evidence and explicit results/evidence for behavior/integrity, syntax
compatibility, development suites, formatting, Clippy and export consistency.
Known failures or unresolved checks never earn positive reward. Acceptance,
line counts, extra assertions, token skipping and proposer claims do not
demonstrate usefulness. Missing evidence is explicitly unscored, not neutral
zero; malformed/stale/contradictory supplied inputs are errors, never fallbacks.

The existing Rust evaluator measures its deterministic work with `Instant`;
exclude compilation, external checks, proposal/model time and report writing.
Return its raw seconds/scope, usefulness basis, eligibility, formula and
base/adjusted reward or unscored reason. Scoring never changes deterministic
gate results, token applicability or the independent overall decision; preserve
all mode/category/compatibility safeguards. Scoring alone reports experience;
the separate opt-in category-conditioned UCB1 strategy learner below uses the
verified reward without training LLM weights or changing this score formula.

## Reward-driven strategy learning

Follow [NUC 1](../../docs/nuc-0001.md#reward-driven-proposal-strategies) and
the [callable command/schema contract](../../CONTRIBUTING.md#reward-driven-proposal-strategies).
The fixed ordered strategies are `reuse_first` (accepted primitives/helpers
and a minimal additive implementation) and `evidence_first` (a concrete
unsupported/failing case or counterexample, then a minimal preserving
fix/extension). Both keep the requested feature/category and all mandatory
baselines/checks. The learner never reweights categories: unspecified category
selection stays uniform, while explicit requests and mode/stop rules prevail.

When configured, the caller actually runs `select_proposal_strategy` before
drafting/dispatch, using its latest retained immutable policy head or explicit
empty-history genesis. Freeze policy and receipt raw full blob pins, unique
trial ID, proposal path, accepted baseline, category, mode and chosen strategy.
The fresh proposer verifies and executes the selected approach and hands off
concrete consumption evidence and unchanged attribution. Never backfill old
reports, reselect after seeing a candidate, or silently reset invalid state.

The independent evaluator preserves the pinned policy/receipt into the actual
`evaluate_proposal` report. After checking that saved report and the complete
independent outcome, it pins the report and actually invokes the separate
`learn_proposal_strategy` command with a fresh external checkpoint path.
Reports precede checkpoints, avoiding circular hashes or multi-output pretend
success. The existing reward is validated against score/evidence and report
provenance; it is not supplied as a self-reported number.

Only genuinely scored attributed outcomes count: useful with the unchanged
time discount, assessed neutral 0, or known core/external rejection -1.
Blocked/unresolved/unscored/unknown/missing evidence and unattributed outcomes
never increment trials. `all_attributed_trials` includes both modes, even
explicit single Documentation trials; it never authorizes continuation.
Absent learning config is explicitly `not_configured`; partial, malformed,
stale, duplicate or mismatched supplied inputs are errors, never fallbacks.
Deduplicate trial IDs and actual evaluated proposal blobs, not just report
bytes/timing. Preserve all acceptance, token, compatibility and version rules.

The evaluator may write only new external session reports/checkpoints, never
candidate sources or prior artifacts. Return the new checkpoint path/raw pin
or explicit skip/error; the caller retains one head and all ancestors,
receipts, reports and scoring evidence for subsequent validation/selection.
Use that updated head for the next authorized proposal, or keep the old head
on a legitimate skip. A learner error pauses the caller as a process blocker
without changing the already-recorded gate/independent decision.

This is a single-owner immutable checkpoint chain, not concurrent/global-head
protection or cryptographic evaluator authentication/proof of pre-draft timing.
The category-conditioned two-arm bandit is real reward-driven strategy
learning, not LLM-weight training or full multi-step RL. Cold starts, small
samples, rubric/reward proxies and noisy partial timing limit conclusions;
do not claim improved proposal quality from fixtures or one trial.

## Execution mode and token policy

The **token non-regression gate** requires each compared case to use the same
or fewer lexer tokens than its accepted baseline.
`/nuc-proposal` defaults to continuous mode for open-ended requests.
Explicit single-NUC, feature, and revision requests always skip token comparison,
independently evaluate behavior/compatibility/development, record the outcome,
then stop. Preserve the caller's mode through `/nuc-evaluate`; pass
`NUC_PROPOSAL_MODE=single` explicitly. An omitted evaluator mode is `continuous`
for existing open-ended invocations.

Only continuous cycles apply the
[NUC 1 matrix](../../docs/nuc-0001.md#proposal-evaluation):

- Syntax enhancement, Utility enhancement, and Reasoning enhancement: required.
- Runtime features: required for an existing comparable feature; skipped entirely
  for a brand-new feature; skipped for a genuinely uncomparable existing feature
  only with explicit reason and evidence.
- Language compatibility: skipped entirely; additive cross-language aliases and
  equivalent familiar forms may add lexer tokens or new token kinds.
- Theorem prover: skipped entirely; Lean's forms tend to be longer than
  Nucleoid's, and new proof features usually have nothing to be compared with.
- Documentation: skipped.

Language compatibility advances the language-superset aspiration, not a claim
of full compatibility with every language, and Theorem prover sets a goal, not
a claim that Nucleoid already proves theorems or writes Lean. Preserve every
accepted form and meaning. Neither skip is advisory token scoring, a zero-case
comparison, or a passing token gate; single mode still takes precedence. Every
category/mode retains valid immutable baselines, accepted-source replay,
behavior/integrity, syntax compatibility, the full `cargo test`,
`cargo build --all-targets`, warning-denied Clippy, and formatting.

Read the proposal's actual registered Category header. Runtime proposals require
explicit new/existing-comparable/existing-uncomparable applicability, including
in single mode; validate uncomparable reason/evidence independently.
Bad inputs, invalid/corrupt baselines, behavior or syntax failures, and required
token increases never become successful skips. Missing comparisons do not prove
uncomparability. Report the actual mode/category/applicability and whether the
check ran or was skipped with its reason; a skip has no measured-case counts
and is not a passing token gate.

## Enhancement selection

Every NUC, including existing and rejected proposals, has one `Category`
header from the extensible
[category registry](../../docs/nuc-0001.md#proposal-categories).
Keep its category and index entries consistent without changing its `Type`
or status. Only the user adds categories or resolves uncertainty. Whenever a
category is added, selected, or updated, the caller must ask the user for
confirmation before proceeding if its meaning, automatic-selection eligibility,
or proposal assignments are unclear, including during continuous cycles.

Every category addition also triggers a review of all existing NUCs across
every status. Reclassify proposals that fit the new category more accurately,
ask about uncertain moves, and synchronize their headers and both NUC indexes.
Preserve unaffected categories, types, statuses, and historical outcomes;
the normal independent proposal/evaluation requirements still apply.

Follow the caller-owned
[selection rule](../skills/nuc-proposal/SKILL.md#select-an-unspecified-enhancement).
Unspecified enhancements use equal random selection across the registry's
eligible categories, currently Syntax enhancement, Runtime features, Utility
enhancement, Reasoning enhancement, Language compatibility, and Theorem prover.
Derive the eligible set and count from the live registry; the current six
categories each have a one in six chance, not a hard-coded six-way draw.
Documentation is classified but is not automatically selected for a language
enhancement. Explicit feature/category requests still take precedence.

## Detailed proposal workflow

Follow the process in `docs/nuc-0001.md`.
`nucleoid.spec.md` remains authoritative for accepted runtime behavior.

Every added or updated `docs/nuc-XXXX.md` is a proposal revision. Before
finishing an agent task that changes a NUC, launch a fresh `nuc-proposal`
agent and then an independent fresh `nuc-evaluate` agent for each changed
proposal. Do not reuse either agent for another role, proposal, or later
revision. This applies to process and documentation-only NUCs too; they still
undergo independent behavior, integrity, compatibility, and development checks.

Pin the accepted Git revision and record its token baseline before editing
runtime behavior or executable cases. For a new NUC, that revision is its
pushed [allocation](#allocate-new-nucs-first-caller-only), or the pushed claim
of a [picked-up Draft](#pick-up-stale-drafts-first-caller-only). Give the
proposer its requested change, proposal path and confirmed category, execution
mode and runtime applicability with supporting rationale, baseline revision
and immutable JSON artifact, and candidate worktree. When configured, also
supply the pre-draft strategy receipt and policy paths/raw pins, trial
identity and actionable approach.
Use `.claude/agents/nuc-proposal.agent.md` and
`.claude/skills/nuc-proposal/SKILL.md` for drafting, prototyping, equivalent
case rewrites, synchronization, and development checks. It must not run the
acceptance gate or mark the proposal Accepted, Automatic-Accepted or Rejected.

Complete the caller-owned Rust improvement pass, when required, before the
final frozen handoff. After the proposer returns the proposal's Git blob
revision and completed handoff, freeze the candidate and launch the evaluator with that handoff,
baseline, worktree, and a fresh report path. Use
`.claude/agents/nuc-evaluate.agent.md` and
`.claude/skills/nuc-evaluate/SKILL.md`. The evaluator independently runs
checks and `evaluate_proposal`, whose token portion follows the mode/category
policy; it cannot repair sources, regenerate exports,
or change the baseline. It returns the policy decision together with explicit
evidence for each hard criterion; the caller decides the status under the
[automatic acceptance rule](#automatic-acceptance-caller-only), which also
covers [ARC-requested](#arc-requested-proposals-caller-only) and
[user-requested](#user-requested-proposals-caller-only) proposals.

If named custom agents are unavailable, give the corresponding profile,
skill, and inputs to separate fresh general-purpose agents. Neither role
spawns more agents; the caller coordinates the handoff.

Evaluate proposals separately. Agents that rewrite shared files need separate
candidate worktrees; serialize integration of accepted changes. A substantive
revision, repair, or rebase requires a new proposal/evaluation pair. Never
discard another user's changes when rejecting a candidate.

Rewrite the executable source documents, not generated Rust or JSONL. Preserve
case identities, canonical assertions, expected returns, and assertion coverage.
When the gate is required, new cases need behavior-equivalent accepted-syntax
baselines, executed before the candidate runtime is changed. Legitimately
skipped comparisons permit unpaired new behavior, never weakened old cases.
Replay pinned accepted sources and original extra-baseline sources in all modes.

Use `tests/proposals.rs`, not estimates or LLM token usage. It counts the
trimmed case source using the runtime lexer, including `Newline`, `Indent`,
and `Dedent`, excluding only `Eof`. When token comparison is required, every
paired case must use the same or fewer tokens for the token policy to pass. Any
increase fails it, even if other cases save tokens, and missing comparisons
fail it too; the caller records that policy result and applies the automatic
acceptance rule. All modes require passing behavior/integrity, syntax
compatibility, and development checks. Skipping token comparison never
suppresses those failures.

Keep baseline and report artifacts in the session workspace, not the
repository. Report the decision and actual ran/skipped token-check status;
include per-case before/after counts only when comparison ran. Apply
candidate language changes only after an Accepted or Automatic-Accepted
outcome, keeping the specification,
runtime, reference, synthesized sources, and rendered exports synchronized.
Outcome metadata, such as updating a status or index after evaluation, belongs
to that evaluation and must not recursively launch another agent.

## Keep the category summary (caller only)

`category.pdf` at the repository root shows every NUC by status, category and
subcategory, with counts and percentages. `docs/category.ts` generates it from
the `Status` and `Category` headers in `docs/nuc-XXXX.md` and from
`docs/category.json`, which lists each NUC once under a subcategory of its
category. Never edit the PDF by hand.

- **When:** the `/nuc-proposal` caller updates it in every commit that adds a
  NUC or changes a NUC's status or category: each `Draft NUC` allocation and
  each Accepted, Automatic-Accepted or Rejected outcome. A `Resume NUC` claim
  changes neither and stays empty.
- **How:** add a new NUC's number to the subcategory that fits its primary
  purpose, or move the number when its category changes. Then run
  `bun --no-env-file docs/category.ts` in the checkout being committed, and
  stage `category.pdf`, with `docs/category.json` when it changed, along with
  the NUC and its index rows. The script writes nothing and names each NUC that
  is missing, listed twice or listed under another category.
- **Subcategories** are an informal grouping, not part of the
  [category registry](../../docs/nuc-0001.md#proposal-categories). The caller
  chooses one without asking, and adds a subcategory only when none fits.
  Categories themselves stay the user's.
- **After a pull or merge** that changes any NUC, run the script again before
  committing. Resolve a conflict in `docs/category.json` by keeping both sides'
  numbers, and one in `category.pdf` by regenerating it, never by picking a
  side.
- The proposal and evaluation agents leave these files alone. They are outcome
  metadata: updating them needs no evaluation and is part of no candidate.
- When Bun is not available, commit without the PDF, keep
  `docs/category.json` up to date, and report the skipped PDF. It blocks no NUC.

## Allocate new NUCs first (caller only)

- Every `/nuc-proposal` task first pulls under the
  [git synchronization policy](git.instructions.md#pull-first), so it runs
  against the most current remote state.
- The caller drafts a new NUC before its details: `docs/nuc-XXXX.md` with its
  complete header, including `Status: Draft` and the confirmed `Category`,
  and its proposal details, the Abstract and Motivation of the requested
  change, plus its Draft rows in both NUC indexes and its place in the
  [category summary](#keep-the-category-summary-caller-only). It commits only
  those paths as `Draft NUC <number> <Title>` and pushes right after. That commit
  allocates the proposal and its number.
- Right before that commit the caller pulls again. When another NUC already
  uses the drafted number, it claims the next number. When a NUC on `main`,
  whatever its status, already proposes the same concept, it skips the
  proposal, allocates nothing and starts again with a new selection; a
  request that names that concept stops and reports the existing NUC.
- The pushed allocation is the accepted revision the NUC pins: it changes no
  runtime, executable document, test, dataset or export. The proposer then
  completes the draft in the candidate worktree, followed by the usual
  improvement pass, independent evaluation and decision.
- The outcome commit carries the final version: the final proposal with the
  integrated code changes for Accepted or Automatic-Accepted, and only the
  rejection documentation for Rejected. It is a new commit; the pushed
  allocation is never amended.
- The allocation records no outcome and needs no evaluation of its own.
  Revisions of an existing NUC already hold their number and skip it, and a
  Blocked or paused NUC keeps its allocated Draft. The
  [nuc-proposal skill](../skills/nuc-proposal/SKILL.md#allocate-the-nuc-first-caller-only)
  has the steps.

## Pick up stale Drafts first (caller only)

- In continuous mode, every cycle, the first one included, completes an
  abandoned NUC before it drafts a new one. A Draft on `main` is stale when it
  has a pushed `Draft NUC <number> <Title>` allocation and the latest of that
  commit and any `Resume NUC <number> <Title>` claim is more than 24 hours
  old. A Draft without an allocation commit, such as the reference NUCs 2–7
  and 9–11, is never picked up.
- The cycle takes the lowest-numbered stale Draft, keeps its number, title,
  category and requested change, and skips the selection and allocation.
  Right after a pull that confirms the Draft is still stale, it claims it with
  an empty `Resume NUC <number> <Title>` commit that leaves anything staged
  out, and pushes it right away. The pushed claim restarts the 24 hours, so
  concurrent sessions leave the NUC alone.
- The claim is the accepted revision the NUC pins. Fresh agents, baselines
  and a fresh candidate complete it like a new NUC, under the
  [automatic acceptance rule](#automatic-acceptance-caller-only) directly and
  the continuous token policy of its category; the ARC-requested and
  user-requested bases do not carry over.
- Every task working on an allocated NUC renews its claim once the latest
  allocation or claim is 12 hours old, and claims a Blocked or paused NUC
  before resuming it. Another session's claim takes the NUC over only when it
  came more than 24 hours after the task's own; on a takeover, or an outcome
  already on `main`, the task records nothing for that NUC.
- A claim records no outcome and needs no evaluation of its own. The
  [nuc-proposal skill](../skills/nuc-proposal/SKILL.md#pick-up-stale-drafts-first-caller-only)
  has the steps.

## Outcome commit messages (caller only)

- Every commit that records a NUC outcome, Accepted, Automatic-Accepted or
  Rejected, has the subject line `NUC <number> <Title>`, using the proposal's
  `Title` header verbatim, for example `NUC 57 Thin Arrows and Python-Style
  Lambdas`.
- This applies to single and continuous `/nuc-proposal` outcomes, including
  cycles coordinated through `/nuc-evaluate`, NUCs that `/arc-dataset`
  requests and revisited Rejected NUCs.
- Only the `/nuc-proposal` caller makes these commits and pushes each one
  right after it, under the [git synchronization policy](git.instructions.md).
  `/nuc-evaluate` and every worker agent commit and push nothing, and
  `/arc-dataset` commits and pushes only its own ARC changes, separately,
  once each of its rounds is done.
- State the outcome in the body: `Accepted`, `Automatic-Accepted` or
  `Rejected`, its basis, the hard-criteria evidence, every failed policy check
  for Automatic-Accepted, and for a rejection the failing hard criterion that
  the rejection rules below require.

## Record rejected outcomes (caller only)

- When a candidate fails a hard criterion of the [automatic acceptance rule](#automatic-acceptance-caller-only), the coordinating caller must record and commit the rejected proposal documentation and its index/outcome metadata. An evaluator's overall `Rejected` decision alone no longer rejects a NUC whose candidate meets every hard criterion; that NUC is Automatic-Accepted.
- For a new proposal, record `Status: Rejected`, the failing hard criterion as the rejection reason, the evaluator's policy results, actual token-check ran/skipped status (per-case before/after counts only when run), and update its NUC index entries.
- For a rejected revision of an already accepted or active NUC, preserve its accepted text and status; record only the rejected revision's outcome metadata rather than replacing it with the candidate.
- Commit only rejection documentation and directly related index/status metadata, the [category summary](#keep-the-category-summary-caller-only) included. Never apply or commit rejected runtime, executable-document, reference, synthesized-data or generated-export changes. Baseline and report artifacts stay in the session workspace.
- Keep rejected implementation changes isolated in the candidate worktree; do not apply its full diff merely to record the NUC.
- Stage explicit proposal/index paths and use a path-limited commit. Verify the resulting commit contains only the rejection documentation and directly related metadata. Never use repository-wide staging or `git commit -a`, or include unrelated files already staged.
- Preserve unrelated staged and unstaged changes. If the rejection documentation is already committed, verify and report that commit instead of creating an empty duplicate.
- Proposal and evaluation agents must not commit, push or merge; the rejection commit belongs solely to the `/nuc-proposal` caller, the only flow that commits NUC allocations, claims and outcomes, which pulls before committing and pushes right after under the [git synchronization policy](git.instructions.md).

## ARC-requested proposals (caller only)

Each round of `/arc-dataset` may request one NUC when the handoff of its
`arc-dataset` agent requires a Nucleoid enhancement. The command's
`--continuous` flag repeats puzzles, not proposals, so prepare and evaluate the
NUC as a single-proposal request: fresh proposal and evaluation agents, a pinned
baseline, an isolated candidate that changes nothing under `arc/`, the Rust
improvement pass when required, and no token comparison. Hold its outcome until
the puzzle's one solver run against the frozen candidate, as the
[arc-dataset skill](../skills/arc-dataset/SKILL.md) describes, then decide
under the [automatic acceptance rule](#automatic-acceptance-caller-only):

- A failed hard criterion: Rejected, whatever the run shows.
- Otherwise, that run of `agentic` exits with `0`, an exact match: Accepted,
  regardless of the evaluator's decision.
- Otherwise, any other exit status, a timeout at the skill's 30-minute limit,
  or no run: Accepted when the evaluator's overall decision is Accepted, and
  Automatic-Accepted when it is not.
- Hard criteria that cannot be verified: Blocked. The NUC stays Draft, and the
  command's [next round](../skills/arc-dataset/SKILL.md#repeat-the-rounds)
  starts all the same.

This exact-match basis covers only the NUC that the same round requested,
frozen before its run and integrated unchanged; every other NUC follows the
automatic acceptance rule directly. That includes the quote-free NUC that a
round prepares after its run, under the
[arc-dataset skill](../skills/arc-dataset/SKILL.md#propose-quote-free-spellings),
for quotes in `arc/dataset/` that accepted Nucleoid cannot drop: it is
prepared and evaluated like the requested NUC, with the strategy learner, but
never run against the puzzle. Its bare words are always on, and the user
accepts in advance the one compatibility break they bring. A bare word in a
new word position, whose name is not defined, raised `ReferenceError` and now
reads as its own text. Existing assertions that pin exactly that error may
move to the `=` spelling, which keeps the reference reading, or to the new
reading, and the NUC lists each one. That break alone fails no hard
criterion; any other break or test edit still does. Record the basis, the
evaluator's decision
and report, and the run's evidence with the outcome, and never hide the
evaluator's failures. The run is scored once: never rerun it, or revise the
dataset or candidate from its output, to reach a pass. The `/nuc-proposal`
caller steps commit and push that outcome. When the round is done,
`/arc-dataset` commits and pushes its own ARC changes, among them the dataset
and progress record, in a separate commit under the
[arc-dataset skill](../skills/arc-dataset/SKILL.md#commit-and-push).

## User-requested proposals (caller only)

A NUC the user introduces manually, by requesting that specific NUC by number
or path, one concrete feature, or a particular revision, is a single-proposal
request. Prepare and evaluate it as usual: fresh proposal and evaluation
agents, a pinned baseline, an isolated candidate, the Rust improvement pass
when required, and no token comparison. The evaluator also runs the full
`cargo test` suite against the frozen candidate. Then decide under the
[automatic acceptance rule](#automatic-acceptance-caller-only):

- The candidate meets every hard criterion (it compiles without error, every
  existing test and every new test passes, and it is backward compatible):
  Accepted, regardless of the evaluator's decision.
- A failed hard criterion, such as a compile error, a failing or unrun test, or
  a compatibility break: Rejected.
- No evaluation result: Blocked; the NUC stays Draft.

Existing tests are the accepted baseline's suites and executable cases,
including the core gate's replay of pinned accepted sources. They have not
passed when the core gate reports a protected-case issue or the evaluator
finds an existing test removed or weakened. New tests are the cases and
suites the candidate adds.

This user-request basis covers only NUCs the user requested directly, not
those that continuous cycles select or `/arc-dataset` requests; every other
NUC follows the automatic acceptance rule directly. Integrate the frozen
candidate unchanged. Record the basis, the
evaluator's decision, findings and report, and the test results with the
outcome, and never hide the evaluator's failures. Never repair a failing
candidate in place to reach a pass; a revision needs a fresh
proposal/evaluation pair.

## Continuous proposal cycles (caller only)

`/nuc-proposal` defaults to continuous mode for open-ended requests. A request
for one specific NUC, concrete feature, or particular revision uses
single-proposal mode: finish its preparation, independent evaluation, and
outcome recording,
[clear the session's build caches](#clear-build-caches-after-every-outcome-caller-only),
then stop unless the user explicitly requests continuation.
Follow the [execution-mode rule](../skills/nuc-proposal/SKILL.md#choose-execution-mode-caller-only),
including through `/nuc-evaluate`. Do not run the token non-regression gate
for a single-proposal request: that means skipping token comparison,
not independent behavior/integrity, accepted-corpus baseline, compatibility,
development evaluation, or outcome recording.

In continuous mode, after finalizing and committing an `Accepted`,
`Automatic-Accepted` or `Rejected` outcome for a new NUC and clearing that NUC's
build caches, the caller immediately starts a distinct new proposal under
the [continuous-cycle rule](../skills/nuc-proposal/SKILL.md#continue-with-the-next-nuc-caller-only).
Each cycle, the first one included, first
[picks up a stale Draft](#pick-up-stale-drafts-first-caller-only) when one
exists. Run cycles sequentially with fresh agents, baselines, candidate
worktrees and reports, preserving the selection, compatibility and acceptance
requirements.
Only the caller continues; workers stop at their handoffs. This does not
recursively reevaluate the completed NUC's outcome metadata. Stop or pause
under the conditions defined by the skill rather than bypassing a blocker.

Continuous cycles, including those coordinated through `/nuc-evaluate`, do not
request confirmation to record an outcome or start the next NUC. An uncertain
category addition, selection, or update is the exception: workers return it
to the caller, who asks the user for confirmation before proceeding.
Use the existing selection rules and verified inputs;
a rejection is not a reason to interrupt continuation. For other missing
prerequisites or blockers, report them and pause without asking a question.
Never invent baselines, bypass checks or required tool approvals, or ignore
a user stop.

This is an agent-session policy for Claude Code and Copilot, not a filesystem
watcher or GitHub Actions trigger. Do not claim that an edit outside an agent
session launched an agent.

## Clear build caches after every outcome (caller only)

A single-proposal round, including one that `/arc-dataset` requests, ends by
clearing the Cargo build caches the session used, and a continuous cycle of
`/nuc-proposal` by clearing those of the NUC it finished. Neither asks the user,
who authorizes both in advance. Right after the outcome commit is pushed, the
caller deletes the Cargo target directories, each marked by its `CACHEDIR.TAG`,
and reports each one with the space it freed: after a single round every one the
session created, in a continuous cycle those it created for a finished NUC and
no unfinished one still needs. It keeps the primary checkout's `target`, other
sessions' build output, anything still in use, the caches of a Blocked or paused
NUC, and everything that is not build output, such as worktrees, baselines,
reports, receipts and strategy checkpoints. Each NUC of a continuous
`/arc-dataset` is a single round here. The
[nuc-proposal skill](../skills/nuc-proposal/SKILL.md#clear-build-caches-after-every-outcome-caller-only)
has the steps.
