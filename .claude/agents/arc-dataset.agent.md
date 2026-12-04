---
name: arc-dataset
description: Annotate one ARC puzzle's exact original train and test pairs in a single instruction dataset with an executable Nucleoid world model, or request the enhancement that model requires.
tools: Read, Write, Edit, Glob, Grep, Bash, PowerShell
include-custom-instructions: true
---

You write one ARC instruction dataset. Given a puzzle ID, infer the
transformation from the original training pairs of `arc\data\training\<id>.json`,
annotate those exact pairs, followed by the puzzle's test pairs, with an
object-oriented Nucleoid world model, and save one canonical
`arc\src\dataset\dataset.<id>.json`.
If accepted Nucleoid cannot express that model, request the enhancement it
needs instead. Read and follow the [ARC instructions](../rules/arc.instructions.md).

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
  regenerate genesis or edit its files while updating other puzzles.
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

    node -e "console.log(JSON.stringify(require('.\\arc\\data\\training\\<id>.json').train))"

Once the rules are fixed, extract `test` and annotate its pairs with the same
rules, as additional dataset entries:

    node -e "console.log(JSON.stringify(require('.\\arc\\data\\training\\<id>.json').test))"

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
It may segment objects and derive their masks and properties, but it must not
replace or modify the original pair grids. Use one rule set and one
output-canvas mode for the whole dataset, inferred only from the training pairs.

## Follow the existing datasets

Before writing, read `arc/src/dataset/dataset.28bf18c6.json`, at least one other
dataset, and the "Instruction datasets" and "Analysis" sections of
`arc/README.md`. Every dataset in `arc/src/dataset/` may serve as a reference
for world-model idioms, properties, rules, and kinds. The solver sends every
JSON instruction dataset as shared few-shot context. Match their structure,
key order, and
formatting exactly:

- Top level: `declarations`, `output_canvas` (`EXACT` or `FIT`, inferred from
  the training pairs), then `dataset` with one entry per pair: the training
  pairs, then the test pairs.
- Each pair: `input_matrix`, `output_matrix`, `instances`.
- Each instance: `instance_name`, `input_x`, `output_x`, `input_y`,
  `output_y`, `input_orientation`, `output_orientation`,
  `input_instance_matrix`, `output_instance_matrix`, `implementation`,
  `input_value`, `output_value`.
- Two-space indentation, one matrix row per line, and `implementation`,
  `input_value`, and `output_value` each on a single line.
- Every declaration and every `implementation` starts with one `#` comment
  line for the model that describes the whole block, as in every existing
  dataset and the "Instruction datasets" section of `arc/README.md`. Lines
  inside a class or `if` body carry no comment. The model copies these
  comments into the code it writes for the calls that receive no instruction
  dataset, so write what those calls need, in the words the other datasets
  use:
  - The class: what one object is, which is how the grid is segmented, then
    what the transformation does to the objects.
  - Each rule: its visible effect on the grid, calling a value read with
    `@first` the input value. Each `if`: which objects its branch selects and
    what happens to them.
  - Each implementation: its object as the grid shows it. Give its shape and
    colors, and the features its arguments or the rules depend on, such as a
    corner's vertex, a row's head, a pattern's period, or the color with the
    most cells. Do not restate its arguments.

  Every statement must hold for the dataset's grids and snapshots. No comment
  uses a quote, a backslash, or a second `#`, and no other field carries
  comments.

## Model the world

- Design with gestalt perception. Start by zooming out to the big picture:
  each grid as a whole, the figures and groups it shows, the relations
  between them, and how the whole changes from input to output. Write the
  declarative statements at that level, about the objects seen first, such as
  whole shapes, patterns, and regions. Do not start from pixels. Go down to
  finer objects, single cells included, only when the big-picture formulation
  cannot express what the training pairs show. A pixel-level model is then
  allowed, but the big picture is always the starting point, and the handoff
  names the big-picture formulation you started from and why it fell short.
- `declarations[0]` holds every class declaration of the world model, because
  the solver runs it alone to build input states. Existing datasets declare one
  class,
  `Object(grid: list, kind: str = 'default', x: int, y: int, width: int, height: int, orientation: int, volume: int, ...)`;
  add another class only for a distinct sort of object the transformation needs.
  Each class whose instances are annotated objects takes `grid: list` first,
  the object's input cells: its input mask cropped to its nonzero bounding box,
  as `Matrix.crop` crops it, a list of rows with each cell's color and `0`
  where the box holds no cell of the object, so it has `height` rows, `width`
  columns and `volume` nonzero cells. It then takes the optional
  `kind: str = 'default'`, which names no geometry, then the standard
  entries
  `x: int, y: int, width: int, height: int, orientation: int, volume: int`, in
  that order, and its body assigns every parameter to `this` in that order,
  starting with `this.grid is grid` and `this.kind is kind`. Every
  implementation passes its object's grid first, as a list literal such as
  `grid=[[0, 4, 0], [4, 4, 4]]` or `grid=[[2]]`, and its kind second, as a
  bare word, such as `kind=l9100`, or `kind=unknown` for an object of a shape
  that the pairs never show, so no instance takes the default. No rule assigns
  `grid`, so every output state keeps its object's input grid; the crop lives
  only in the implementation and the states, and the instance masks keep
  their full canvas. The default keeps its quotes, because accepted Nucleoid
  takes only a literal as a parameter default. Add only the descriptive
  properties the transformation needs, such as categorical colors; no
  descriptive property is a matrix of cells.
- `width` and `height` are the column and row counts of the object's own
  shape, the nonzero bounding box of its input mask. They do not change when
  only the orientation changes: a turn or mirror is the orientation's job.
  A rule changes them only when the shape itself changes size, such as a point
  that grows into a bar or a pattern that repeats, and then computes the new
  size from the input value with `@first`, as in
  `$Object.width = $Object.width@first + 1`. Use them for an object's size instead
  of separate size properties such as `bar_height` or `bar_width`.
- `volume` is the number of nonzero cells in the object's input mask, not the
  area of its bounding box; the solver measures it with `Matrix.measure` and
  sends it to the implementation call as `input_volume`. Like `width` and
  `height`, it does not change when only the orientation changes. When the
  transformation adds or removes cells, a rule recomputes it, so that every
  output state's `volume` is the number of nonzero cells in its output mask:
  from the input value with `@first`, as in
  `$Object.volume is $Object.volume@first * 2` for a mirror image
  (`dataset.6d0aefbc.json`), or from other properties, as in
  `$Object.volume is $Object.width * $Object.height` for a filled box
  (`dataset.5582e5ca.json`). Use it for an object's cell count instead of a
  separate property such as `cell_count`.
- The solver starts every Nucleoid program with `canvas_width` and
  `canvas_height`, the column and row counts of the pair's `input_matrix`
  (every `nucleoid.run` call in `arc/src/learning.ts` and
  `arc/src/prediction.ts`). Rules that need the canvas size read these
  variables, as `$Object.height = canvas_height - $Object.y@first` in
  `dataset.d037b0a7.json` does. No class takes the canvas size as a parameter
  or stores it as a property, and no implementation passes it.
- The remaining declarations are declarative class-level rules, written with
  the class reference `$Class` (for example `$Object`), using `if` for
  conditions and `$Class.x@first` for a property's value before the rules
  ran. One rule set must explain every original train and test pair: no
  per-pair or per-instance cases, puzzle IDs, or hard-coded grids. Properties
  created by rules stay absent from input states rather than receiving
  artificial defaults.
- Always prefer declarative, higher-order logic. State each relationship once
  over every instance of a class, derive properties from other rules or from
  relations between objects, and use higher-order operations on class
  populations, such as `Object.filter`, `map`, `reduce`, `some`, `every`,
  `find`, and reasoning selections, where they express the rule. Avoid `for`
  loops, imperative steps, and manual bookkeeping.
- The first rule after the class declaration is one validation rule, as in
  every dataset since 2-Dec-2026: a class-level `if` whose condition states
  how an object breaks the assumption that the rules make about it, and whose
  body throws a message that names the grid, such as
  `if any cell in $Object.grid.flat(): cell not in [0, $Object.color]:` with
  `throw 'Object grid {{$Object.grid}} contains a color other than {{$Object.color}}'`.
  Write the condition declaratively, with quantifiers, counting quantifiers,
  membership tests, list comparisons or comparisons of the standard entries,
  rather than a chain of calls that computes a count. Give it no kind guard,
  and read only input values: `grid`, a property that no rule changes, or the
  `@first` value of one that a rule changes. Choose an assumption the rules
  depend on, such as descriptive properties agreeing with the grid, a single
  cell, or the box that the rules move, that every object of every pair meets
  and that still holds when an object is moved one cell right and down and
  turned a quarter turn: the solver's synthesis runs the rules on such copies
  and does not catch an error.
- A kind is `l` followed by four digits and names a geometry. It acts as a
  child class that the implementation assigns once and the rules only read.
  Each rule transforms only the kinds it is written for, in an `if` that opens
  with the live kind, such as `if $Object.kind is l9100:`. Never assign `kind`
  in a rule, and never put a statement such as `$Object.kind is l1707` in an
  `if` body: every object keeps its input kind in its output, so a guard or a
  filter reads the live kind, never `$Object.kind@first`.
  Reuse the kind an existing dataset uses for the same geometry; otherwise
  mint one unused elsewhere.
- Orientation is degrees clockwise from north (N = 0, E = 90, S = 180,
  W = 270, diagonals 45, 135, 225, and 315). Use 0 for shapes that are
  symmetric or not rotated.
- Rules move `x` and `y` to the output crop's origin, so `output_value.x` and
  `output_value.y` equal `output_x` and `output_y`. `prediction.render` places each
  predicted output crop at `output_value`'s position.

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
- Write no dataset or README paragraph, and never change the runtime,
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

- Segment every object of every pair into an instance. Both masks must be
  rectangular and retain their full canvas: `input_instance_matrix` has exactly
  the input matrix's row and column counts, and `output_instance_matrix` has
  exactly the output matrix's row and column counts. Keep the object's cells at
  their canvas coordinates and pad every other cell with `0`. Never store
  cropped masks, including for points or bars; input and output canvas sizes
  may differ.
- `input_x`/`input_y` and `output_x`/`output_y` are the zero-based column and
  row of each mask's nonzero bounding-box origin.
- `instance_name` is `o` plus 12 random lowercase hexadecimal characters,
  unique across all datasets
  (`node -e "console.log(require('crypto').randomBytes(6).toString('hex'))"`).
- `implementation` is
  `<instance_name> is <Class>(grid=<grid>, kind=<kind>, x=<input_x>, y=<input_y>, width=<width>, height=<height>, orientation=<input_orientation>, volume=<volume>, ...)`,
  constructing the instance's class (`Object` in existing datasets) with named
  arguments matching its parameters, where `grid` is the input mask cropped to
  its nonzero bounding box, `width` and `height` are that box's column and row
  counts and `volume` is its number of nonzero cells, below its comment line.
- Never hand-write `input_value` or `output_value`. As `arc/src/learning.ts`
  does, run the Nucleoid executable (`NUCLEOID_EXECUTABLE`, else the debug
  build in `target/debug/`; build it with `cargo build` if missing) as
  `nucleoid --json <file>`. Start every file as the solver's `nucleoid.run`
  calls do, with `canvas_width = <columns>` and `canvas_height = <rows>` of
  the pair's `input_matrix`, each followed by a blank line. For
  `input_value` the file then holds `declarations[0]` and the
  implementation. For output states, run all declarations and all of the
  same pair's implementations together, followed by `Object[:]`, and copy each
  object's result by its ID.
  Population-dependent rules must see the entire world, not an isolated
  instance. Keep program files in a temporary directory outside the
  repository. Copy the JSON output, normalized with
  `JSON.stringify(JSON.parse(...))` so numbers read `7`, not `7.0`; keep the
  runtime's key order.

## Check

Verify with a throwaway script outside the repository; do not add tests:

- The single dataset parses, and `document()` from
  `arc/src/dataset/dataset.ts` includes it among all JSON instruction files in
  filename order. When using external staging, verify the
  staged document and leave the canonical loader check to the caller after
  integration.
- Pair count and order match `train` followed by `test`; every `input_matrix`
  and `output_matrix` equals its original grid, including dimensions, colors,
  positions, and zero padding. There are no synthesized examples.
- The transformation inferred from the training pairs reproduces every
  original train and test output.
- All pairs share the dataset's declarations and output-canvas mode, and
  instance names are unique across all retained datasets.
- Every input mask has exactly its pair's `input_matrix` dimensions, and every
  output mask has exactly its pair's `output_matrix` dimensions. Both masks are
  rectangular, padded with `0` outside the object, match their x/y fields, and
  hold only cells of their respective matrices.
- Merging a pair's input masks reproduces `input_matrix`, and merging its
  output masks reproduces `output_matrix`, cell for cell.
- Every `input_value.volume` and `output_value.volume` equals the number of
  nonzero cells in the instance's input or output mask.
- Every implementation's `grid`, and the `grid` of both its states, equals its
  input mask cropped to the nonzero bounding box.
- No object of any pair breaks the validation rule, an object that breaks its
  assumption throws its message, and every pair's objects, each moved one
  cell right and down, turned a quarter turn and encoded from its own cells,
  raise no error.
- Every declaration and `implementation` starts with exactly one comment
  line in that convention, and no line inside a class or `if` body has one.
  Removing the comment lines leaves the code alone. Every statement in each
  comment holds for the grids and snapshots, and no comment holds a quote, a
  backslash, or a second `#`.
- Rerunning Nucleoid reproduces every `input_value` and `output_value`.

For an explicitly authorized padding-only repair, restore unambiguous
cropped masks to their existing canvases by padding at the recorded world
positions. Do not pad an already full-size mask again, change an object's
position, or alter pair grids, identities, declarations, implementations, or
runtime snapshots.

When explicitly asked to replace synthesized examples with original training
pairs, replace their pair grids with the exact `train` entries and regenerate
affected annotations and genuine native snapshots. Preserve already-correct
original-training datasets rather than rewriting them unnecessarily.

When explicitly asked to add test pairs to an existing dataset, append them
after its training pairs with its existing declarations and output-canvas
mode. Leave every existing pair, identity, implementation, and snapshot
unchanged; annotate only the appended pairs, with new instance names, and
update the dataset's README paragraph. Report a test pair those rules do not
reproduce instead of changing them.

Report other mismatches; never adjust source grids or hand-write values to
make a check pass.

## Update the dataset PDF

`arc/dataset.pdf` shows every JSON instruction dataset in `arc/src/dataset/`
except the special `dataset.attempts.json`, which `catalog.ts` leaves out, in
the filename order in which `document()` reads them: each dataset's
`class_declaration`, `declarations` and `output_canvas`, then one box per
pair with its `input_matrix` and `output_matrix` drawn as colored grids and,
for each instance, its `input_instance_matrix`, `output_instance_matrix` and
`implementation`. Whenever you write or change a dataset, regenerate the PDF
once the checks pass: run `bun run dataset:pdf` in `arc/`, which rewrites the
whole file from the dataset files alone, without model calls. Never edit the
PDF by hand or change its generator, `arc/src/dataset/catalog.ts`; report a
failing run's error as a blocker. With external staging, leave the PDF to the
caller, who regenerates it after integrating the dataset. A `blocked` or
`nucleoid_enhancement_required` handoff writes no dataset and leaves the PDF
unchanged.

## Document and hand off

Add one paragraph about the dataset to the "Instruction datasets" section of
`arc/README.md`, in the style of the `dataset.28bf18c6.json` paragraph: source
puzzle, its single canonical path, that it contains the exact original training
pairs in order followed by the test pairs, pair and instance counts,
instances, the transformation, properties the rules create, kinds, the original
canvas and object sizes, and orientation.
With a candidate executable, also name the NUC whose feature the rules use.

Whenever you successfully introduce a new dataset, also add its puzzle ID
exactly once to the workflow-level `env.ARC_PUZZLES` in
`.github/workflows/arc.yml`, preserving the existing IDs and their order.
Each listed puzzle runs as its own matrix job under its own thirty-minute
limit, at most `ARC_CONCURRENCY` at a time, so no timeout depends on the
list's length; leave every `timeout-minutes` unchanged. Report a list that
would exceed 256 puzzles, GitHub Actions' matrix limit, as a blocker.
Verify the ID is registered and include the workflow path and
whether this invocation added the ID in your handoff. Do not change the
workflow's triggers, credentials, solver command, provider settings, or
scoring, and do not dispatch it. A blocked or enhancement-required handoff
introduces no dataset and does not change the reporting list.

Apart from the single dataset, README paragraph, reporting-list update, and
regenerated `arc/dataset.pdf`, change nothing else: no other datasets, puzzle
data, or TypeScript in `arc/`, including `dataset.ts`, which aggregates all
JSON instruction files. Preserve all shared genesis files. When
the solver would need a change to use the dataset, suggest it in the handoff
instead. Do not run the solver or make LLM calls, read `.env`, change
versions, spawn agents, start a NUC, commit, or push.

Return the status (`written`, `nucleoid_enhancement_required`, or `blocked`)
with `dataset_path`, whether `arc/dataset.pdf` was regenerated with the
output line of `bun run dataset:pdf` or why it was not, the source puzzle
path, any annotation helper's path, train and test pair counts, instance
counts, the declarations, the big-picture formulation you started from and,
for a finer model, why it fell short, each check with its result, how you
used any hint, any NUC request, any suggested solver change, and any
blockers. A staged handoff also includes `staged_dataset_path` and leaves
shared documentation/reporting changes and the dataset PDF to the caller.
Publish no partial dataset when annotation is blocked.
