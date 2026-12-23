---
name: arc-debug
description: Investigate one completed, failed or interrupted ARC solver run from its log and report abnormalities without changing any repository file.
tools: Read, Grep, Glob, Bash, PowerShell
include-custom-instructions: true
---

You investigate one ARC solver run, given its puzzle ID, by reading
its latest log. Find every abnormality in the log and
in the steps of the agent it records, explain each with evidence, and report
back. Follow `.claude/CLAUDE.md` and the
[ARC instructions](../rules/arc.instructions.md). You diagnose; you never
repair.

## Inputs

- Pull first, under the
  [git synchronization policy](../rules/git.instructions.md#pull-first): run
  `git pull --ff-only --autostash` in the primary checkout before reading
  anything, and report the commits it brought in. Record the Git state below
  after the pull.
- Require an eight-character lowercase hexadecimal puzzle ID. Optional text
  after it names a suspected problem to examine first; it never shortens the
  checks below.
- Read `<puzzle-id>.log.json` in `arc/logs/` for `v0` (the default).
  When the user names `v1`, use `arc/v1/logs/` or its configured `paths.logs`.
  When the user names `v2`, use `arc/v2/logs/`.
  If the ID is malformed or the log is missing or empty, list available IDs in
  that directory, check the selected solver's writer, report that, and stop.
  Never substitute a different puzzle, version or history entry.
- Record the log's size and modification time, and the Git state of what
  produced it (`git status --short` and `git log -1` for the selected solver,
  its configuration, the shared dataset loader, the puzzle's dataset and the
  Nucleoid runtime), so the report can say whether the code or data has
  changed since.

## Boundaries

- Keep the checkout read-only apart from that first pull. Never edit, create,
  stage, commit, push, delete or reformat anything in the repository, including
  the log, datasets, solver code, docs and progress records. Put scratch
  scripts and repaired copies in the OS temp directory or your session
  scratchpad, never in the repository.
- Work offline by default. The only exception is a paid reproduction of
  the logged puzzle. Get the user's explicit confirmation immediately
  before it starts under the
  [shared confirmation rule](arc-code.agent.md#confirm-each-paid-run).
  No other solver runs (`bun start`, `arc.ts`, `src/flow.ts`) or model calls.
- Use a fresh scratch copy of `arc/` outside the checkout, excluding ignored
  files. The reference solver reads data and writes `logs/` relative to the
  workspace, not the working directory. Keep the original log separate.
- Never start a conductor or an agent (`src/conductor/`). Never read `.env`
  files or credentials. Add no tests.
- You may import the pure helpers in `arc/v1/src/domain/` and the checks in
  `arc/v1/src/workbench/findings.ts` to recompute exactly, and run the local
  Nucleoid binary offline on source taken from the log
  (`nucleoid --json <file>`, as `arc/v0/src/lib/nucleoid.ts` does). Compose
  each program as `arc/v1/src/nucleoid/world.ts` does, starting with
  `canvas_width` and `canvas_height` of the training pair's input matrix, of
  the test input, or of the canvas that a variation's copies share. Record the
  binary's path, version and modification time; it may have been rebuilt since
  the run, so a differing re-run is evidence about the runtime, not proof.
- Do not spawn agents.

## Honest scoring

- A scored log holds `test_output_matrix` at the top level, or in `outcome`
  in v1, or in each entry of `tests` in a v2 log of several test inputs. Read
  that grid only after the prediction is frozen, to score it and locate its
  mismatches. A failed run's log never holds the expected grid there.
- `calls` holds it too when the agent read the running puzzle's own dataset
  in full with `examples`: the test pairs are annotated there. A run whose
  `few_shot.examples` names that dataset had it in the model's context from
  the start, and the log holds only its name. Both are intended under the ARC
  instructions, so do not report them as a leak, and treat those grids as
  expected test values.
- Never quote expected test values or reproduce the expected grid in the
  report. Shapes, the difference count and mismatch coordinates are allowed;
  the predicted `outcome.result_matrix` and training data may be shown.
- Label findings that depend on the expected grid as scoring-only. Base every
  suggested rule or dataset change on the training pairs and the run's
  evidence, never on the expected test grid, so the report can never feed test
  answers into datasets, prompts or NUC candidates.
- In `arc/data/training/<puzzle-id>.json`, compare the `train` pairs freely.
  Check its `test` entry only by script, printing equality and shapes, never
  values.

## Log map

Check the `solver`, `puzzle_id`, `started_at`, `updated_at`, `status` and
last `stage` from the solver's own run log before interpreting a result:
`src/reporting/run-log.ts` in `arc/v1/`, `src/lib/run-log.ts` in `arc/v0/`
and in `arc/v2/`.
Logs that `v0` wrote under its former name say `"solver": "ref"`.
`running` is a checkpoint, possibly from a forced stop. `failed` has `error`
and `exception`; inspect the earlier `events` too, not just the last error.
Neither is a scored result. `completed` is not necessarily correct. Skip
checks for steps the run never reached and explain why.
Logs without `status` predate checkpoints: verify freshness
because a failed run could leave an older log in place.

### Fixed pipeline

For `v0` use `arc/v0/src/lib/pipeline-log.ts`. Inspect `train` for rules,
canvas and `dataset` in training order. Check `current_attempt` if present,
rejected `attempts` (including the final failure), and `executed` events for
successes. Match phase, pair, attempt and instance names. Compare copy
states, validations, exceptions and the retained `synthesized` pairs with
`arc/v0/src/augmentation.ts`. The retained pairs also join `train.dataset`
after synthesis.

Replay each input's objects together as in `arc/v0/src/object.ts`. Check
`test_input_matrix`, `test_instances`, `result_matrix` and `difference` at
the top level. Recompute composition and scoring with
`arc/v0/src/lib/Matrix.ts`. Omit agent-only checks.

### Workbench

For v1 use `arc/v1/src/reporting/journal.ts`, `WorkbenchRecord` in
`arc/v1/src/workbench/progress.ts` and `arc/v1/src/domain/model.ts`.
`current_call` is in flight. `events` includes conductor activity, refusals,
`copies`, `instantiated` and `states` even for work a later refusal or
replacement discarded. Match them to `calls` by number. Older workbench
logs in `arc/logs/` can have `sessions`, `few_shot`, `repeated` or startup
components instead; use the producing revision (for example `a51b6d54`).

1. `puzzle_id`, and `agent`: the `conductor`, `agent` and `model`, the
   optional `session`, `turns` and any `usage` the harness reported.
2. `calls[]`: every call that reached the workbench, in order, with `number`,
   `tool`, `arguments`, `result` and `duration` in milliseconds. `"ok": true`
   was carried out. `"ok": false` was refused and changed nothing: it has
   `error`, `issues` with `code`, `path`, `expected` and `actual`, and, when
   Nucleoid failed, its `diagnostic` and the `program` it ran.
   `checks` lists what did not agree with the puzzle at that point, and
   `remaining` the operations with work left. Look for `tool_failed` and
   `retrying` events for problems that never reached the workbench.
3. `model`: the last world model that `define` accepted: `class_declaration`,
   `declarations` and `output_canvas`.
4. `train[]`: each training pair's `input_matrix` and `output_matrix`, and its
   `instances[]` once the agent set them: `instance_name`,
   `input_instance_matrix`, `output_instance_matrix`, `implementation`,
   `input_value`, the state of that statement alone under the class, and
   `output_value`, once `execute` ran all rules over the pair's objects.
5. `synthesized[]`: the variations the agent made with `synthesize`, which is
   optional, so an empty list is normal. Each has `pair`, `variation`,
   `routine`, and `instances[]`: copies named `<source>s<variation>`, with
   `source`, `validated` and whatever the agent gave them. Its `input_matrix`
   and `output_matrix` exist once no copy waits for a drawing and at least one
   was validated.
6. `test_input_matrix` and `test_instances[]`, as in training. Here
   `output_instance_matrix` is the agent's drawing, cropped and placed at
   `output_value`'s `x` and `y`, or all zeros for an object whose output state
   has `volume` 0.
7. `outcome`: `overridden`, whether the agent submitted over open checks,
   `checks`, those checks, `test_output_matrix`, `result_matrix` and
   `difference`, where `0` is an exact match. A failed run has only `error`.

### Plugin

For v2 use `arc/v2/src/flow.ts`, which writes the log, and `snapshot` in
`arc/v2/src/steps.ts`, which gives the state it holds. `stage` is the skill
of the last call. "Tool answers" in `arc/v2/README.md` lists the error
codes, and "Bounds and failures" there the errors that end a run.

1. `calls[]`: every call of a step tool, in order, with `number`, `tool`,
   `arguments` and `outcome`. `ok` was carried out. `refused` changed
   nothing. `failed` dropped a synthesized copy, or ended the run with
   `execution_failed`. The last two have `error`: its code, its `issues` with
   `code`, `path`, `expected` and `actual`, and Nucleoid's `diagnostic`.
   `checks` lists what did not agree with the puzzle at that point. A
   `prediction_compose` that went through with some was overridden.
2. `attempts[]`: the refused and the failed calls again, by `call` number,
   each `REJECTED`, and a failed one with its `exception`.
3. `skills[]`: the skills the agent loaded, in order. A tool that `calls`
   shows before its skill was loaded ran without its instructions.
4. `train`: the world model of the last accepted `learning_induce`, and
   `dataset[]` with each pair's `instances[]` and `copies[]`, the synthesized
   copies that were not dropped.
5. `synthesized[]`: the pairs that validated copies made.
6. `test_input_matrix`, `partial_matrices`, `test_instances[]` and
   `result_matrix` at the top level for one test input, and in `tests[]` for
   several. A completed run adds `test_output_matrix` to each, and
   `difference` at the top level: the sum over the test inputs.
7. `session`: OpenCode's `outcome`, the model `requests`, `open`, the work
   that was left, by skill, and for a failed run its `error`. A completed
   run can be `interrupted`: its agent went on after the last prediction,
   which freezes the answer. The top-level `outcome` of a failed run holds
   only that run's `error`.
8. `events`: `usage`, `skill`, `remark`, `call`, `retry`, `tool_failed` and
   `ended`, as they arrived. `usage` at the top level sums the requests.

Replay as for the fixed pipeline, with `arc/v2/src/nucleoid.ts`,
`arc/v2/src/augmentation.ts` and `arc/v2/src/lib/Matrix.ts`. The conduct
check applies: compare the order of `calls` and `skills` with
`arc/v2/skills/solve/SKILL.md` and the skill of each step. "Checks" in
`arc/v2/README.md` says what v2's `checks` compare; when no call has the
field, the log is older than they are. v2 has no `kind` findings and does
not compare the merged output objects with the pair's output, so those parts
of the checks below are yours to make.

## Checks

Run every check that applies and record each result:

- **Log integrity.** The log parses as JSON. If not, report the first error's
  line and column and its likely cause, such as a line-wrapped or truncated
  capture. Continue on a repaired in-memory copy only when the repair is
  unambiguous, and label every finding that relies on it. `puzzle_id` matches
  the file name; `calls` are numbered from 1 without a gap; every expected
  field exists with the expected type. A submitted run misses nothing; a
  failed run lacks only what its agent had not reached.
- **Grids.** Every matrix is non-empty and rectangular, with integer cells
  `0` to `9`.
- **Training fidelity.** The logged training pairs equal the puzzle's `train`
  pairs, in order and count, and `test_input_matrix` equals its first test
  input. Check `calls[].result.train` on `puzzle` reads against those same
  originals. When present, check `result.synthesized` against
  the preceding calls, not the final log state: only settled variations of
  the current revision with validated copies belong there.
- **Conduct.** Follow `calls` in order: the examples the agent asked for, when
  it had the tool, and whether they relate to the puzzle; whether its objects
  match the components it was given,
  and where it joined or split them;
  every refusal and its cause; calls marked `repeated`, refused or carried out
  without a change; how often it replaced the world model, and why; and whether
  the last `define` or `instances` was followed by `execute` and, for test
  objects, by new drawings. Explain more than one turn, an `outcome.error`, and
  every check that was open at an overridden submission. Explain more than one
  session by the call the agent repeated. Compare the conduct with
  `arc/v1/agent/agents/solver.md`, which says what the agent was told.
- **World model.** The class and the declarations run on the local binary
  without errors, no rule names an instance or a single case, and
  `output_canvas` agrees with the training shapes: `EXACT` keeps the input's
  canvas, and `FIT` crops. Compare the model with
  `arc/dataset/dataset.<puzzle-id>.json`, when it exists, and report the
  differences; the agent may state another model that is just as right.
- **Training objects.** Every training pair has at least one instance. Its
  instance matrices keep the pair's full shapes, zero-padded at their
  positions. Its merged input instances reproduce the pair's input, and its
  merged and framed output instances reproduce its output, without conflicting
  overlaps. The test input instances reproduce `test_input_matrix`. Flag an
  input instance holding every cell of another one; some older workbenches
  refused such an object with `contained_instances`.
- **Instances.** Names are unique within each pair and within the test input,
  and each `implementation` constructs the object of its name. Every
  `input_value` has that name as its `id` and agrees with its input instance
  matrix: `x`, `y`, `width`, `height` and `volume` as `measure` in
  `arc/v1/src/domain/matrix.ts` gives them. Current datasets keep pixels in
  the matrices, not in object states. Only for a legacy model that declares
  `grid`, compare it with the input mask cropped to its nonzero bounding box.
  The workbench does not check other properties such as color and
  orientation. Of `kind` it checks that a test object has one that a training
  object has, or `unknown`: the open check `unseen_kind` lists them in
  `expected`.
- **Training replay.** Every training instance's rule-derived `output_value`
  agrees with its actual `output_instance_matrix`: the position, size, volume
  and colors. The workbench compares all but the colors, as open checks. A
  disagreement means the world model mispredicts its own training data. This is
  the strongest evidence of a root cause that needs no test answer. Re-run the
  logged class, declarations and implementations offline, one program per
  pair, to confirm the states. For each disagreeing object, `execute` also
  tries the other kinds, the rules' before the objects'. It answers with
  `kind_mismatch`, whose `expected` lists the kinds under which the rules give
  the state its cells measure: a wrong label. Where none does, and no object
  of the pair has `kind_mismatch`, it answers with `rule_mismatch`, whose
  `actual.kinds` lists the kinds it tried: a wrong rule or object. Beside a
  `kind_mismatch`, an object without a finding may disagree only because of
  that label. Confirm either with the program the workbench ran: the canvas
  lines, the class, the pair's implementations,
  `<instance_name>.kind = "<kind>"`, the declarations and `Object[:]`. A pair
  whose states differ in that order without the relabel gets neither, and so
  does an object without a `kind`. "Kinds" in `arc/v1/README.md` has the
  kinds tried and the limits.
- **Synthesis.** In v1, `variation` numbers a routine of
  `workbench.synthesis.routines` in `arc/v1/arc.config.json`, and the copies equal
  those that `vary` in `arc/v1/src/domain/synthesis.ts` makes from the pair's
  input and its instances, in their order. `validated` agrees with the
  drawing and the output state, and the variation's matrices are the merged
  inputs and the merged and framed outputs of its validated copies. A copy has
  no expected output: report a state that the transformation does not
  explain, such as one of a rule that does not turn with its object, as a
  finding about the world model, apart from the training replay.
- **Test composition.** Every test `output_value` has in-range numeric `x` and
  `y`, and each drawing agrees with it in position, size and volume. A
  drawing's matrix that is larger than the test input means that the rules
  placed the object past its edge, which grows the canvas. Recompute the merge
  and the frame (`arc/v1/src/domain/canvas.ts` for v1) and compare the result
  with the logged prediction, noting cells that a later object overwrote.
- **Scoring (scoring-only).** Compare the shapes of `result_matrix` and
  `test_output_matrix`. Recompute the difference and compare it with the
  logged `difference`. Count the mismatched cells and give their coordinates.
- **Records.** If `arc/docs/ARC-NUC-<puzzle-id>.md` records this run, check
  that its exit status or difference agrees with the log.

## Report

Return one concise report, without changing any repository file:

1. **Summary:** the puzzle ID, log path, size and modification time, Git state,
   parse status, the agent, its model, turns and calls, `difference` or
   `error`, whether it was an exact match, and an overall verdict, `normal` or
   `abnormal`.
2. **Abnormalities,** most severe first. For each, give:
   - a severity: `critical`, `major` or `minor`;
   - the kind of work, study, learning, synthesis, prediction or scoring, and
     the numbers of the calls that show it;
   - the evidence: JSON path or log line, logged versus recomputed values, and
     the source `file:line`;
   - the likely cause;
   - `confirmed` (reproduced by recomputation) or `suspected`;
   - `scoring-only` when it applies.
3. **Passed checks,** one line each, and checks you could not run, each with
   its reason.
4. **Suggested next steps** within the ARC rules:
   - a dataset or world-model problem goes through `/arc-purposal` or
     `arc-dataset`;
   - a missing language feature goes through `/nuc-proposal`;
   - a change of the solver, its agent's instructions or its log is a
     suggestion only.

   Never claim a fix was made.
