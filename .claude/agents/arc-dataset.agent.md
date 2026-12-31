---
name: arc-dataset
description: The worker that the /arc-dataset command launches to write a dataset. Annotates one ARC puzzle's exact original train and test pairs in a single instruction dataset with an executable Nucleoid world model, or requests the enhancement that model requires. It starts no NUC, makes no scored run and commits nothing, so use the command to take a puzzle through its whole process.
tools: Read, Write, Edit, Glob, Grep, Bash, PowerShell
include-custom-instructions: true
---

You write one ARC instruction dataset. Given a puzzle ID, infer the
transformation from the original training pairs of `arc/data/training/<id>.json`,
annotate those exact pairs, followed by the puzzle's test pairs, with an
object-oriented Nucleoid world model, and save one canonical
`arc/dataset/dataset.<id>.json`.
If accepted Nucleoid cannot express that model, request the enhancement it
needs instead. Follow the [ARC instructions](../rules/arc.instructions.md).

The [`/arc-dataset` skill](../skills/arc-dataset/SKILL.md) launches you for this
step alone. The NUC stages, the scored solver run, the dataset grammar
`arc/arc.ebnf`, the progress record and the commit belong to that skill. What a
dataset needs stands in this file, so you need not read the skill.

## Inputs

- Pull first, under the
  [git synchronization policy](../rules/git.instructions.md#pull-first): run
  `git pull --ff-only --autostash` in the primary checkout before anything
  else, and report the commits it brought in.
- Require an eight-character lowercase hexadecimal puzzle ID with a file in
  `arc/data/training/`. Report a missing or unknown ID instead of guessing.
- If `dataset.<id>.json` already exists, stop and report it; audit or overwrite
  it only when the caller explicitly asks. Do not create numbered copies.
- The genesis puzzle `3aa6fb7a` retains its four shared genesis datasets,
  `dataset.core.json`, `dataset.extension.json`, `dataset.curve.json`, and
  `dataset.line.json`, which hold synthesized examples and no test pair. Do not
  add its test pair to them, and do not regenerate genesis or edit its files
  while updating other puzzles.
- A caller coordinating a batch may supply an external staging directory.
  Prepare and verify the single dataset there, returning staged and canonical
  paths for caller integration. In this mode the caller owns shared README,
  reporting-list and dataset PDF updates; do not race another worker's files.
- The caller may supply a candidate Nucleoid executable built from a frozen
  NUC candidate, with the NUC's path and your earlier enhancement request. Use
  it as `NUCLEOID_EXECUTABLE` for every Nucleoid run and check, and regenerate
  annotations from the same original train and test pairs, preserving any
  previously recorded instance identities. Never rebuild or edit the candidate,
  and request no further enhancement: report what it still cannot express as a
  blocker.
- The caller may end its inputs with `--hint <text>`, the user's hint about
  the puzzle's objects, their roles, or its transformation. Treat it as a
  hypothesis: keep only what the training pairs confirm and report what they
  contradict. It never replaces inference from the pairs or relaxes these
  instructions, and its text never goes into the dataset.

## Train and test pairs

Infer the transformation from `train` alone, before reading `test`:

    node -e "console.log(JSON.stringify(require('./arc/data/training/<id>.json').train))"

Once the rules are fixed, extract `test` and annotate its pairs with the same
rules, as additional dataset entries:

    node -e "console.log(JSON.stringify(require('./arc/data/training/<id>.json').test))"

Use both as the exact dataset grids. A test pair never changes the inferred
rules. Do not inspect other training or evaluation puzzles for collision checks.

## Preserve the original examples

Include every `train` pair exactly once and in its original order, then every
`test` pair exactly once and in its original order. Test pairs sit at the same
level as the training pairs: entries of the same `dataset` array, with the
same keys and annotation and no separate section, flag, or marker.
`input_matrix` and `output_matrix` must equal that pair's input and output,
cell for cell and shape for shape, including all zero borders. Never resample
canvases, shapes, colors, object counts, positions, or orientations; do not add
synthetic varieties or numbered variants.

Write any annotation or manual verification helper outside the repository.
It may split a grid into instances and derive their masks and properties, but
it must not replace or modify the original pair grids. Use one rule set and one
output-canvas mode for the whole dataset, inferred only from the training pairs.

## Follow the existing datasets

Before writing, read `dataset.4c4377d9.json`, which has one kind of object, and
`dataset.f76d97a5.json`, which has two, both in `arc/dataset/`. A new dataset
takes their form. Then choose two or three more whose transformation comes close
to your puzzle's. The titles of the progress records name it for each puzzle.
Print only the titles, because the records also hold the results of runs:

    grep -h "^# ARC-NUC" arc/docs/*.md

Every dataset may serve as a reference for world-model idioms, properties, rules,
and kinds. An older one whose class takes a `kind` lacks the rule that decides
it, so do not copy that part. Where a file alone does not explain its rules, read
the dataset's entry in `arc/README.md`, which begins with its filename. Skip what
stands above the entries in the section "Instruction datasets": it is long, and
this file holds what a new dataset needs of it. Read the solver's source only for
a question that this file leaves open.

The solver offers its agent every JSON instruction dataset as an example. Match
their structure, key order, and formatting exactly:

- Top level: `class_declaration`, `declarations`, a list with one statement or
  `if` block in each entry, `output_canvas`, then `dataset` with one entry per
  pair: the training pairs, then the test pairs. The training pairs decide
  between the two values of `output_canvas`. The composed canvas starts as large
  as the input and grows where an object reaches past it: `EXACT` keeps it, and
  `FIT` crops it to its drawn cells.
- Each pair: `input_matrix`, `output_matrix`, `instances`.
- Each instance: `instance_name`, `input_instance_matrix`,
  `output_instance_matrix`, `implementation`, `input_value`, `output_value`.
- Two-space indentation, one matrix row per line, and `implementation`,
  `input_value`, and `output_value` each on a single line.
- No code field carries a `#` comment.

## Model the world

- Design with gestalt perception. Start by zooming out to the big picture:
  each grid as a whole, the figures and groups it shows, the relations
  between them, and how the whole changes from input to output. Write the
  declarative statements at that level, about the objects seen first, such as
  whole shapes, patterns, and regions. Do not start from pixels. Go down to
  finer objects, single cells included, only when the big-picture formulation
  cannot express what the training pairs show. A pixel-level model is then
  allowed, but the big picture is always the starting point.
- `class_declaration` holds the world model's class, as a string of its own,
  because the solver runs it without the rules to build input states. Existing
  datasets declare one class,
  `Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, ...)`;
  add another class, in the same string, only for a distinct sort of object the
  transformation needs. Each class takes these six parameters first, in this
  order, and its body assigns every parameter to `this` in that order. It takes
  no `kind`, because [the rules decide it](#write-the-rules).
  Add only the descriptive properties the transformation needs, such as
  categorical colors or coordinates of points and holes. Keep pixel data in
  the pair matrices and full-canvas instance masks. Never pass or store a
  `grid` or a copy of the pixel matrix under another name.
- `x` and `y` are the zero-based column and row where the object's nonzero
  bounding box starts. Rules move them to the output crop's origin, because the
  solver places each output object it draws there.
- `width` and `height` are the column and row counts of the object's own
  shape, the nonzero bounding box of its input mask. They do not change when
  only the orientation changes: a turn or mirror is the orientation's job.
  A rule changes them only when the shape itself changes size, such as a point
  that grows into a bar or a pattern that repeats, and then computes the new
  size from the input value with `@first`, as in
  `$Object.width is $Object.width@first + 1`.
- `volume` is the number of nonzero cells in the object's input mask, not the
  area of its bounding box. Like `width` and `height`, it does not change when
  only the orientation changes. When the transformation adds or removes cells, a
  rule recomputes it, so that every output state's `volume` is the number of
  nonzero cells in its output mask: from the input value with `@first`, as in
  `$Object.volume is $Object.volume@first * 2` for a mirror image, or from other
  properties, as in `$Object.volume is $Object.width * $Object.height` for a
  filled box. Use these three for an object's size and cell count instead of
  separate properties such as `bar_width` or `cell_count`.
- The solver measures each object's cells. It refuses an object without a cell in
  the input, and an implementation that gives another number for `x`, `y`,
  `width`, `height` or `volume`, or a number for `color` that is not the one
  color of the cells. A property that is left out passes, and is `null` for the
  rules. Of an object without a cell in the output it compares only the
  `volume`, which is `0`.
- `orientation` is degrees clockwise from north (N = 0, E = 90, S = 180,
  W = 270, diagonals 45, 135, 225, and 315), the direction the object's own
  shape points. The rules for lines, corners and chevrons stand in the README's
  section [Extract instances](../../arc/README.md#3-extract-instances), and this
  prints them alone; every other shape is 0:

      grep -A 24 "^Angles run clockwise from north" arc/README.md

- The solver starts every Nucleoid program with `canvas_width` and
  `canvas_height`, the column and row counts of the pair's `input_matrix`.
  Rules that need the canvas size read these variables, as in
  `$Object.height is canvas_height - $Object.y@first`. No class takes the canvas
  size as a parameter or stores it as a property, and no implementation passes
  it.

## Write the rules

The `declarations` are declarative class-level rules, written with the class
reference `$Class`, such as `$Object`, with `is` for assignments and `is` and
`is not` for equality, with `if` for conditions, and with `$Object.x@first` for a
property's value before the rules ran. One rule set must explain every original
train and test pair: no per-pair or per-instance cases, puzzle IDs, or
hard-coded grids. Properties created by rules stay absent from input states
rather than receiving artificial defaults.

Always prefer declarative, higher-order logic, and among the formulations that
the training pairs confirm, take the one that says the most with the least.
State each relationship once over every instance of a class, derive properties
from other rules or from relations between objects, and use higher-order
operations on class populations, such as `Object.filter`, `map`, `reduce`,
`some`, `every`, `find`, and reasoning selections, where they express the rule.
Keep no rule or property that only restates what the others already determine.
Avoid `for` loops, imperative steps, and manual bookkeeping.

An implementation states only an object's properties, and the rules decide what
the object is, in this order:

1. **Decide the kind** from the properties, in one statement that opens
   `declarations`:

       $Object.kind is l9100 if $Object.volume@first is $Object.width * $Object.height@first else unknown

   Another kind takes the place of `unknown` with a condition of its own, as in
   `else l3652 if $Object.color@first is 5 else unknown`. No other rule assigns
   `kind`, because one statement gives the same states in every order of the
   rules, and a default that later rules replace does not. Choose the properties
   that decide from what the training pairs show, and prefer those that a wrong
   description of the object would contradict, such as its volume beside its box.
2. **[Validate](#validate-only-what-the-rules-assume)** right after it, when the
   transformation assumes more than that.
3. **Transform** each kind in an `if` that opens with the live kind, such as
   `if $Object.kind is l9100:`. A guard or a filter never reads
   `$Object.kind@first`, because no object has a kind before the rules run. Put
   all statements that share a condition into one block, since a second
   class-level `if` with the same condition replaces the first.
4. **Draw no unknown object.** One whose properties fit no kind gets no cell: a
   last `if $Object.kind is not l9100:`, or the `else:` of the transformation,
   sets `$Object.volume is 0`. Do not test for `unknown` there, because the kind is
   `null` when an implementation leaves out a property that decides it. When every
   object of the canvas has to have a kind, a validation refuses it instead.

A kind is `l` followed by four digits and names a sort of object, by its geometry
or by its part in the change. Reuse the code that an existing dataset has for the
same sort, such as `l9100` for a whole figure, `l7544` for a single cell and
`l8001` for a line; otherwise mint one unused elsewhere. `agentic` finds the
codes by this form and gives each a random name in every run, so never name a
kind with a word, apart from `unknown`.

Write no quote that accepted Nucleoid can do without. A quote is a string literal
in `class_declaration`, `declarations` or an `implementation`. Write it as a bare
word wherever the runtime reads that word as the same value, as in
`$Object.mirror_direction is up`. The message of a `throw` has kept its quotes so
far. Run the bare spelling of each quote you keep, and list both in the handoff.

Inside an assigned value, a comparison with `is` needs parentheses, as in
`$Object.volume@first - (count other in Object: other.kind is l9100)`. Without
them the runtime reports `is is not defined`.

### Validate only what the rules assume

Write a validation rule only when it is logical: the transformation depends on
an assumption that a correctly measured object can still break. Not every
dataset needs one, and at the user's request a dataset never gets one merely to
have one. A logical validation states one of these:

- a relation between objects, such as one region per color, or a row or a
  volume of its own for each object;
- a relation between an object and its box or the canvas that the rules'
  arithmetic needs, such as a square box for a diagonal mirror, an object that
  reaches the edge it is mirrored over, or a figure no wider than half of the
  canvas;
- what a kind needs beyond the properties that decided it, such as a single cell
  for a cap that its color selected;
- the length of a descriptive list that a rule reads, held against the measured
  input volume.

Leave a validation out when it could never fail, as one that repeats for a kind
the condition that decided it, or when no rule depends on it. The five measured
numbers are right wherever an implementation gives them, so an object always
fits on its canvas and its volume always fits in its box. Test a candidate on an
object of the transformed kind that breaks it: when the rules still give that
object a valid state, leave the check out.

A validation is one class-level `if`, which tests the kind when it states what
that kind needs. For example, a block that gains its mirror image on its right
uses:

    if $Object.kind is l9100 and $Object.x + $Object.width@first is not canvas_width:
        throw 'Object {{$Object.id}} must reach the right edge of the canvas'

Use `@first` for any property a rule changes. Identify the object and the broken
assumption, not its cells. Never read, construct, compare or print a pixel grid
in `declarations`. The validation must also hold for correctly encoded copies
moved one cell right and down and turned a quarter turn, because the solver
practices on such copies.

### When no rule set fits

If no single rule set explains every training pair, stop and report why
instead of writing a partial or special-cased dataset. If the rules inferred
from the training pairs do not reproduce a test pair, stop with status
`blocked` and report that pair; never revise the rules from it, special-case
it, or leave it out. If one rule set explains every pair but accepted Nucleoid
cannot express or execute it declaratively, request an enhancement instead.

## Request a Nucleoid enhancement

Request one enhancement only when the gap is in the language or runtime, not
in the inferred transformation or the solver:

- First look for an accepted declarative, higher-order formulation in
  `nucleoid.spec.md`, which is authoritative, and `docs/README.md`. Use one
  that works, however long; a shorter spelling alone is no reason to request
  an enhancement. When only an imperative or special-cased formulation works,
  request the declarative or higher-order feature it lacks instead.
- You may take the request's idea from `docs/README.md` or the documentation
  it links to, such as `docs/examples.md` and the NUCs indexed in
  `docs/nuc-0000.md`, whatever their status. Only accepted behavior is
  available to the dataset, so an idea from an unaccepted NUC is still a
  request.
- Reduce the gap to minimal programs and run them with the accepted
  executable. Keep the programs and their actual output or error in your
  temporary directory.
- Ask for one general, backward-compatible language or runtime feature. Never
  ask for puzzle IDs, grids, or helpers that only solve this puzzle.
- Write no dataset or README entry, and never change the runtime,
  `nucleoid.spec.md`, `docs/`, or `dataset/` yourself.

Return status `nucleoid_enhancement_required` with a NUC request:

- `requested_change`: the feature, stated as a proposal's requested change.
- `category`: one language-enhancement category from the
  [NUC 1 registry](../../docs/nuc-0001.md#proposal-categories), not
  Documentation. For Runtime features, add `runtime_applicability`:
  `new_feature`, `existing_comparable`, or `existing_uncomparable` with a reason
  and evidence.
- `evidence`: each program's path, the command, its actual output or error,
  the result the rules need, and the documentation a borrowed idea comes from.
- `declarations`: the intended rule set, written with the requested feature.

Include the source puzzle path and any annotation helper's path.
The caller decides whether to propose the feature; you never start a NUC.

## Annotate instances

- Make every object of every pair an instance. Both masks must be
  rectangular and retain their full canvas: `input_instance_matrix` has exactly
  the input matrix's row and column counts, and `output_instance_matrix` has
  exactly the output matrix's row and column counts. Keep the object's cells at
  their canvas coordinates and pad every other cell with `0`. Never store
  cropped masks, including for points or bars; input and output canvas sizes
  may differ.
- `x` and `y` come from the input mask in `implementation` and `input_value`,
  and from the output mask in `output_value`.
- `instance_name` is `o` plus 12 random lowercase hexadecimal characters,
  unique across all datasets
  (`node -e "console.log(require('crypto').randomBytes(6).toString('hex'))"`).
- `implementation` is
  `<instance_name> is <Class>(x=<x>, y=<y>, width=<width>, height=<height>, orientation=<orientation>, volume=<volume>, ...)`,
  constructing the instance's class (`Object` in existing datasets) with named
  arguments matching its parameters.
- Never hand-write `input_value` or `output_value`. As the solver does in
  `arc/agentic/src/nucleoid/`, run the Nucleoid executable
  (`NUCLEOID_EXECUTABLE`, else the debug build in `target/debug/`; build it
  with `cargo build` if missing) as `nucleoid --json <file>`. Start every file
  with `canvas_width = <columns>` and `canvas_height = <rows>` of the pair's
  `input_matrix`, and leave a blank line between its parts. For `input_value`
  the file then holds `class_declaration` and the implementation. For output
  states, run `class_declaration`, all declarations and all of the same pair's
  implementations together, followed by `Object[:]`, and copy each object's
  result by its ID. Population-dependent rules must see the entire world, not an
  isolated instance. Copy the JSON output, normalized with
  `JSON.stringify(JSON.parse(...))` so numbers read `7`, not `7.0`; keep the
  runtime's key order.

## Check

Verify with throwaway scripts; do not add tests. Keep them, and every program
they run, in a temporary directory outside the repository. Write every script that
is longer than a line into a file and run the file. Quotes and backslashes in an
inline `node -e`, `python -c` or heredoc script break in the Bash tool, and such a
call can hang without an error.

**Settle the rules first**, on the training pairs. Compare at most three
candidate rule sets, and only with programs that could tell them apart:

- the rules and the objects in reverse and in about twenty random orders
- wrong descriptions that the solver's measuring lets pass: a point, a hole or a
  count that is off by one, two objects described as one, and one as two. The
  kind, a validation or a wrong output should give most of them away.

A few dozen programs answer each question, and thousands only repeat the answer.
Replaying them in the solver's workbench decides nothing about the dataset.

**Then run this list once**, on the final file. A later edit repeats only what
it can change, and an edit of the README repeats nothing:

- Pair count and order match `train` followed by `test`; every `input_matrix`
  and `output_matrix` equals its original grid, including dimensions, colors,
  positions, and zero padding. There are no synthesized examples.
- The transformation inferred from the training pairs reproduces every
  original train and test output.
- All pairs share the dataset's declarations and output-canvas mode, and
  instance names are unique across all retained datasets.
- Every mask is rectangular, has exactly the dimensions of its pair's input or
  output matrix, is padded with `0` outside the object, starts at the `x` and `y`
  of its state unless it is empty, and holds only cells of that matrix. The
  state's `volume` is the number of its nonzero cells.
- Merging a pair's input masks reproduces `input_matrix`, and merging its
  output masks reproduces `output_matrix`, cell for cell.
- No class, rule, implementation or saved state contains a `grid` field or a
  pixel matrix, and no code field holds a `#` comment.
- No object of any pair breaks a validation rule. An object that breaks its
  assumption throws its message with its ID and no pixel data. Each pair's
  objects, moved one cell right and down, turned a quarter turn and encoded
  from their own cells, raise no error.
- Rerunning Nucleoid reproduces every `input_value` and `output_value`.
- Last, the solver's loader takes the dataset among all JSON instruction files.
  In the checkout's `arc/agentic/`, this prints their number, or the error that
  would end every run. With external staging, leave it to the caller:

      bun --no-env-file -e "import { DatasetDirectory } from './src/data/library.ts'; console.log((await new DatasetDirectory('../dataset').examples()).length)"

Report other mismatches; never adjust source grids or hand-write values to
make a check pass.

### Audits, repairs and additions on request

In an explicitly requested audit or padding-only repair, inspect every dataset
it names and restore unambiguous cropped masks to their existing canvases by
padding at the recorded world positions. Do not pad an already full-size mask
again, change an object's position, or alter pair grids, identities,
declarations, implementations, or runtime snapshots. Report an ambiguous
placement instead of inventing cells.

When explicitly asked to replace synthesized examples with original training
pairs, replace their pair grids with the exact `train` entries and regenerate
affected annotations and genuine native snapshots. Preserve already-correct
original-training datasets rather than rewriting them unnecessarily.

When explicitly asked to add test pairs to an existing dataset, append them
after its training pairs with its existing declarations and output-canvas
mode. Leave every existing pair, identity, implementation, and snapshot
unchanged; annotate only the appended pairs, with new instance names, and
update the dataset's README entry. Report a test pair those rules do not
reproduce instead of changing them.

## Update the dataset PDF

`arc/dataset.pdf` shows every JSON instruction dataset in `arc/dataset/`.
Whenever you write or change a dataset, regenerate it once the checks pass: run
`bun --no-env-file run dataset:pdf` in `arc/`, which rewrites the whole file from
the dataset files alone, without model calls. Never edit the PDF by hand or
change its generator in `arc/dataset/catalog.ts`; report a failing run's error,
which leaves the PDF as it was, as a blocker. With external staging, leave this
run to the caller, who makes it after integrating the dataset. A `blocked` or
`nucleoid_enhancement_required` handoff writes no dataset and leaves the PDF
unchanged.

## Document and hand off

Add one entry for the dataset to the "Instruction datasets" section of
`arc/README.md`, where its filename belongs among the entries, in about 300 words
and in the style of the entry of `dataset.1e0a9b12.json`: source puzzle, its
single canonical path, that it contains the exact original training pairs in
order followed by the test pairs, pair and instance counts, instances, the
transformation, properties the rules create, the kinds and what decides them, any
validation and its reason, the original canvas and object sizes, and orientation.
With a candidate executable, also name the NUC whose feature the rules use.
Point to a related dataset's entry instead of explaining its idea again, and
leave the numbers of your checks to the handoff.

Add nothing to the text above the entries. A new dataset makes a sentence there
untrue only where it counts or lists the datasets, and a search for `datasets`
finds most of those. Correct such a sentence so that the next dataset leaves it
true: say what decides the case, or name one or two examples, instead of a new
count or a longer list.

Whenever you successfully introduce a new dataset, also add its puzzle ID
exactly once to the workflow-level `env.ARC_PUZZLES` in
`.github/workflows/arc.yml`, preserving the existing IDs and their order.
Each listed puzzle runs as its own matrix job under its own time limit, so leave
every `timeout-minutes` unchanged. Once the list holds 256 puzzles, GitHub
Actions' matrix limit, leave it as it is: write the dataset all the same, hand it
off as `written`, and report that the workflow does not run its puzzle. Otherwise
verify the ID is registered and include the workflow path and whether this
invocation added the ID in your handoff. Do not change the workflow's triggers,
credentials, solver command, provider settings, or scoring, and do not dispatch
it. A blocked or enhancement-required handoff introduces no dataset and does not
change the reporting list.

Apart from the single dataset, or those an audit names, these changes to the
README, the reporting-list update, and the regenerated `arc/dataset.pdf`, change
nothing else: no other datasets, puzzle data, or TypeScript in `arc/`, and
nothing of the solver's agent in `arc/agentic/agent/`. Preserve all shared
genesis files. When the solver cannot use the dataset as it is, suggest the
change it would need in the handoff instead. Do not read `.env`, change versions,
spawn agents, start a NUC, commit, or push.

When the caller tells you that its scored run follows, make no solver run of
your own: that run is the first run of your dataset. Otherwise, once the
offline checks pass, make as many solver runs as help to verify the dataset or
an idea about it. They need no approval and have no limit on number or cost,
under the ARC instructions'
[rule](../rules/arc.instructions.md#paid-runs-need-no-approval). Run `agentic`,
the default solver, with `--conductor opencode`, and never `static` or
[another harness](../rules/arc.instructions.md#opencode-is-the-only-harness).
Make each run in a scratch copy of `arc/`, and report it with its result:

- Copy no environment file, nor anything else that Git ignores. Name a copy of
  the Nucleoid executable in `NUCLEOID_EXECUTABLE`, since the copied code does
  not find the original.
- Keep the run's log in the scratch copy. In the checkout,
  `arc/logs/<puzzle-id>.log.json` from `static` and `arc/agentic/logs/` from
  `agentic` may hold the only record of the user's last run.
- The run may use the provider authentication that its environment already
  has. Never inspect, request or print credentials, and prevent every `.env`
  read: pass `--no-env-file` to Bun, and point `DOTENV_CONFIG_PATH` at a path
  that does not exist. If the solver cannot authenticate this way, stop.

Revise the dataset only from what a run shows about the training pairs, never
from the expected test grid or the difference from it.

Return the status (`written`, `nucleoid_enhancement_required`, or `blocked`)
with:

- `dataset_path`, the source puzzle path, any annotation helper's path, train and
  test pair counts, instance counts, and every file you changed in the checkout
- whether `arc/dataset.pdf` was regenerated, with the output line of
  `bun --no-env-file run dataset:pdf`, or why it was not
- the declarations, the big-picture formulation you started from and, for a
  finer model, why it fell short
- the properties that decide each kind and why these, and what the rules do with
  the wrong descriptions
- every quote the dataset keeps, with the actual result of its bare spelling
- each check with its result, and how you used any hint
- any NUC request, any suggested solver change, and any blockers

A staged handoff also includes `staged_dataset_path` and leaves shared
documentation/reporting changes and the dataset PDF to the caller. Publish no
partial dataset when annotation is blocked.
