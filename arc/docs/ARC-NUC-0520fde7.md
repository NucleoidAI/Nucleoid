# ARC-NUC-0520fde7 -- Panel Figure Overlap

Progress record for ARC training puzzle `0520fde7`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/0520fde7.json`](../data/training/0520fde7.json) |
| Instruction dataset | [`dataset.0520fde7.json`](../dataset/dataset.0520fde7.json): the puzzle's 3 original training pairs and its test pair, 12 whole-figure instances; committed with this record |
| Output canvas | `FIT`, although neither current mode frames these outputs |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the quantifier `any` of [NUC 62](../../docs/nuc-0062.md), the deep-equality `includes` of [NUC 61](../../docs/nuc-0061.md), and the list extremes of [NUC 69](../../docs/nuc-0069.md); the quote-free NUC that the datasets' quotes call for was not started, because the invocation had no strategy policy (`strategy_policy_required`) |
| Solver changes | None applied; two are suggested, not applied: an output canvas that frames one panel, and a check that training objects add up to their pair |
| Solver runs | 1 local run of `static` on 24-Dec-2026: exit 9, difference 9, not an exact match |
| Updated | 25-Dec-2026 |

## Puzzle

Every training input is a 3 by 7 canvas, 3 rows of 7 columns. A color-5 wall
fills the middle column and separates two 3 by 3 panels, each with one color-1
figure. The output is a single 3 by 3 panel. It paints color 2 every position
that both figures cover and leaves every other position 0. The three outputs
hold one, three, and two such cells.

The training pairs do not settle how the panels correspond. Sliding the right
panel over the left one reproduces every output, and so does folding it over
the wall, because the right figure of every training pair is its own left-right
mirror image. The third pair rules out a top-bottom mirror and a half turn. The
arc-dataset worker chose the slide from the training pairs, before it read the
test pair, because every cell then moves the same way and neither panel is
turned. It reported that the unchanged rules reproduce the test pair.

`/arc-purposal` chose this puzzle by default: among the 369 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset, its largest
training matrix has the fewest cells, 21, with 90 cells in all its training
matrices. No other puzzle ties with it on the first measure.

## Gestalt overview

- **Whole grid.** Each input is two panels side by side with a wall between
  them, and each output is one panel of the same size.
- **Figures.** One figure in each panel, seen as a whole with any loose
  pieces, and the wall, a straight line as tall as the canvas.
- **Relations.** The panels share one coordinate frame: each position of the
  right panel has its counterpart in the left panel, one panel and the wall
  further left. Only the positions that both figures cover relate them. The
  colors play no part.
- **Change.** The right panel is laid over the left one, and what both figures
  cover is what remains. It is the intersection where
  [ARC-NUC-dae9d2b5](ARC-NUC-dae9d2b5.md) composes the union and
  [ARC-NUC-fafffa47](ARC-NUC-fafffa47.md) keeps the positions that neither
  figure covers.
- **World model.** One object per whole figure, the wall included, so three
  per pair: the level seen first. The big-picture form of `dae9d2b5`, which
  slides a figure and lets the masks merge, falls short, because merging masks
  only adds cells and so gives the union. Each object therefore also lists its
  own cells, but no object is finer than a figure.

## Dataset

The dataset holds the three original training pairs in source order, followed
at the same level by the puzzle's test pair, which the same rules annotate.
Every object takes the standard entries and `points`, the `[column, row]`
canvas positions of its own cells. One validation rule and two conditional
class-level rules state the whole transformation:

```nuc
class Object(kind: str = 'default', x: int, y: int, width: int, height: int, orientation: int, volume: int, points: list):

if $Object.points.length is not $Object.volume@first:
    throw 'Object {{$Object.id}} must have one point per input cell'

if $Object.kind is l9100:
    $Object.overlap is $Object.points.map(point => [point[0] - (canvas_width + 1) / 2, point[1]]).filter(point => any other in Object: other.points.includes(point))
    $Object.volume is $Object.overlap.length

if $Object.kind is l9100 and $Object.overlap.length > 0:
    $Object.fill_color is 2
    $Object.x is $Object.overlap.min(point => point[0])
    $Object.y is $Object.overlap.min(point => point[1])
    $Object.width is $Object.overlap.max(point => point[0]) - $Object.x + 1
    $Object.height is $Object.overlap.max(point => point[1]) - $Object.y + 1
```

The first transformation rule slides every object left by the width of one
panel and the wall, 4 of the 7 columns, and keeps the cells that land on a cell
of another object. The second describes what is drawn. The reason for every
change is a relation that Nucleoid evaluates, not a label:

- The left figure, the wall, and the right figure all have the kind `l9100`, a
  single shape, so the annotation does not say which one is drawn.
- Only the right figure lands on another object. The left figure and the wall
  slide off the canvas, so their `overlap` is empty and their `volume` is 0.
- Every constructor value can be read from the object's own mask. That the
  panels correspond, and how, stands only in the rule.

The validation rule is the one of `dataset.44f52bb0.json`. The solver measures
`volume` but not `points`, and a missing point would silently drop a cell from
the overlap. The class default `'default'` and the validation message are the
dataset's only quotes. The [README](../README.md#instruction-datasets)
describes the dataset in full.

### Formulations compared

The worker compared these formulations on the training pairs, in every creation
order, with the rules in every order and before and after the objects. The
caller ran its scripts again and got the same counts:

| Formulation | Exact runs | Assessment |
| --- | --- | --- |
| Slide by `(canvas_width + 1) / 2` and keep what lands on another object | 72 of 72 | Chosen |
| Keep the left figure's cells whose counterpart is covered, without a move | 72 of 72 | The surviving left figure of the first pair points right, but ends as a single cell |
| Slide by `Math.ceil(canvas_width / 2)` | 72 of 72 | Also draws a cell of the wall in the copies that `static` moves and turns |
| Take the slide's width from the wall, found by its color or its box | 72 of 72 | Needs the wall to be an object of its own |
| Fold the right panel over the wall | 72 of 72 | Turns one panel, which no pair calls for |
| Give the wall a kind of its own and compare positions counted inside each panel | 72 of 72 | The kind carries a role, and the annotation matches the panels |
| The same without a kind for the wall, as `dataset.fafffa47.json` counts positions | 0 of 36 | The wall counts as a third figure, which must then cover every position too |
| Replace `points` instead of adding `overlap` | 36 of 72 | Depends on the order of the rules |
| Slide whole figures and merge their masks, as in `dataset.dae9d2b5.json` | 0 of 3 pairs | Gives the union |

The chosen rules also give every training output when a figure arrives in
pieces or joined to the wall. The caller checked this with the groups that
`Matrix.separate` returns for the training inputs with connectivity 4 and 8,
with and without a split by color.

The puzzle gains no synthesized pair. `static` moves and turns each object on
its own, and the canvas of the copies grows to 8 columns, so the slide lands on
no object. An offline replay of the training objects' copies left every one of
them without a cell, and by its code `static` then drops them.

### Output canvas

Both solvers lay the output objects on a canvas that starts at the input's
size. `EXACT` keeps it, and `FIT` crops it to the nonzero cells. These outputs
are smaller than their inputs and keep zero borders, so neither mode frames
them, even when every object is right:

| Training pair | `EXACT` difference | `FIT` difference | Cropped to one panel |
| --- | --- | --- | --- |
| 1 | 12 | 9 | 0 |
| 2 | 12 | 8 | 0 |
| 3 | 12 | 6 | 0 |

The caller measured these with the `static` solver's own `Matrix.frame` and
`Matrix.difference`. The dataset is `FIT`, as `dataset.fafffa47.json` is,
because `EXACT` always keeps the two-panel canvas, while `FIT` frames a panel
whose drawn cells reach all four of its edges.

### Checks

The [dataset grammar](../arc.ebnf) already derived every form that the dataset
uses, so it did not change. A throwaway recognizer derived all 409 distinct
programs of the 36 datasets from it, and each of its 73 narrowings rejects at
least one of them.

The caller checked the handoff against the declarative, higher-order, gestalt,
and quote requirements, found that it met them, and sent nothing back. It also
replayed the three training pairs on the accepted runtime: 72 checks of grids,
keys, instance names, mask shapes, merges, measured states, and input and
output snapshots, in every order of the objects and of the declarations, all
passing. No hint was given.

The worker wrote the dataset and its README paragraph, regenerated
[`dataset.pdf`](../dataset.pdf), and completed the README's list of `FIT`
datasets, which had left out `dataset.dae9d2b5.json` and
`dataset.fafffa47.json`. The puzzle joined the **ARC Benchmark** workflow's
list, as its 32nd puzzle, and became the default in `arc.config.json`, in place
of `aedd82e4`. No workflow was dispatched.

## Runs

| Date | Solver | Runtime | Exit status | Difference | Elapsed |
| --- | --- | --- | --- | --- | --- |
| 24-Dec-2026 09:47 UTC | `static` | Accepted `862e82f7`, local | 9 | 9, not an exact match | 46.5s |

The run was `bun start 0520fde7` from `arc/`, run once by `/arc-purposal` with
a 30-minute limit and `NUCLEOID_EXECUTABLE` unset. It used the primary
checkout's debug runtime (`nucleoid 1.0.0`, last runtime change `ce7c6b11`),
the committed `static` solver, and dependencies that match the committed
lockfile. It completed and was scored, without a failed attempt. The hashes of
the runtime, the solver, and all 36 datasets were the same before and after it.
The solver offers its model every instruction dataset, this one with its
annotated test pair included, as the ARC instructions intend at this stage. The
invocation authorizes one run, so it was not repeated. At that time the
`agentic` solver had not run this puzzle, and the puzzle had not been in an
**ARC Benchmark** workflow run.

## Open items

- **No output canvas frames one panel.** This is the limit that
  [ARC-NUC-fafffa47](ARC-NUC-fafffa47.md) describes, now shown by a second
  puzzle. Until it is lifted, a run can match only where the drawn cells reach
  all four edges of the panel, which they do in none of the training pairs.
  - Suggested, not applied: a third `output_canvas` mode whose width and height
    the declarations state, here `(canvas_width - 1) / 2` by `canvas_height`,
    and which crops the composed canvas to that size from its top-left corner.
    In `static` that is `frame` in `src/lib/Matrix.ts` and its calls in
    `src/flow.ts` and `src/synthesis.ts`. In `agentic` it is
    `OUTPUT_CANVASES` in `src/domain/model.ts`, `frame` in
    `src/domain/canvas.ts`, and the descriptions in `src/workbench/schema.ts`
    and `agent/agents/solver.md`. This dataset and `dataset.fafffa47.json`
    would then use it.
  - Until 25-Dec-2026 the same limit reached `agentic` earlier: its
    `composition` check in `src/workbench/findings.ts` compared each framed
    training output with the pair's output, so it reported `output_mismatch`
    for every training pair of this puzzle, whichever mode the agent chose.
  - Since 25-Dec-2026 `agentic` crops the expected output and the result to
    their nonzero cells before it compares them, both for the score and in
    the `output_mismatch` check of the training pairs. An empty edge no
    longer costs a match there or keeps that check open. The composed canvas
    is unchanged, and `static` still compares whole grids. Four local runs of
    `agentic` on 26-Dec-2026 (UTC) all matched and needed no `override`.
- **`static` keeps training objects that do not add up to their pair.** In this
  run the learned class, rules, and output canvas were exactly the dataset's,
  but the solver kept a single object for each training pair: one without any
  cell for the first two, and the wall alone for the third. Nothing rejected
  them, so they became the examples of the prediction.
  [ARC-NUC-aedd82e4](ARC-NUC-aedd82e4.md) reports the same gap from two runs.
  - Suggested, not applied: in `static/src/learning.ts`, let `instances` merge
    the returned input masks and output masks with `Matrix.merge`, compare them
    with the pair's `input_matrix` and `output_matrix`, and throw when they
    differ. `static/src/flow.ts` already catches an error there, records the
    attempt as `REJECTED`, and sets the pair's instances again. The run stops
    at its third such error, so a model that keeps failing would end the run
    instead of predicting from wrong examples.
- **Cause of the difference unknown.** The suggestions rest on the training
  pairs and the solver's code alone. What the run predicted was not compared
  with the expected grid, because no suggestion may rest on it.
- **Slide or fold.** The training pairs fit both, as [Puzzle](#puzzle)
  describes. The dataset states the slide.
- **Orientation of one overlap.** The three shared cells of the second training
  pair form a chevron that points right, 90 by the README's convention, while
  that object's output state keeps 0. No rule derives a direction for an
  overlap.
- **Quote-free spellings.** The 36 datasets hold 49 quotes: the class default
  `'default'` of each, and the messages of the thirteen validation rules. The
  accepted runtime needs all of them. It rejects a bare default with
  `SyntaxError: Expected a scalar literal parameter default`, and a bare
  message raises an error of its own or throws another value than its text. No
  accepted, Draft, or Rejected NUC writes either kind without quotes. A later
  invocation with `--strategy-policy` can prepare the quote-free NUC.
