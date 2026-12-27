# ARC-NUC-49d1d64f -- Picture With Its Edges Repeated

Progress record for ARC training puzzle `49d1d64f`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/49d1d64f.json`](../data/training/49d1d64f.json) |
| Instruction dataset | [`dataset.49d1d64f.json`](../dataset/dataset.49d1d64f.json): the puzzle's 3 original training pairs and its test pair, 4 picture instances, one per pair; the rules decide each object's kind from its properties; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; two are suggested, not applied: refuse a synthesized output with a color that nothing explains, and refuse an implementation that leaves out a constructor argument |
| Solver runs | 6 local runs of `agentic` on 27-Dec-2026 (UTC), all exact matches: the scored run and five further runs |
| Updated | 26-Dec-2026 |

## Puzzle

Every training input is one small picture of four or five colors: 2 by 2, 2 by
3, and 3 by 3, rows by columns. The output has two rows and two columns more. It
shows the picture unchanged in the middle and repeats each of its four edges
once outside it: the top row above it, the bottom row below it, and the left and
right columns beside it. The four corners of this margin stay empty. The only
zero cell of the inputs is the center of the third one.

`/arc-dataset` chose this puzzle by default, among the 365 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 25. Other puzzles tie with it on that
measure, but none of them has as few cells in all its training matrices, 80.

## Gestalt overview

- **Whole grid.** Each input is one picture that fills its canvas. Each output
  is the same picture with a margin one cell wide around it.
- **Figures.** One figure per grid: the whole picture, with its colors as its
  pattern.
- **Relations.** The margin belongs to the picture. Each of its cells has the
  color of the edge cell beside it, and its corners lie beside none.
- **Change.** The picture stays as it is, and each of its edges steps outward
  once. No color changes.
- **World model.** One object per grid, the whole picture, which is the figure
  seen first. No finer model is needed: a cell or a color region alone does not
  tell whether it lies on an edge of the grid.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. Every
object takes the standard entries without `kind`:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.perimeter is 2 * ($Object.width@first + $Object.height@first)

$Object.kind is l9100 if $Object.volume@first >= $Object.perimeter - 4 else unknown

if $Object.kind is l9100 and Object.length > 1:
    throw 'Picture {{$Object.id}} must be the only object on its canvas'

if $Object.kind is l9100:
    $Object.extension_direction is outward
    $Object.width is $Object.width@first + 2
    $Object.height is $Object.height@first + 2
    $Object.volume is $Object.volume@first + $Object.perimeter

if $Object.kind is not l9100:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, a validation rule
applies to that kind, and only then does the kind transform the object.

- **Perimeter.** The perimeter of the picture's box, counted in cell sides. Four
  cells fewer lie on the edges, because each corner cell has two of those sides.
- **Kind.** The transformation repeats the edges, so a picture has at least as
  many cells as lie on them. The solver measures all three numbers. A filled box
  would be too much to ask, since the third training picture has an empty
  center.
- **Validation.** A picture is the only object on its canvas. Its edges are the
  edges of the grid only then.
- **Transformation.** Width and height grow by 2, and the volume grows by the
  perimeter, because the margin has one cell for each cell side of the box.
  `extension_direction` says that the picture continues past all four edges.
  Without it, the output state would be that of a picture that grows only right
  and down, because `x` and `y` stay 0.
- **Any other object** has no cell in the output, so it is not drawn. The last
  rule asks for `is not l9100`, since a left-out volume, width, or height gives
  the kind `null` and not `unknown`.

Of the eight ways to turn and mirror a picture, only the picture as it is stands
in the middle of all three training outputs. Only the edge next to it, and no
other row or column, fits each side of the margin in all of them. The
[README](../README.md#instruction-datasets) describes the dataset in full.

### What the rules refuse

The worker tried wrong descriptions of the training pairs on the rules alone:

| Result | Descriptions |
| --- | --- |
| Refused | 3,882 of the 4,355 ways to cut a picture into two or more objects; the whole picture together with a part of it or described twice, all 333 |
| Not refused, nothing drawn | The other 473 cuts; 291 of the 330 parts of a picture alone; a volume that is too small; a width or height that is too large; a left-out volume, width, or height |
| Accepted, output right | A wrong or left-out orientation |
| Accepted, output wrong | The other 39 parts alone, each a single cell, two neighbors, or a 2 by 2 block; a volume that is too large; a width or height that is too small; a wrong or left-out `x` or `y` |

The solver's workbench measures the objects itself. It caught every wrong
description of the last row, except a left-out `x` or `y`.

### Checks

The [dataset grammar](../arc.ebnf) already derived every form that the dataset
uses, so it did not change. A throwaway recognizer derived all 514 programs of
the 40 datasets from it.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script
of its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input and output masks merge to its grids without overlap, and all 4
input states and all 4 output states come out again. So do the stored output
states of all 40 datasets, 377 of 377. No hint was given.

The worker wrote the dataset and its README paragraph and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 36th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `4c4377d9`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 27-Dec-2026 03:58 | 0 | 0, an exact match | 38.8s | 17 | 169,736 and 2,876 | $0.0029 |
| `further1` | 27-Dec-2026 03:59 | 0 | 0, an exact match | 49.0s | 16 | 152,704 and 2,357 | $0.0029 |
| `further2` | 27-Dec-2026 03:59 | 0 | 0, an exact match | 72.0s | 29 | 320,344 and 3,886 | $0.0060 |
| `further3` | 27-Dec-2026 03:59 | 0 | 0, an exact match | 44.5s | 17 | 155,454 and 1,819 | $0.0023 |
| `further4` | 27-Dec-2026 03:59 | 0 | 0, an exact match | 56.9s | 19 | 240,912 and 5,301 | $0.0051 |
| `further5` | 27-Dec-2026 03:59 | 0 | 0, an exact match | 43.9s | 15 | 132,182 and 1,600 | $0.0027 |

Each run was
`bun --no-env-file run agentic 49d1d64f --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `0e021927` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them, and they ran at the same time. In all six the agent read this dataset.
In `further2` it asked for the grammar six times in a row, and the solver
started its run over.

## Open items

- **No check looks at the colors of added cells.** Offline, the workbench
  validated a synthesized copy of a training pair whose whole margin was drawn
  in color 9, which neither the picture nor a rule has.
  - Suggested, not applied: in the checks of `arc/agentic/src/workbench/`,
    refuse a synthesized output with a color that is neither in its input nor
    the value of a color property of its state.
- **A left-out argument goes unnoticed.** Nucleoid gives a missing constructor
  argument the value `null`, and the workbench did not notice a missing `x` or
  `y`.
  - Suggested, not applied, as for `b1948b0a` and `4c4377d9`: in
    `arc/agentic/src/workbench/tools/modeling.ts`, let `instances` refuse an
    implementation that leaves out an argument of the class declaration.
- **The kind rule counts cells and does not know where they lie.** No pair shows
  either of these cases:
  - A 3 by 3 picture with a colored center and an empty edge cell is of the kind
    `l9100`, and its output volume comes out 1 or 2 too high.
  - A picture of one row or one column of three or more cells stays `unknown`.
- **One quote is left in this dataset,** around the message of its validation
  rule, whose bare spelling raises `ReferenceError: Picture is not defined`. The
  other 39 datasets hold 54. The Rejected [NUC 279](../../docs/nuc-0279.md)
  proposed bare spellings for all of them, so the quotes stay until a later
  revision of it is accepted.
- **The README's general text on `output_canvas`** says that `EXACT` outputs
  keep the input's dimensions. Seven datasets grow the canvas, this one among
  them. The round changes only its own paragraph, so the sentence is still
  there.
