# ARC-NUC-aedd82e4 -- Lone Cell Recoloring

Progress record for ARC training puzzle `aedd82e4`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/aedd82e4.json`](../data/training/aedd82e4.json) |
| Instruction dataset | [`dataset.aedd82e4.json`](../dataset/dataset.aedd82e4.json): the puzzle's 4 original training pairs and its test pair, 16 figure instances; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rule uses the `is` assignments of [NUC 93](../../docs/nuc-0093.md) and the `is` comparison of [NUC 86](../../docs/nuc-0086.md); the quote-free NUC that the datasets' quotes call for was not started, because the invocation had no strategy policy (`strategy_policy_required`) |
| Solver changes | None applied; two checks on the training objects of the `static` solver are suggested, not applied |
| Solver runs | 1 local run of `static` on 24-Dec-2026: exit 7, difference 7, not an exact match |
| Updated | 24-Dec-2026 |

## Puzzle

Each training input shows two or three color-2 figures on a background of 0.
The canvases are 3 by 3, 4 by 4, 5 by 4, and 3 by 3, rows by columns. Cells
that touch through an edge belong to one figure. The output keeps the canvas
and every figure's place, and recolors only the figures that are a single
cell, from 2 to 1. Every larger figure, of three to five cells in training,
keeps color 2. Six of the eleven training figures are single cells.

Cells that touch only at a corner belong to separate figures, which the first
and fourth training pairs settle. Joining cells across corners would turn
either input into one figure of five cells, with no lone cell left to recolor.
The second and third pairs have no contact at a corner alone.

The training pairs also fit two other readings: that the smallest figures of
each grid change, because every training input holds a lone cell, and that
every figure of fewer than three cells changes, because no training figure has
two. The dataset names the lone cell, the only sort of figure that changes in
any pair. The arc-dataset worker fixed that choice from the training pairs
before it read the test pair, and it reported that the same rule reproduces
that pair.

`/arc-purposal` chose this puzzle by default: among the 370 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset, its largest
training matrix has the fewest cells, 20, with 108 cells in all its training
matrices. No other puzzle ties with it on the first measure.

## Gestalt overview

- **Whole grid.** A small empty ground with two or three color-2 figures,
  which together reach all four edges of the canvas.
- **Figures.** Each figure reads as one whole: a square block, a T, a C, a
  corner, a row of three cells, or a lone cell.
- **Relations.** The figures stand apart. No two share an edge, though some
  touch at a corner. Being a lone cell or not is what sets them apart, and no
  figure's change depends on another figure.
- **Change.** The scene stays in place. Every lone cell turns from color 2 to
  color 1, and nothing else changes.
- **World model.** One object per whole figure, the level seen first, so no
  finer model was needed. A lone cell is an object because it is a whole
  figure, not because the model goes down to cells.

## Dataset

The dataset holds the four original training pairs in source order, followed
at the same level by the puzzle's test pair, which the same rule annotates.
Every figure is one instance of `Object`, with the standard entries and `color`
as its only descriptive property. One conditional class-level rule states the
whole transformation:

```nuc
class Object(kind: str = 'default', x: int, y: int, width: int, height: int, orientation: int, volume: int, color: int):

if $Object.kind is l7544:
    $Object.color is 1
```

The kinds carry the one distinction that the puzzle makes, and both are
reused. `l7544` is a single point, as in `dataset.0ca9ddb6.json`, and takes
every lone cell. `l9100` is a single shape, as in `dataset.28bf18c6.json`, and
takes every figure of two or more cells, whatever its outline, because all of
them stay as they are. The rule tests no `volume`, which would only restate
the kind, and has no `else`, which would only restate the color that larger
figures already have.

Each lone cell changes on its own, so the rule needs no population operation
such as `filter` or `some`. The dataset has no validation rule: no relation
between figures enters the rule, and a check that a point has one cell would
only restate its kind. The outputs keep the input's canvas, so the dataset is
`EXACT`. The class default `'default'` is its only quote. The
[README](../README.md#instruction-datasets) describes the dataset in full.

The [dataset grammar](../arc.ebnf) stays as it is, because the dataset uses no
syntax that earlier datasets lacked. A throwaway recognizer derived all 395
distinct programs of the 35 datasets from it, and each of its 73 narrowings
rejects at least one of them.

The caller checked the handoff against the declarative, higher-order, gestalt,
and quote requirements, found that it met them, and sent nothing back. It also
replayed the four training pairs on the accepted runtime: 55 checks of grids,
keys, instance names, mask shapes, merges, measured states, and input and
output snapshots, all passing. The worker wrote the dataset, its README
paragraph, and the puzzle's entry in the **ARC Benchmark** workflow's list, its
31st puzzle, and regenerated [`dataset.pdf`](../dataset.pdf). The caller made
the puzzle the default in `arc.config.json`, in place of `9af7a82c`, before the
run.

## Runs

| Date | Solver | Dataset version | Runtime | Exit status | Difference | Elapsed |
| --- | --- | --- | --- | --- | --- | --- |
| 24-Dec-2026 06:36 UTC | `static` | 1, one figure per object | Accepted `1267d1ee`, local | 7 | 7, not an exact match | 1m 53.7s |

The run was `bun start aedd82e4` from `arc/`, run once by `/arc-purposal` with
a 30-minute limit and `NUCLEOID_EXECUTABLE` unset. It used the primary
checkout's debug runtime (`nucleoid 1.0.0`), built with `cargo build` at
`1267d1ee`, the committed `static` solver, and dependencies that match the
committed lockfile. The run completed and was scored, without a failed
attempt. The hashes of the runtime, the solver, and all 35 datasets were the
same before and after it. The solver offers its model every instruction
dataset, this one with its annotated test pair included, as the ARC
instructions intend at this stage. The invocation authorizes one run, so it
was not repeated. The `agentic` solver has not run this puzzle, and the puzzle
has not been in an **ARC Benchmark** workflow run.

## Open items

- **`static` keeps training objects that do not add up to their pair.** In
  this run it kept one of the first training pair's two figures, and for the
  second pair a single object whose cell that pair's input does not hold.
  Nothing rejected either answer, so both pairs went on to the synthesis and
  into the examples of the prediction.
  - Suggested, not applied: in `static/src/learning.ts`, let `segment` merge
    the returned input masks and output masks with `Matrix.merge`, compare
    them with the pair's `input_matrix` and `output_matrix`, and throw when
    they differ. `static/src/flow.ts` already catches an error there, records
    the attempt as `REJECTED`, and segments the pair again within its budget
    of three errors.
- **`static` does not compare an object's color or kind with its cells.** In
  this run all four single-cell training objects were encoded with
  `kind=l9100` and with their output color as the input color. Their output
  states therefore looked right, although the learned rule, written for
  `l7544`, changed no training object.
  - Suggested, not applied: after `learning.instantiate` and `object.execute`,
    refuse an object whose `color` is not the one color of its input cells in
    the input state, or of its output cells in the output state.
  - A likely cause, not verified: the request of `object.implementation` in
    `static/src/object.ts` shows the model both masks and states the measured
    position, size, orientation, and volume, but names neither `kind` nor
    `color`.
  - The `agentic` solver already has such checks: it refuses a wrong color
    since `3dd31167` and reports `uncovered_cells` and `kind_mismatch`.
- **Cause of the difference unknown.** Both suggestions rest on the training
  pairs alone. Whether these training objects caused the difference was not
  examined, because no suggestion may rest on the expected test grid.
- **Quote-free spellings.** The 35 datasets hold 47 quotes: the class default
  `'default'` of each, and the messages of the twelve validation rules. The
  accepted runtime needs all of them. It rejects a bare default with
  `SyntaxError: Expected a scalar literal parameter default`, and a bare
  message raises an error of its own or throws another value than its text. No
  accepted, Draft, or Rejected NUC writes either kind without quotes. A later
  invocation with `--strategy-policy` can prepare the quote-free NUC.
