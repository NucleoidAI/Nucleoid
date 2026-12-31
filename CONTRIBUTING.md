# Contributing

Thanks to declarative programming, we have a brand-new approach to data and logic. As we are still discovering what we can do with this powerful programming model, please join us with any types of contribution!

## Working on the Rust runtime

The Rust crate is at the repository root.

```console
$ cargo test                  # the whole suite
$ cargo clippy --all-targets -- -D warnings
$ cargo fmt
$ cargo run -- program.nuc    # run a file
$ cargo run                   # or type statements at a prompt
```

Production code follows NASA's Power of 10 rules for safety-critical code,
adapted to Rust in [power-of-ten.instructions.md](.claude/rules/power-of-ten.instructions.md).
That means no panics, bounded recursion and loops, functions of at most 60
lines, source files of at most 500 lines with unit tests in each module's
`tests.rs`, debug assertions for invariants, and checked return values. It also
means no macros, trait objects or function pointers, and zero warnings from
pedantic Clippy and rustdoc. The lints in `src/lib.rs` and `src/main.rs`,
`clippy.toml` and `tests/power_of_ten.rs` enforce them.

It also follows the Rust API Guidelines, Google's Rust Style Guide,
Microsoft's Pragmatic Rust Guidelines and Clippy, ranked below the Power of 10
rules in [rust-guidelines.instructions.md](.claude/rules/rust-guidelines.instructions.md),
which digests them for the crate and records its deliberate divergences.

### What lives where

| path | what it is |
| --- | --- |
| `nucleoid.spec.md` | what the language does. Authoritative — when anything disagrees with it, it wins |
| `dataset/nucleoid.spec.jsonl` | generated specification export, rendered from `nucleoid.spec.md` |
| `dataset/nucleoid.synth.*.jsonl` | canonical synthesized fine-tuning records; not normative runtime tests |
| `arc/dataset/` | ARC instruction examples shared by `arc/static` and `arc/agentic` |
| `dataset/` | JSONL files only; no Markdown mirrors or local dataset card |
| `docs/` | the language reference, as NUC documents in the style of a PEP |
| `docs/README.md` | prose reference; `tests/reference.md` is its executable form |
| `category.pdf` | every NUC by status, category and subcategory; `bun --no-env-file docs/category.ts` generates it from the NUC headers and `docs/category.json` |
| `README.md` | short introduction to the language; its `nuc` blocks run as tests |
| `FEATURES.md` | one section per language feature, with examples that run as tests; new features go here, not in `README.md` |
| `src/` | the runtime |
| `tests/` | executable specification, documentation, dataset, and runtime checks |
| `mcp/` | the MCP server, a package of its own; its guide and hints describe the language, so run `cargo test` there too after a language change |
| `.claude/` | agent instruction index (`CLAUDE.md`), instruction files (`rules/`), custom agents (`agents/`), and skills (`skills/`) shared by Claude Code and GitHub Copilot |
| `.github/copilot-instructions.md` | imports `.claude/CLAUDE.md` for GitHub Copilot |

The ARC project does not keep automated tests, including ARC-related cases in
shared Rust suites. Follow the [ARC testing policy](.claude/rules/arc.instructions.md#no-automated-arc-tests):
use type checking, linting, builds, and manual/offline evaluation instead.
Preserve non-ARC tests, puzzle datasets, and instruction examples. The npm
package `arc/decision-search` is the one exception: `npm test` there runs its
[tests](arc/decision-search/README.md#tests), which must cover 100% of its
sources, and GitHub Actions runs them whenever the package changes.

### Adding a behaviour

Cases are written in Nucleoid, not in Rust. Add one to `nucleoid.spec.md` —
title it with a comment, and end it with `assert(...)` or a `# return:` line:

```text
# Nucleoid keeps a total in step with what it is made of

# subtotal is 10
subtotal = 10

# total is subtotal plus tax
total = subtotal * 1.2

assert(total, 12)
```

`build.rs` turns every case into a test of its own, so there is nothing else to
edit — `cargo test` will show it by name:

```console
$ cargo test --test nucleoid_spec keeps_a_total
test nucleoid::keeps_a_total_in_step_with_what_it_is_made_of ... ok
```

Two rules the suites enforce, both of which fail the build rather than pass
quietly:

- **Every case needs a title of its own.** Tests find their case by title, so a
  repeated title would leave the second case unreachable.
- **Assertions have to actually run.** A case whose `assert` sits in a `catch`
  that never fires proves nothing, so the harness compares how many assertions
  ran against how many the source contains.

### Keeping things in step

`nucleoid.spec.md`, the training records in `dataset/`, `docs/` and the crate
describe the same language. Propagate affected behavior changes to the relevant
records and references in the same change. `cargo test` executes normative
documents, verifies the specification export, and validates standalone training
records. Synthesized programs are not normative runtime tests.

Edit `nucleoid.spec.md`, not its generated JSONL export. Regenerate that export
and its Rust tests from the repository root when the specification changes:

```console
$ UPDATE_DATASET=1 cargo test --test dataset
$ UPDATE_SPEC_TESTS=1 cargo build
```

Maintain synthesized cases directly in their existing JSONL files, without
Markdown source copies. `UPDATE_DATASET` updates only the normative
specification export; it does not rewrite these training records. Each record
has a stable `id`, a `description`, NUC `code`, and a nullable JSON-encoded
`return`. ARC cases are maintained directly, too, in one JSON file per puzzle in
`arc/dataset/`. Each file holds the puzzle's class declaration, rules and output
canvas, and every pair's grids with the masks, implementation and values of its
objects, as the [ARC README](arc/README.md#instruction-datasets) describes.

Keep `dataset/` JSONL-only. Do not recreate `docs/dataset/` or move duplicate
Markdown datasets or dataset cards somewhere else.

### Evaluating a language proposal

Every added or updated `docs/nuc-XXXX.md` is a proposal revision, including
process and documentation-only NUCs. During an agent session, the repository
instructions require a fresh `nuc-proposal` agent followed by an independent
fresh `nuc-evaluate` agent per revision. The proposer drafts and prototypes in
an isolated candidate, preserving behavior, case identities, canonical
assertions, return expectations, and executed assertion coverage. It hands off
the proposal's Git blob revision without deciding acceptance. The evaluator
checks the frozen candidate without rewriting it, measuring tokens only when
the execution-mode policy requires comparison.

The caller pulls first, then allocates a new NUC before its details: it
commits and pushes the Draft document, with its header, category and proposal
details, and the NUC's index rows as `Draft NUC <number> <Title>`. Right before
that commit it pulls again, claims the next number when another NUC already
uses the drafted one, and skips the proposal and starts again when a NUC on
`main` already proposes the same concept. The outcome commit,
`NUC <number> <Title>`, later carries the final version with its code
changes; see the
[allocation step](.claude/skills/nuc-proposal/SKILL.md#allocate-the-nuc-first-caller-only).

In continuous mode, every cycle first completes an abandoned NUC: a Draft
whose latest `Draft NUC <number> <Title>` allocation or
`Resume NUC <number> <Title>` claim is more than 24 hours old. The caller
claims the lowest-numbered one with an empty, pushed
`Resume NUC <number> <Title>` commit, pins that claim, and completes the NUC
like a new one. Only a cycle that finds no such Draft selects a new NUC; see
the
[stale-Draft rule](.claude/skills/nuc-proposal/SKILL.md#pick-up-stale-drafts-first-caller-only).

Outcomes follow the
[automatic acceptance rule](.claude/rules/proposals.instructions.md#automatic-acceptance-caller-only).
A candidate is accepted when it meets three hard criteria: no compile errors
(build, warning-denied Clippy and formatting), the full `cargo test` passing
with every existing test present and unweakened, the
[tests of the MCP server](.claude/rules/proposals.instructions.md#tests-of-the-mcp-server)
in `mcp/` included, and backward compatibility with all accepted syntax and
behavior. It is `Accepted` when every policy check
also passes and `Automatic-Accepted` when one fails, such as a token increase
or an evaluator rejection; the NUC records those policy results. Only a failed
hard criterion rejects a proposal. A program that catches the error of a missing
method, function or name may give another result once a NUC adds it, which is no
compatibility break. A NUC that `/arc-dataset` requests for its
dataset is Accepted on an exact solver match, while the quote-free NUC it
prepares after the run, for quotes its datasets cannot drop, is decided on its
evaluation, with its always-on bare words' one break (an undefined bare word
that raised `ReferenceError` reads as its text) accepted in advance; see the
[ARC-requested proposal rule](.claude/rules/proposals.instructions.md#arc-requested-proposals-caller-only).
A NUC the user requests directly is Accepted when it meets the hard criteria;
see the
[user-requested proposal rule](.claude/rules/proposals.instructions.md#user-requested-proposals-caller-only).

The procedures live in the [proposal skill](.claude/skills/nuc-proposal/SKILL.md)
and [evaluation skill](.claude/skills/nuc-evaluate/SKILL.md), with separate
profiles in `.claude/agents/`. The caller starts both stages; neither agent
delegates to the other. See [NUC 1](docs/nuc-0001.md#proposal-evaluation).

Every NUC has one `Category` header from the extensible
[proposal category registry](docs/nuc-0001.md#proposal-categories), separate
from its `Type` and `Status`. Whenever a category is added, selected, or updated,
ask the user for confirmation before proceeding if its meaning, eligibility,
or proposal assignments are uncertain. Every category addition requires
reviewing all existing proposals and updating those that fit the new category
more accurately, with synchronized category and numerical indexes. Unspecified
enhancements use an equal random draw across the currently eligible categories;
derive eligibility and count from the live registry, not a fixed list or size.
The current six eligible categories each have a one in six chance;
Documentation is not part of that draw.

Language compatibility advances Nucleoid's aspiration to be a superset of
programming languages, not a claim of full compatibility with every language.
It welcomes additive aliases and equivalent familiar source forms, such as
the already accepted `this`/`self` and `=>`/`->`, without requiring reduced or
unchanged lexer-token counts. New token kinds are allowed when appropriate;
every accepted form and meaning remains protected. Classify by primary
purpose, not familiar prior art alone. NUC 1 remains Process/Active with
Category Documentation; registering a category adds no language behavior.

Theorem prover takes Lean as its target language. It covers theorem proving in
Nucleoid, modelled on Lean, and translating Nucleoid programs and rules into
Lean, so that Lean can check them. This is a goal, not a claim that Nucleoid
already proves theorems or writes Lean. Querying or reasoning over a model's own
facts stays Reasoning enhancement, and a Lean spelling of an accepted form is
Language compatibility.

The **token non-regression gate** requires each compared case to use the same
or fewer lexer tokens than its accepted baseline. `/nuc-proposal`
defaults to continuous mode for open-ended requests. A request for one specific
NUC, concrete feature, or particular revision uses single-proposal mode: skip
token comparison, independently evaluate behavior/compatibility/development,
record the outcome, then stop without starting another proposal.

Only continuous cycles use this matrix:

| Category | Token comparison |
| --- | --- |
| Syntax enhancement | Required |
| Runtime features | Required for existing comparable features; skipped for brand-new features or genuinely uncomparable existing features with explicit reason and evidence |
| Utility enhancement | Required |
| Reasoning enhancement | Required |
| Language compatibility | Skipped entirely; additive aliases and equivalent familiar forms may use more lexer tokens |
| Theorem prover | Skipped entirely; Lean's forms tend to be longer than Nucleoid's, and new proof features usually have nothing to be compared with |
| Documentation | Skipped |

These categorical skips are not advisory token scoring or a passing/zero-case
token gate. Single mode still skips first for every category.
All categories and modes retain immutable accepted-corpus baselines,
accepted-source replay, pre-existing case integrity, assertion execution/coverage,
explicit return checks, backward
syntax compatibility, the full `cargo test`, `cargo build --all-targets`,
`cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, and independent
evaluation.
An invalid baseline, bad input, or behavior/compatibility failure never becomes
a successful skip. Missing comparisons still fail a required token gate;
missing artifacts do not establish that a feature is uncomparable.

When required, the gate measures each case from the specification and executable
reference, README, features, and examples. It uses Nucleoid lexer tokens, including
`Newline`, `Indent`, and `Dedent`, excluding `Eof`; it does not measure LLM
tokens, generated Rust, or synthesized training records. Each paired case must
use the same or fewer tokens for the gate to pass. Any increase fails it,
regardless of savings in other cases; that failure is a recorded policy result,
and a candidate meeting the hard criteria is then Automatic-Accepted.

Record the accepted baseline before editing the runtime or executable corpus.
The recorder reads documents from the pinned Git revision and refuses to use
a runtime that differs from it. Use a separate baseline worktree if candidate
runtime edits already exist. `HEAD` is suitable only when it is the accepted
revision, not a commit containing unevaluated candidate changes. A new NUC's
allocation commit, which adds only its Draft document and index rows, is
still the accepted revision, and the proposal pins it. A picked-up Draft pins
its empty claim commit the same way.

Example PowerShell commands, using fresh artifact paths outside the repository:

```powershell
$env:NUC_PROPOSAL_BASE_REF = 'HEAD'
$env:NUC_PROPOSAL_BASELINE = Join-Path $env:TEMP 'nucleoid-nuc-baseline.json'
cargo test --test proposals record_baseline -- --ignored --nocapture
```

After the proposal handoff, the fresh evaluator runs from the frozen candidate
worktree with the same baseline path:

```powershell
$env:NUC_PROPOSAL = 'docs\nuc-0001.md'
$env:NUC_PROPOSAL_MODE = 'single'
$env:NUC_PROPOSAL_REPORT = Join-Path $env:TEMP 'nucleoid-nuc-0001-report.json'
cargo test --test proposals evaluate_proposal -- --ignored --nocapture
```

`NUC_PROPOSAL_MODE` accepts only `continuous` or `single`; omitted means
`continuous` for existing open-ended invocations. Pass `single` explicitly for
one-shot requests and preserve the caller's mode throughout evaluation.
The evaluator reads the actual fenced `Category` header and checks it against
NUC 1's registry; there is no category override or unchecked ignore-failures flag.

For a Runtime features proposal, also set `NUC_PROPOSAL_RUNTIME` to exactly one
of `new_feature`, `existing_comparable`, or `existing_uncomparable`, even in
single mode. The last requires both `NUC_PROPOSAL_RUNTIME_REASON` and
`NUC_PROPOSAL_RUNTIME_EVIDENCE`: nonblank explanations and supporting evidence
for why the existing feature genuinely cannot be compared in accepted syntax.
The independent evaluator verifies that classification and evidence.
Runtime inputs are invalid for other categories; reason/evidence are invalid
for the other runtime branches. Unset inapplicable variables rather than
leaving stale skip inputs.

Baseline and report files are created once and never overwritten. Use fresh
paths for later revisions; keep actual evaluation artifacts in the agent
session workspace. A nonzero exit means that the gate's own decision is rejected
or blocked, not accepted; the caller decides the outcome.
The report records the proposal's Git blob revision, actual mode/category/runtime
applicability and rationale, behavior checks, and `token_check.status`.
For `ran`, it includes the metric and each paired case's `before`, `after`,
and token change. For `skipped`, it includes the skip reason, not measured cases
or zero placeholder counts; this is not a passing token gate.
In continuous mode, Language compatibility reports `language_compatibility` and
Theorem prover reports `theorem_prover`; single mode reports `single_proposal`
instead.
The evaluator does not fix failures or regenerate exports. A repaired,
substantively revised, or rebased candidate needs a fresh agent pair and report.

When token comparison is required, prepare an additional baseline JSON array
for new cases in accepted syntax **before** candidate runtime edits.
Each entry names the case's
destination document (`spec`, `reference`, `readme`, `features`, or `examples`)
and exact title, and contains its accepted-syntax source and optional expected
return.
Each new baseline must contain assertions or an expected return:

```json
[
  {
    "document": "spec",
    "title": "Nucleoid keeps a proposed total",
    "source": "total = (1 + 2)\nassert(total, 3)",
    "expected": null
  }
]
```

Set `NUC_PROPOSAL_EXTRA_BASELINES` to this file before `record_baseline`.
The accepted runtime executes these programs when recording them. The
candidate must contain matching cases and unchanged canonical assertions and
return expectations. Supply the original extra-baseline sources through the
same variable during evaluation, so unchanged legacy programs can be replayed.
Missing required comparisons fail the token gate rather than receiving invented
before-counts.

When comparison is legitimately skipped, genuinely new cases need no
accepted-syntax counterpart, but must execute their assertions or explicit
expected returns with full assertion coverage. Every pre-existing case remains
protected, and every pinned accepted program and supplied extra-baseline program
is replayed under the candidate. Baseline JSON must be valid and match its
pinned corpus; skipping tokens never excuses missing accepted-corpus inputs.

The proposer regenerates affected exports before handoff; the evaluator checks
their consistency without setting either update variable. After an Accepted or
Automatic-Accepted outcome, the caller integrates the unchanged candidate. Leave
rejected candidates out of the accepted runtime;
do not discard someone else's edits. Outcome status/index updates are part of
the evaluation, not triggers for recursively creating more agents. These
instructions apply to agent sessions; there is no background file watcher
or GitHub Actions proposal trigger.

#### Advisory usefulness/cost scoring

The existing Rust `evaluate_proposal` entry point also reports advisory
experience scores. The separate opt-in UCB1 strategy learner below consumes
verified rewards; the scorer's formula and decisions are unchanged. Neither
mechanism trains LLM weights, reweights categories, makes paid calls, or changes
the language/runtime. Scores and learning never change independent acceptance
requirements or the single/continuous token policy.

Before drafting, the **caller**, not the proposer, may create and freeze a
usefulness rubric outside the repository. Its exact JSON schema is:

```json
{
  "criterion_id": "caller-defined-observable-benefit",
  "proposal_path": "docs\\nuc-0001.md",
  "baseline_revision": "<full accepted commit ID>",
  "criterion": "<independently testable benefit requested before drafting>"
}
```

Pin the raw rubric's full Git blob before drafting, preserve it in both
handoffs, and keep the original criterion immutable. For example:

```powershell
$env:NUC_PROPOSAL_RUBRIC = 'C:\session\nuc-rubric.json'
$env:NUC_PROPOSAL_RUBRIC_REVISION = (git --no-pager hash-object --no-filters -- $env:NUC_PROPOSAL_RUBRIC).Trim()
```

After independently checking the frozen candidate, the **evaluator** may
create a new session assessment, never edit the candidate or use the proposer's
self-assessment. This template describes the schema, not actual evidence;
replace placeholders only with independently verified inputs/results:

```json
{
  "criterion_id": "caller-defined-observable-benefit",
  "rubric_revision": "<caller-frozen full rubric Git blob ID>",
  "proposal_path": "docs\\nuc-0001.md",
  "baseline_revision": "<full accepted commit ID>",
  "proposal_revision": "<exact handed-off proposal Git blob ID>",
  "assessor": {
    "role": "independent_evaluator",
    "id": "<independent evaluator/session identity>"
  },
  "checks": {
    "behavior_integrity": {
      "status": "unresolved",
      "reason": "<missing independent behavior/integrity result>"
    },
    "syntax_compatibility": {
      "status": "unresolved",
      "reason": "<missing pinned-source and extra-baseline replay result>"
    },
    "development_suites": {
      "status": "unresolved",
      "reason": "<missing affected-suite commands and results>"
    },
    "formatting": {
      "status": "unresolved",
      "reason": "<missing cargo fmt --check result>"
    },
    "clippy": {
      "status": "unresolved",
      "reason": "<missing warning-denied Clippy result>"
    },
    "export_consistency": {
      "status": "unresolved",
      "reason": "<missing no-regeneration export/dataset consistency result>"
    }
  },
  "usefulness": {
    "status": "unknown",
    "reason": "<criterion not yet independently assessed>"
  }
}
```

- Every check group is required: `passed` and `failed` each require a nonblank
  `evidence` field instead of `reason`; `unresolved` requires a nonblank `reason`.
  Record actual commands/results, not a missing or assumed check. The core
  gate does not run external development suites, formatting or Clippy.
- Usefulness is `demonstrated` or `no_demonstrated_benefit` with nonblank
  `evidence`, or `unknown` with a nonblank `reason`. Judge the frozen criterion
  through independent observations; acceptance, changed lines, extra
  assertions/cases, token skipping and proposer claims do not demonstrate benefit.
- Only `independent_evaluator` is a valid assessor role. Its nonblank ID and
  evidence record provenance, not authentication; the evaluation agent remains
  responsible for genuine independence and truthful evidence.
- The rubric pin, criterion ID, accepted baseline, proposal path and actual
  handed-off proposal blob must match. Either path separator is accepted in
  proposal identities. Input blobs are checked for stability during evaluation.
  Unknown/missing fields, invalid statuses, contradictory status/fields, blank
  evidence, stale bindings and integrity/legacy success claims contradicted by
  gate failures are explicit errors, never successful unscored fallbacks.
- Both inputs must be absolute external `.json` paths. Add the independently
  created assessment to the normal evaluation command's environment:

```powershell
$env:NUC_PROPOSAL_ASSESSMENT = 'C:\session\nuc-assessment.json'
cargo test --test proposals evaluate_proposal -- --ignored --nocapture
```

- The rubric path and original pin are required together; an assessment also
  requires that pinned rubric. Keep all scoring artifacts create-once in the
  session workspace, never overwrite them or put them in the repository.
- Leave all three optional variables unset for legacy evaluation without
  scoring evidence; empty/stale variables are not absence. The gate runs
  normally and explicitly reports unscored usefulness, not zero. A pinned rubric
  without an assessment is also valid and unscored.
- `advisory_score.metric` is `nuc-advisory-usefulness-evaluator-time-v1`.
  `usefulness` reports demonstrated/no-benefit/unscored separately from reward;
  `usefulness_basis` preserves rubric/assessment paths, blobs, criterion,
  assessor and check evidence, while `independent_check_eligibility` is explicit.
- A blocked core result is unscored. A genuine core rejection has base/final
  reward -1 regardless of usefulness; with a passed core, a known independent
  failure likewise earns -1, while unresolved checks remain unscored.
- With a passed core and **all** independent checks passed, demonstrated
  usefulness earns base +1, adjustment `-0.1 * t / (t + 1)` and final reward
  `1 - 0.1 * t / (t + 1)` in `[0.9, 1]`. An independently assessed valid
  no-benefit change stays neutral 0 without a cost adjustment. Missing/unknown
  usefulness stays unscored, with a reason and no fabricated numeric reward.
- `t` is the actual `Instant`-measured `evaluation_time.elapsed_seconds`:
  deterministic evaluator input validation, source loading, legacy/candidate
  checks, and blob stability verification. The report names this scope and
  formula and records the raw seconds even for reported neutral/rejected/
  blocked/unknown states. No report/duration is fabricated on an early error.
- This nondeterministic measurement excludes compilation, external suites/
  Clippy, proposal/model time, score calculation and report writing. It is not
  language runtime performance, total end-to-end proposal cost or API/model
  spending; there is no token-savings bonus or token-skip cost credit.
- The existing top-level `decision` remains the deterministic core gate's
  verdict, **not** the complete independent decision. External failures still
  require Rejected, and unresolved prerequisites still require Blocked under the
  existing process, irrespective of an advisory score. Return both evidence and
  scoring limitations honestly.

#### Reward-driven proposal strategies

The ignored `select_proposal_strategy` and `learn_proposal_strategy` entry
points in `tests/proposals.rs` use `tests/proposals/strategy.rs`. This is a
persisted reward-driven bandit, not just advice logging. It learns an approach
within a caller-confirmed category; it cannot change the requested feature,
uniform category draw, acceptance checks, token policy, or continuation mode.
It uses no new dependencies, runtime features, LLM-weight training or paid calls.

The fixed typed arm registry is ordered:

1. `reuse_first`: prioritize accepted primitives/helpers, then a minimal
   additive implementation of the requested feature.
2. `evidence_first`: start from a concrete unsupported/failing use case or
   counterexample for that feature, then the minimal preserving fix/extension.

Both require the same mandatory baselines and checks. The proposer must
describe how it followed the selected approach in its handoff; a logged but
unused label is not strategy consumption.

**State and receipts.** Before drafting, the caller freezes an external
create-once JSON policy. The exact supported genesis schema is:

```json
{
  "algorithm": "nuc-category-strategy-ucb1-v1",
  "reward_metric": "nuc-advisory-usefulness-evaluator-time-v1",
  "learning_scope": "all_attributed_trials",
  "history": []
}
```

Both single and continuous attributed trials can learn, including explicit
Documentation requests; a single trial never authorizes continuation.
There is no automatic genesis/reset or import of older unassigned reports.
Retain the latest verified checkpoint and all ancestors, receipts, reports,
rubrics and assessments outside the repository.

`select_proposal_strategy` writes this receipt schema before drafting (angle
brackets describe values, not actual observations):

```json
{
  "algorithm": "nuc-category-strategy-ucb1-v1",
  "policy_revision": "<raw full parent policy Git blob ID>",
  "trial_id": "<unique caller-owned trial ID>",
  "proposal_path": "docs\\nuc-0001.md",
  "baseline_revision": "<full accepted commit ID>",
  "category": "Documentation",
  "mode": "single",
  "strategy": "reuse_first"
}
```

All registered categories, including Language compatibility and Theorem prover,
and both modes are typed; old policy histories retain their schema and category
spellings. Each category's history is isolated, and strategy order is stable.
Each category first explores unobserved arms in that order. Thereafter
it maximizes `mean + sqrt(2 * ln(category_trials) / arm_trials)` with
registry-order ties. Raw `r` in `[-1, 1]` is normalized to `(r + 1) / 2`.
Neutral `0` is observed as `0.5`; missing evidence is never a zero observation.
Counts/means are derived from history, not trusted serialized counters.
Counts must remain exactly representable (`<= 2^53 - 1`); all rewards/UCB
values must be finite. Cold start needs no special case or Infinity sentinel.

A nonempty policy keeps the same four top-level fields. Each `history` item
is a strict typed object with:

| Field | Value |
| --- | --- |
| `parent` | `{ "path": <absolute JSON path>, "revision": <raw blob pin> }` of the preceding policy |
| `selection` | `{ "path": <absolute JSON path>, "revision": <raw blob pin>, "input": <complete receipt above> }` |
| `evaluation` | `{ "path": <absolute JSON path>, "revision": <raw blob pin> }` of the already-saved evaluator report |
| `proposal_revision` | Actual final proposal blob from that report |
| `raw_reward` | Verified existing advisory final reward, before bandit normalization |

The full chronological history and exact parent-prefix bindings are validated
on reload. Deduplicate **both** trial ID and actual evaluated proposal blob,
not merely report bytes; a rerun's elapsed time cannot earn a second update.
Unknown algorithm/metric/scope/strategy/category, nonfinite/out-of-range reward,
bad counters, changed artifacts, stale receipts, invalid evidence and mismatched
provenance are explicit errors, never a silent reset or disabled learner.

**Selection command (caller, before drafting).** Start with a genuine
accepted-corpus baseline and a frozen genesis/latest checkpoint. These are
example external paths, not instructions to replace existing artifacts:

```powershell
$env:NUC_PROPOSAL_BASELINE = 'C:\session\accepted-baseline.json'
$env:NUC_PROPOSAL = 'docs\nuc-0001.md'
$env:NUC_PROPOSAL_MODE = 'single'
$env:NUC_STRATEGY_POLICY = 'C:\session\strategy-policy-before.json'
$env:NUC_STRATEGY_POLICY_REVISION = (git --no-pager hash-object --no-filters -- $env:NUC_STRATEGY_POLICY).Trim()
$env:NUC_STRATEGY_TRIAL_ID = 'caller-unique-trial'
$env:NUC_STRATEGY_CATEGORY = 'Documentation'
$env:NUC_STRATEGY_SELECTION = 'C:\session\strategy-selection.json'
Remove-Item Env:NUC_STRATEGY_SELECTION_REVISION,Env:NUC_STRATEGY_CHECKPOINT -ErrorAction SilentlyContinue
cargo test --test proposals select_proposal_strategy -- --ignored --exact --nocapture
$env:NUC_STRATEGY_SELECTION_REVISION = (git --no-pager hash-object --no-filters -- $env:NUC_STRATEGY_SELECTION).Trim()
```

Check command success before pinning/dispatching. A new proposal file need not
exist yet; its repository-relative path, accepted baseline, category and mode
must already be fixed. Preserve the mode/runtime inputs from the normal
evaluation contract; runtime applicability is required for Runtime features.
The command prints the selected arm **and actionable instructions**. Freeze
both pins, give the receipt and approach to the proposer, and require it to
consume them; never select after seeing the candidate.

**Evaluation (independent evaluator).** Preserve these four optional
attribution variables together:

- `NUC_STRATEGY_POLICY`, `NUC_STRATEGY_POLICY_REVISION`
- `NUC_STRATEGY_SELECTION`, `NUC_STRATEGY_SELECTION_REVISION`

They must be all present or all absent. Supplied trial/category hints must
match the receipt; stray selection/update variables without complete
attribution are errors. All artifact inputs are absolute external `.json`
paths, raw pins use `git hash-object --no-filters`, and absent optional
variables are unset rather than empty.

Run the normal `evaluate_proposal` **only after** independent checks and any
assessment. It embeds `strategy_learning.status = "attributed"` and
`inputs.policy` (path/pin), `inputs.selection` (path/pin/receipt), alongside the
actual proposal revision and unchanged advisory score. Legacy invocations
explicitly emit `strategy_learning.status = "not_configured"` and still
evaluate normally. Old reports without this field are unattributed, never
eligible for post-hoc strategy assignment.

**Update (independent evaluator, after reading the saved report).** Verify
the report's final proposal/attribution, existing score, and overall independent
evidence first. A known core or external failure remains Rejected; unresolved
checks remain Blocked irrespective of reward. Then use the same frozen inputs,
mode and baseline and a fresh checkpoint path:

```powershell
$env:NUC_PROPOSAL_REPORT_REVISION = (git --no-pager hash-object --no-filters -- $env:NUC_PROPOSAL_REPORT).Trim()
$env:NUC_STRATEGY_CHECKPOINT = 'C:\session\strategy-policy-after.json'
cargo test --test proposals learn_proposal_strategy -- --ignored --exact --nocapture
```

This command reads the pinned already-existing report; it does not rerun
`evaluate_proposal`, accept self-reported reward, or create a circular
report/checkpoint hash. It revalidates receipt/parent, actual final proposal,
report policy/verdict consistency, scoring artifacts/evidence, and the existing
score formula/metric/scope. Only positive floating calculations allow a bounded
two-`f64::EPSILON` absolute decimal JSON round-trip tolerance; neutral/rejection
and metadata are exact. It creates **one new policy checkpoint** for a genuinely
scored attributed outcome, never overwrites an old file, and prints its path/pin.

Blocked/unscored outcomes print `Unscored(reason)` with **no output checkpoint**
and no trial increment. Unattributed legacy reports with no configured inputs
print `Unattributed`; supplying attribution for one is an error. Positive/neutral
rewards need all independent checks passed. Genuine core rejection or known
external failure uses the existing -1; unknown usefulness cannot hide a known
failure. Learning never changes that score or the core/overall decisions.

**Future selection (caller, only for a separately authorized next trial).**
After a successful update, retain its printed path/pin as the next head:

```powershell
$env:NUC_STRATEGY_POLICY = $env:NUC_STRATEGY_CHECKPOINT
$env:NUC_STRATEGY_POLICY_REVISION = (git --no-pager hash-object --no-filters -- $env:NUC_STRATEGY_POLICY).Trim()
Remove-Item Env:NUC_STRATEGY_SELECTION_REVISION,Env:NUC_STRATEGY_CHECKPOINT -ErrorAction SilentlyContinue
```

Then fix the next trial's fresh baseline/path/mode/category/ID, use a **new**
selection output path, and run the selection command before drafting. If
learning skipped, retain the previous head instead of inventing an update.
Single-proposal mode stops; this example does not authorize another proposal.

This is an immutable **single-owner** session chain, not a global/concurrent
head lock: a caller must not fork old state or race writers. Hashes detect
changes, not evaluator authentication or wall-clock pre-draft timing. Do not
claim protection against forged evaluator identities or an owner deliberately
forking history. Cold start, sparse category samples, noisy partial timing and
rubric/reward proxies limit conclusions. Controlled regressions demonstrate
exploration, reward-dependent choice, persistence and provenance; they do not
measure live-learning success or improved proposal quality. This bandit does
not implement LLM-weight training or full multi-step reinforcement learning.

**ARC caller integration.** `/arc-dataset` requires this existing learner
for every NUC it requests, including the quote-free NUC it prepares after a
run; generic NUC invocations remain opt-in.
Supply `--strategy-policy <absolute-json-path>` before any trailing `--hint`,
or reuse the caller's latest retained session head. For a new chain, explicitly
supply the genesis schema above; a resumed chain needs its latest checkpoint
and all ancestors/evidence. A genesis is never created or reset automatically.
Missing/invalid policy state blocks the NUC before its drafting. For a
requested NUC it also ends the round, without a solver run, and a
[continuous](.claude/skills/arc-dataset/SKILL.md#repeat-the-rounds) invocation,
the default, goes on with another puzzle. The supplied policy starts only the
first trial; every later round continues from the retained head.
A dataset-only invocation has no bandit trial.

The [ARC caller](.claude/skills/arc-dataset/nuc.md#learn-the-nuc-proposal-strategy)
freezes a language-level usefulness rubric and selects before dispatching the
proposer. Its independent evaluator scores and updates before the ARC run,
using the unchanged reward contract. The caller persists the returned head
and all provenance artifacts for the next separately authorized NUC. ARC
answers, scores, timeouts and eventual acceptance never become rewards.

## Declarative Runtime Environment

Nucleoid records declarative statements in a dependency graph and re-evaluates
them when their inputs change. Programs describe relationships to maintain
rather than the sequence of updates needed to maintain them.

Learn more at [nucleoid.com/docs/runtime](https://nucleoid.com/docs/runtime/)

## Join our [Thinkers Club](https://github.com/NucleoidJS/Nucleoid/discussions/categories/thinkers-club)

If you have an opinion, you are already a philosopher. We are working on brand-new approach to data and logic. Come join us in [discussions](https://github.com/NucleoidJS/Nucleoid/discussions/categories/thinkers-club).

[![Nobel](https://cdn.nucleoid.com/media/nobel.png)](https://github.com/NucleoidJS/Nucleoid/discussions/categories/thinkers-club)

### Pinned Discussions

[![Discussion 25](https://cdn.nucleoid.com/media/discussion-25x500.png)](https://github.com/NucleoidJS/Nucleoid/discussions/25)
[![Discussion 26](https://cdn.nucleoid.com/media/discussion-26x500.png)](https://github.com/NucleoidJS/Nucleoid/discussions/26)
[![Discussion 28](https://cdn.nucleoid.com/media/discussion-28x500.png)](https://github.com/NucleoidJS/Nucleoid/discussions/28)

## Code of Conduct

Please read our [Code of Conduct](https://github.com/NucleoidJS/Nucleoid/blob/main/CODE_OF_CONDUCT.md)
