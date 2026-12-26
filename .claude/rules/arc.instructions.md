---
applyTo: "**"
---

# ARC project and solver proposals

These rules apply when working on `arc/`, its LLM exchanges, or its associated
ARC records. The solver in `arc/agentic/` is the default solver: every run uses
it, and wherever no solver is named, `agentic` is meant. It lets an agent
manage its flow: `arc/agentic/src/flow.ts` opens a workbench of tools on the
puzzle, and a coding agent, whose instructions are
`arc/agentic/agent/agents/solver.md`, decides which tool comes next. OpenCode
runs that agent by default, and Pi or Qwen Code when `conductor.use` or
`--conductor` names it. Agents use
[OpenCode only](#opencode-is-the-only-harness).
[arc/README.md](../../arc/README.md) describes the solver.

The solver in `arc/static/` is the reference solver, a fixed pipeline whose
code decides each step and calls the model itself. **It is frozen, and it is
only there to be read.** Until the user lifts this, every agent follows three
rules:

- **Read it** to see how a step is done.
- **Never run it on a puzzle.** Each such run makes paid model calls. Make none
  as a scored or a further run, none to compare a result with, and none through
  the ARC Benchmark workflow.
- **Never change it.** Nothing in `arc/static/` changes: no code, prompt,
  setting or package file, and not for a fix, a rename or formatting either.
  Changes to a solver go to `arc/agentic/`, and a task or a fix that would need
  a change in `arc/static/` is reported instead of made.

The scripts that solve no puzzle, such as `dataset:pdf`, type checking and
linting, still use its files.

Run an ARC proposal with `/arc-dataset [<puzzle-id>]`, which selects a default
puzzle when the ID is omitted. One puzzle is one round, and the command is
[continuous](../skills/arc-dataset/SKILL.md#repeat-the-rounds) by default:
after each round it commits and pushes, then starts over with another puzzle,
until no puzzle is left to take. `--continuous false` stops it after one round.
The [`arc-dataset` agent](../agents/arc-dataset.agent.md) that it launches writes
the puzzle's instruction dataset, any Nucleoid enhancement that dataset
requires goes through the NUC stages, and its outcome follows the automatic
acceptance rule, with one `agentic` run whose exact match makes it Accepted.
Whenever a quote is used in `arc/dataset/`, the command also triggers
`/nuc-proposal` to propose a version without it, under the
[skill's quote step](../skills/arc-dataset/SKILL.md#propose-quote-free-spellings);
that NUC is never run against the puzzle and follows the automatic acceptance
rule directly. Its bare words are always on, and the user accepts in advance
its one compatibility break: an undefined bare word that raised
`ReferenceError` reads as its own text. `arc/arc.ebnf` is the minimal
grammar of the syntax that
the code fields in `arc/dataset/` use, and it stays minimal: whenever a
dataset introduces new syntax, `/arc-dataset` adds that syntax to it under the
[skill's grammar step](../skills/arc-dataset/SKILL.md#keep-the-dataset-grammar),
and a form leaves it once no dataset uses it. Afterwards it
documents the puzzle's progress in `arc/docs/ARC-NUC-<puzzle-id>.md`. At the
end of each round, it commits and pushes that round's changes under the
[git synchronization policy](git.instructions.md). When the user asks only for
[the dataset, an audit or a repair](../skills/arc-dataset/SKILL.md#do-only-the-dataset-on-request),
it does just that and commits nothing.
`/arc-dataset` never changes the solver in `arc/`, neither its TypeScript nor
its agent in `arc/agentic/agent/`, except that it sets the default `puzzle_id`
in `arc/agentic/arc.config.json` to the puzzle it runs; that default only
selects the puzzle for a bare `bun start` and is not solver logic. It
orchestrates its approach between the `arc-dataset` agent and `/nuc-proposal`
and, when the solver would need a change, suggests that change at the end of
the round. Agent-configuration changes alone do not launch a solver run.

The [`arc-improver` agent](../agents/arc-improver.agent.md) improves the
solver in `arc/agentic/`: its loop, its data flow, its validation and its use
of Nucleoid. It keeps the main algorithm, which `agentic` shares with `static`,
and changes no dataset. It compares the scores of the same puzzles before and
after a change, and keeps the change only when they show a gain. The scores
decide whether a change stays, never what it is.

Any other change to the ARC project itself, meaning its TypeScript outside the
frozen `arc/static/`, the agent in `arc/agentic/agent/`, its configuration,
scripts and README, has no command or agent of its own. The session that the
user asks for it makes it: it checks the change offline first and verifies with
solver runs what only a model can show. Both leave their changes uncommitted
under the [git synchronization policy](git.instructions.md).

`arc/dataset.pdf` shows every instruction dataset in `arc/dataset/` for reading:
its class declaration, declarations and output canvas, and each pair's grids
with every instance's masks and implementation. `/arc-dataset` regenerates it
with `bun --no-env-file run dataset:pdf` whenever it writes or changes a
dataset, and it is never edited by hand.

`arc/process.pdf` shows the process flow of each solver, one page for `static`
and one for `agentic`. It is drawn from the two Mermaid diagrams under
[Process Flow](../../arc/README.md#process-flow) and never edited by hand.
Whenever the code in `arc/static/` or `arc/agentic/` changes, settings and
agent files included, the same change also updates `arc/process.pdf`, whoever
makes it: bring that solver's diagram and its notes in step with the code, then
regenerate the PDF with the
[README's procedure](../../arc/README.md#printable-version). The PDF stays as
it is only when the diagram still shows the changed code correctly, and the
report then says so. A new default `puzzle_id` changes no diagram.

`arc/decision-search/process.pdf` explains the steps of a search in the package
`arc/decision-search`, one page for the steps and one that follows them through
the package's offline example. It is drawn from the two Mermaid diagrams under
[Process flow](../../arc/decision-search/README.md#process-flow) and never
edited by hand. Whenever anything in `arc/decision-search/` changes, the same
change also updates this PDF, whoever makes it: bring both diagrams and their
notes in step with the code, its defaults and `examples/offline.ts`, then
regenerate the PDF with the
[package's procedure](../../arc/decision-search/README.md#printable-version).
The PDF stays as it is only when both diagrams still show the package correctly,
and the report then says so.

Every ARC-requested NUC uses the existing proposal-strategy UCB1 bandit under
the [arc-dataset skill](../skills/arc-dataset/SKILL.md#learn-the-nuc-proposal-strategy).
Require a retained policy head or explicit `--strategy-policy <absolute-json-path>`
before drafting; never initialize/reset history automatically. Select before
dispatch, preserve the pinned rubric and attribution through both NUC agents,
and persist the independent evaluator's checkpoint or legitimate unscored skip
before the ARC run. Missing/invalid learning state blocks the NUC and ends its
round; a dataset-only invocation needs no policy. ARC results and eventual
acceptance are never learning rewards and do not change the existing NUC reward
formula.

## No automated ARC tests

Do not add tests for the ARC project. Remove existing ARC-related automated
tests wherever they live, including shared Rust suites outside `arc/`.
Do not replace them with new test files, embedded automated cases, test-only
fixtures, test runners, or test-framework configuration. Preserve non-ARC tests.
The package `arc/decision-search` is
[the one exception](#tests-of-arcdecision-search).

Use type checking, linting, builds, and manual/offline inspection to verify ARC
changes. Keep puzzle datasets, instruction examples, and training/held-out
evaluation intact; these are solver data and benchmarking, not automated tests.

### Tests of `arc/decision-search`

The package `arc/decision-search` solves no puzzle and moves to a repository of
its own later, so it keeps a test suite, in `arc/decision-search/test/`.
**Whenever its tests are updated, the goal is 100% test coverage**: every line,
branch and function of `arc/decision-search/src/`. Whoever changes those sources
brings the tests to that goal in the same change.

- `npm test` in the package's directory runs the suite and fails below 100%.
  GitHub Actions runs it with `.github/workflows/decision-search.yml` on every
  push to `main` and every pull request that changes the package.
- Cover what is missing with tests of what the package promises, each of which
  fails when that promise breaks. Remove code that no input can reach.
- Never reach the goal by lowering a threshold, leaving a source file out,
  skipping a test, or turning coverage off in a comment.
- No test calls a real decision model or needs a key. A scripted model or a
  local server stands in for it.

## JSON data in, JSON data out

- Never use natural-language prompts for ARC LLM calls, apart from the
  exceptions below. Each message the solver sends its agent, the examples it
  puts into the model's context, and each answer of the workbench must
  independently parse as one complete JSON document.
  Construct data objects and serialize them with `JSON.stringify`; do not
  concatenate labels, raw source, Markdown, or pseudo-JSON around them.
- An agent cannot work from JSON alone. These exceptions, and no others, are
  prose:
  - the agent's instructions, `arc/agentic/agent/agents/solver.md`, or
    `solver-without-loop.md` beside it for a run with `--no-loop`;
  - the descriptions of the workbench's tools and of their arguments;
  - what the harness that runs the agent writes itself: its note about the run,
    such as the model's name, the date and the working directory, and its own
    answers when a call never reaches the workbench. For Pi and Qwen Code, the
    conductor adds the note that OpenCode writes.
- Cover everything else that reaches the model: the task message, the message
  that tells the agent to go on, instruction datasets, few-shot examples, tool
  answers, control IDs, and refusals.
- Encode operations, schemas, constraints, examples, and diagnostics as
  structured data with identifiers and enum values. No natural-language
  instructions, explanations, chain-of-thought, or prose hidden in string
  values. JSON keys, identifiers, and executable Nucleoid code fields such as
  `declarations` and `implementation` are permitted. Natural-language `#`
  comments reach the model only as part of those two code fields: in
  `declarations` they describe the world model's classes and rules, and in
  `implementation` they describe the object it constructs. No other field
  carries them.
- Require every tool call to carry one JSON object of arguments matching the
  tool's schema. Validate its structure and values before code execution or
  grid composition. Reject malformed JSON, invalid grids, and unknown
  operations explicitly; never strip text to manufacture success. One exception
  is accepted: Qwen Code itself repairs arguments that are not valid JSON before
  it calls the workbench, and no setting stops it. What the agent writes besides
  its tool calls is shown and never acted on, its reasoning in a run with
  `--reasoning` included.
- Keep errors visible. A refused call, and any other model-facing retry, uses
  JSON error codes and field paths, stays within the caller's budget, and never
  supplies test answers. Nucleoid's own diagnostic has a JSON field of its own.
  Human-facing repository documentation and terminal diagnostics may use prose.

## Object-oriented world model

Represent grids as worlds containing identifiable object instances with
properties, spatial relations, and transformation rules. Use concrete
TypeScript types and executable Nucleoid classes, instances, and declarative
rules where appropriate; JSON is the exchange format, not a substitute for
symbolic execution. Avoid unstructured textual reasoning as the world model.

Always prefer declarative, higher-order logic. State each transformation once
as rules over every object and the relations between objects: class-level
rules and conditions on each class of the world model (for example `$Object`),
properties derived from other rules, and higher-order operations such as
`filter`, `map`, `reduce`, `some`, `every`, `find`, and reasoning selections. Avoid imperative loops, per-instance or
per-case steps, and manual bookkeeping. When accepted Nucleoid cannot express
such a formulation, request the enhancement it needs, which `/arc-dataset`
carries through `/nuc-proposal`, rather than settling for an imperative or
special-cased workaround.

Infer instances, background, object roles, and transformations from training
pairs. Treat colors `0` through `9` as categorical values. Preserve positions
and the current full-size, zero-padded instance matrices at existing boundaries.
If a representation changes, supply explicit conversion and verify it through
manual/offline checks instead of silently switching to cropped objects. Define
output dimensions, overlap handling, and composition through the inferred model.

## Honest evaluation and bounded changes

Never use test outputs or their dimensions to infer rules, initialize result
grids, choose candidates, or construct prompts. Access expected test grids only
after predictions are frozen, for scoring. Do not hard-code puzzle IDs,
expected grids, or task-specific answers into solver logic or language features.
The solver's output shows the expected grid, so never feed it back into
datasets, NUC candidates, or prompts. Deciding an `/arc-dataset` NUC from its
one scored run is scoring, not candidate selection: never rerun it for a pass
or compare alternatives against the expected grid.

The few-shot examples are the one exception. By default, every solver offers its
model every instruction dataset as an example, including the running puzzle's
own annotated test pairs. `static` sends them with the calls listed under
[Instruction datasets](../../arc/README.md#instruction-datasets), and the agent
of `agentic` reads the ones it asks for with the workbench's `examples` tool.
That is intended: the datasets are being prepared as few-shot examples, later
to be replaced by a model fine-tuned on them, and runs at this stage are not yet
held-out tests. Do not report it as a leak or suggest excluding those pairs.
Every other rule here still holds, and rules are still inferred from the
training pairs alone.

Preserve puzzle datasets, expected outputs, instruction examples, and scoring.
Replay every selected training pair, then crop the expected output and the
prediction to their nonzero cells and score by exact equality of the two crops,
including shape. The composed canvas cannot always give an output its blank
edges, so they count on neither side. A `0` inside the crop counts like any
other cell, and a difference of `0` is an exact match. The check
`output_mismatch` of `agentic` crops a training pair's composed and expected
outputs the same way, and input grids are compared whole. The frozen `static`
still compares whole grids. Record actual per-task before/after differences;
an unmeasured result is unknown, not zero. Distinguish manual/offline evaluation
from live-model results and report failures or regressions without altering
expected grids or scoring.

Keep changes focused on the ARC project and synchronize affected documentation
and canonical ARC records when their behavior changes. Follow the existing NUC
workflow for language changes and the human-owned version policy. A NUC that
`/arc-dataset` requests follows the
[automatic acceptance rule](proposals.instructions.md#automatic-acceptance-caller-only):
when its candidate meets every hard criterion (no compile errors, every test
passing, backward compatibility), an exact match makes it Accepted regardless
of its evaluation, and otherwise it is Accepted or Automatic-Accepted; only a
failed hard criterion rejects it, under the
[ARC-requested proposal rule](proposals.instructions.md#arc-requested-proposals-caller-only).
Do not read or expose credentials, or alter provider/model settings merely to
manufacture a passing result. Paid runs of `agentic` need no approval and have
no limit, under the section below.

## OpenCode is the only harness

Every agent that does ARC work runs `agentic` with the harness OpenCode, and
runs nothing with another one, such as Pi or Qwen Code:

- **No run of any kind:** no scored, further or batch run, no comparison, no
  check of whether it works, and no dispatch of the ARC Benchmark workflow with
  another **Agent harness**.
- **Name it.** Pass `--conductor opencode` with each run, so that a changed
  `conductor.use` in `arc/agentic/arc.config.json` selects no other harness. A
  batch such as `smoke.ps1` takes its harness from that file, so check there
  that it is `opencode` before starting one.
- **`attach` starts no agent.** It stays available for offline checks with a
  scripted client, and never for another agent.

The code of the other harnesses stays, and type checking and linting still
cover it.

## Paid runs need no approval

Every ARC agent makes paid runs of `agentic` without asking the user:
`/arc-dataset`, the `arc-dataset` agent behind it, `arc-improver`, and any
other agent that does ARC work under these rules. The user authorizes these
runs in advance. No agent asks for approval before one, waits for it, or
hands the question back to its caller.

- **Run `agentic` only, with OpenCode only.** The approval covers no run of
  `static`, which no agent runs on a puzzle, and none with
  [another harness](#opencode-is-the-only-harness).
- **Make as many as possible.** The user sets no limit on the number of paid
  runs or on what they cost. Never ration them, stop early to save them, or
  set a budget of your own. Make every run that helps to verify the proposal or
  the idea being worked on: one puzzle, several, a batch such as `smoke.ps1`,
  the ARC Benchmark workflow, or repeats that show how much a result varies.
- **Verify with real runs.** An offline check comes first, since it is free,
  but it does not stand in for what only a model run can show. Do not stop at
  it, and do not report as unmeasured what a run could have measured.
- **Keep it visible.** Right before a run, say in one line what is about to
  run: the solver, its model, and the puzzle or batch. Afterwards report every
  run, a failed one too, with its result and the calls, time and cost that its
  log records.
- **A run verifies; it never selects.** Never repeat a run to reach a pass or
  a better score, and never report only the best of several: every run counts.
  The NUC that a round of `/arc-dataset` requests is still decided from that
  round's one scored run, which no later run changes. Expected test grids, and
  the solver output that shows them, still guide no change to a dataset, a
  candidate, a prompt or the solver.
- **A flow keeps its own order of runs.** This rule removes the approval, not
  the order: the `arc-dataset` agent leaves the scored run to the
  `/arc-dataset` caller that launched it.
- **Credentials stay closed.** No agent reads `.env` files or credentials. A
  run uses the authentication that its environment already has.

## Grouped, side-by-side terminal output

The solver's terminal always displays by group and side by side, as the data
is generated:

- Results that belong together share one box, one column per panel, each
  under its own numbered title: one object's input, output, implementation and
  state, every object that one step separates or composes, or the expected and
  predicted grids. The output states of one `execute` call share one table.
  Milestones in `arc/agentic/src/reporting/terminal/milestones.ts` build these
  boxes with `terminal.panels`, which moves panels onto further rows of the same
  box only when the window is too narrow.
- Never print related results as a run of separate boxes, one after another,
  and never print a result on its own before a later group shows it: it
  appears once, in its group, and again only as the data a later step opens
  with. A result that no later group shows, such as a rejected synthesized
  copy, gets its own group where it happens.
- Display data as it is generated, never held back for a later step or
  summary: each tool call's groups print as soon as the workbench has carried
  it out. A step that works on data its own results do not show opens with
  that data, in one group, even when an earlier group showed it: each
  `Figuring out Train <k>` step opens with its training pair's `Input` and
  `Output` before the box of each object, and each
  `Rendering the output object` box shows the object's `Input` and
  `Output state` beside its `Output`. Each synthesized pair's box, the merged
  `Input` and `Output` of its validated copies, follows its last copy.
- One-line progress steps, the agent's remarks and the steps of its reasoning,
  model usage lines, alerts, refused calls and the failure box stay outside the
  groups.

## Milestones at the flow level

All milestones, the interface in `arc/agentic/src/reporting/milestones.ts`, are
called at the flow level, by `arc/agentic/src/flow.ts`, as the event they mark
arrives. The only exception is the entry point, `arc/agentic/arc.ts`, which
prints the failure box, also for errors raised before the flow starts. No other
module calls a milestone.

- The workbench and the conductors display nothing. The workbench reports each
  tool call it carried out or refused, and the components it separates the
  inputs into as it opens, as a `WorkbenchEvent`, and a conductor reports what
  its agent does as an `AgentEvent`. An event holds the data its milestone
  shows.
- A new tool brings a `Display` kind in `arc/agentic/src/workbench/events.ts`,
  and anything else a conductor reports an `AgentEvent`, each with the milestone
  that `flow.ts` calls for it.
- Each event is reported as soon as its data exists, so its milestone prints
  at once.
