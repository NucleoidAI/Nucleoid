# ARC-NUC-aedd82e4 -- Lone Cell Recoloring

Progress record for ARC training puzzle `aedd82e4`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/aedd82e4.json`](../data/training/aedd82e4.json) |
| Instruction dataset | [`dataset.aedd82e4.json`](../dataset/dataset.aedd82e4.json), version 2: the puzzle's 4 original training pairs and its test pair, 16 figure instances; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested by either dataset version, so no proposal strategy was selected and strategy learning did not apply; the rule uses the `is` assignments of [NUC 93](../../docs/nuc-0093.md) and the `is` comparison of [NUC 86](../../docs/nuc-0086.md); the quote-free NUC that the datasets' quotes call for was not started, because neither invocation had a strategy policy (`strategy_policy_required`) |
| Solver changes | None applied; three changes to the `static` solver are suggested, not applied |
| Solver runs | 2 local runs of `static` on 24-Dec-2026, one with each dataset version: exit 7, difference 7, then exit 2, difference 2; neither is an exact match |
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
two. Both dataset versions name the lone cell, the only sort of figure that
changes in any pair. Each version's arc-dataset worker fixed that choice from
the training pairs before it read the test pair, and reported that its rule
reproduces that pair.

The first `/arc-purposal` invocation chose this puzzle by default: among the
370 training puzzles other than the genesis puzzle `3aa6fb7a` and those with a
dataset, its largest training matrix has the fewest cells, 20, with 108 cells
in all its training matrices. No other puzzle ties with it on the first
measure. The user named the puzzle for the second invocation.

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
  figure, not because the model goes down to cells. Every figure is the same
  kind of object, and its measured cell count tells the lone cells apart.

## Dataset

The dataset holds the four original training pairs in source order, followed
at the same level by the puzzle's test pair, which the same rule annotates.
Every figure is one instance of `Object`, with the standard entries and `color`
as its only descriptive property. One conditional class-level rule states the
whole transformation and its reason:

```nuc
class Object(kind: str = 'default', x: int, y: int, width: int, height: int, orientation: int, volume: int, color: int):

if $Object.kind is l9100 and $Object.volume is 1:
    $Object.color is 1
```

Every figure, a lone cell included, has the kind `l9100`, a single shape, as the
one-cell regions of `dataset.9565186b.json` do. The rule reads `volume`, the
figure's measured number of cells, so Nucleoid itself decides which figures
change. It has no `else`, which would only restate the color that larger
figures already have.

Each lone cell changes on its own, so the rule needs no population operation
such as `filter` or `any`. The dataset has no validation rule: no relation
between figures enters the rule, and the solver measures `volume` itself. The
outputs keep the input's canvas, so the dataset is `EXACT`. The class default
`'default'` is its only quote. The
[README](../README.md#instruction-datasets) describes the dataset in full.

### Version 2 replaced version 1

On 24-Dec-2026 the user asked for this puzzle again, because a better Nucleoid
representation was needed. Version 1 gave each lone cell the kind `l7544`, a
single point, and every larger figure the kind `l9100`. Its only rule turned
that label into a color:

```nuc
if $Object.kind is l7544:
    $Object.color is 1
```

The one distinction that the puzzle makes was therefore drawn in the
annotation, before Nucleoid ran, and the declarations did not say why a figure
changes. Version 2 states it in the rule. Only the rule, the kind of the lone
cells, and the stored states that repeat that kind are different. Every pair,
mask, and instance name, and every other value, is the same.

The arc-dataset worker compared eleven formulations on the training pairs, in
every creation order and with the rule before and after the objects, 40 runs
each. The caller repeated the main ones with the same counts, and added the
third reading named under [Puzzle](#puzzle):

| Condition for turning color 1 | Exact runs | Assessment |
| --- | --- | --- |
| The figure's `volume` is 1 | 40 of 40 | Chosen |
| Another figure is larger, as in `dataset.9565186b.json` | 28 of 40 | Turns the third pair's row of three cells, which keeps its color |
| No other figure is smaller, as the condition of an `if` | 31 of 40 | Depends on the creation order: a class-level `if` keeps its effect when a smaller figure is created later |
| No other figure is smaller, inside the assigned value | 40 of 40 | Would recolor a larger figure where no lone cell exists, which no pair shows |
| The figure has fewer than three cells | 40 of 40 | Would recolor a figure of two cells, which no pair shows |
| `width` is 1 and `height` is 1 | 40 of 40 | Needs two tests for what `volume` says in one |

The worker saw no output of the first run. The caller had seen that run, so it
passed on only the user's request and its reading of version 1's rule.

### Checks

Neither version changed the [dataset grammar](../arc.ebnf), because neither
uses syntax that earlier datasets lacked. A throwaway recognizer derived all
395 distinct programs of the 35 datasets from it, and each of its 73 narrowings
rejects at least one of them.

The caller checked each version against the declarative, higher-order, gestalt,
and quote requirements, found that it met them, and sent nothing back. It also
replayed the four training pairs on the accepted runtime: 55 checks of grids,
keys, instance names, mask shapes, merges, measured states, and input and
output snapshots, all passing. For version 2 it also created each pair's
objects in every order, and every order gave the stored states.

The workers wrote the dataset and its README paragraph and regenerated
[`dataset.pdf`](../dataset.pdf). With version 1, the puzzle also joined the
**ARC Benchmark** workflow's list, as its 31st puzzle, and became the default in
`arc.config.json`, in place of `9af7a82c`. Version 2 changed neither.

## Runs

| Date | Solver | Dataset version | Runtime | Exit status | Difference | Elapsed |
| --- | --- | --- | --- | --- | --- | --- |
| 24-Dec-2026 06:36 UTC | `static` | 1, the kind names the lone cells | Accepted `1267d1ee`, local | 7 | 7, not an exact match | 1m 53.7s |
| 24-Dec-2026 07:54 UTC | `static` | 2, the rule reads `volume` | Accepted `963f2313`, local | 2 | 2, not an exact match | 3m 40.5s |

Each run was `bun start aedd82e4` from `arc/`, run once by its
`/arc-purposal` invocation with a 30-minute limit and `NUCLEOID_EXECUTABLE`
unset. Both used the primary checkout's debug runtime (`nucleoid 1.0.0`), the
same executable, because no Rust source changed between the two revisions, the
committed `static` solver, and dependencies that match the committed lockfile.
Both runs completed and were scored, without a failed attempt. The hashes of
the runtime, the solver, and all 35 datasets were the same before and after
each run. The solver offers its model every instruction dataset, this one with
its annotated test pair included, as the ARC instructions intend at this stage.
An invocation authorizes one run, so neither was repeated. The `agentic` solver
has not run this puzzle, and the puzzle has not been in an **ARC Benchmark**
workflow run.

One run of each version does not show that version 2 caused the lower
difference. In the training pairs of the second run, the learned rule equaled
the dataset's, and it turned every lone cell that the solver had separated,
five of six. In the first run the learned rule changed no training object.

## Open items

- **`static` keeps training objects that do not add up to their pair.** In both
  runs it kept one of the first training pair's two figures. In the first run
  it also kept, for the second pair, a single object whose cell that pair's
  input does not hold. Nothing rejected these answers, so the pairs went on to
  the synthesis and into the examples of the prediction.
  - Suggested, not applied: in `static/src/learning.ts`, let `instances` merge
    the returned input masks and output masks with `Matrix.merge`, compare
    them with the pair's `input_matrix` and `output_matrix`, and throw when
    they differ. `static/src/flow.ts` already catches an error there, records
    the attempt as `REJECTED`, and sets the pair's instances again within its
    budget of three errors.
- **`static` joins figures that touch at a corner in every test input.**
  `components` in `static/src/prediction.ts` calls `Matrix.separate` with
  connectivity 8 for every puzzle, and each component goes to the model in a
  request of its own. This puzzle's training pairs need connectivity 4. On
  their inputs, that function returns exactly the dataset's figures with 4,
  while 8 joins all figures of the first pair, and all of the fourth, into one
  component.
  - Suggested, not applied: choose the connectivity from the training pairs.
    Compare the components of each connectivity with the input masks of the
    accepted training objects, use the one that reproduces more pairs, and
    keep 8 on a tie. In `agentic` the agent chooses the connectivity itself,
    with its `components` tool.
- **`static` does not compare an object's color or kind with its cells.** In
  the first run all four single-cell training objects were encoded with
  `kind=l9100` and with their output color as the input color. Their output
  states therefore looked right, although the learned rule, written for
  `l7544`, changed no training object. The second run had no such object.
  - Suggested, not applied: after `learning.instantiate` and `object.execute`,
    refuse an object whose `color` is not the one color of its input cells in
    the input state, or of its output cells in the output state.
  - A likely cause, not verified: the request of `object.implementation` in
    `static/src/object.ts` shows the model both masks and states the measured
    position, size, orientation, and volume, but names neither `kind` nor
    `color`.
  - The `agentic` solver already has such checks: it refuses a wrong color
    since `3dd31167` and reports `uncovered_cells` and `kind_mismatch`.
- **Cause of the differences unknown.** The suggestions rest on the training
  pairs and the solver's code alone. Whether these points caused either
  difference was not examined, because no suggestion may rest on the expected
  test grid.
- **Quote-free spellings.** The 35 datasets hold 47 quotes: the class default
  `'default'` of each, and the messages of the twelve validation rules. The
  accepted runtime needs all of them. It rejects a bare default with
  `SyntaxError: Expected a scalar literal parameter default`, and a bare
  message raises an error of its own or throws another value than its text. No
  accepted, Draft, or Rejected NUC writes either kind without quotes. A later
  invocation with `--strategy-policy` can prepare the quote-free NUC.
