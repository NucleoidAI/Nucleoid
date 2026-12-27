# ARC-NUC-bc1d5164 -- Close the Empty Middle

Progress record for ARC training puzzle `bc1d5164`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/bc1d5164.json`](../data/training/bc1d5164.json) |
| Instruction dataset | [`dataset.bc1d5164.json`](../dataset/dataset.bc1d5164.json): the puzzle's 5 original training pairs and its test pair, 23 instances; one rule decides each object's kind from whether it keeps clear of the middle row and the middle column; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the integer range of [NUC 148](../../docs/nuc-0148.md), the membership test of [NUC 97](../../docs/nuc-0097.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; one is suggested, not applied: refuse an implementation that leaves out a constructor argument |
| Solver runs | 6 local runs of `agentic` on 27-Dec-2026 (UTC), all exact matches: the scored run and five further runs |
| Updated | 27-Dec-2026 |

## Puzzle

Every training input is a 5 by 7 grid, rows by columns, with small figures of
one color in its corners. Its middle row and its middle column are empty, and in
the fifth pair so is the lower left corner. The output is a 3 by 3 grid with
every figure still in its corner. The figures on the right move four columns to
the left, and the lower ones move two rows up. In four of the five outputs they
overlap where they meet.

`/arc-dataset` chose this puzzle by default, among the 347 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 35. Only `1b2d62fb` ties with it there,
and that puzzle's training matrices have more cells in all, 250 against 220.

## Gestalt overview

- **Whole grid.** Each input shows small figures around an empty middle. Each
  output shows the same corners closed up to a small square.
- **Figures.** One small figure in each corner that is not empty, of one to
  three cells.
- **Relations.** Each figure lies in one corner, clear of the middle row and the
  middle column.
- **Change.** The grid loses its middle, and each figure stays in its corner.
  The steps belong to the grid and not to the figures. Of the 35 ways to combine
  a step to the left with a step up, only four columns and two rows give any
  training output, and they give all five. Figures pushed together until they
  share one row and one column give only the first two.
- **World model.** One object for each figure. The whole grid as one object fell
  short, because its parts move by different distances, and none of its numbers
  says how many cells overlap. Nothing finer is needed, because a figure keeps
  its shape.

## Dataset

The dataset holds the five original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is one figure. It takes the standard entries without `kind`, and nothing
else:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l9100 if (canvas_width - 1) / 2 not in $Object.x@first..<$Object.x@first + $Object.width and (canvas_height - 1) / 2 not in $Object.y@first..<$Object.y@first + $Object.height else unknown

if $Object.kind is not l9100:
    throw 'Object {{$Object.id}} must lie in one corner of the canvas, clear of its middle row and middle column'

if $Object.kind is l9100 and $Object.x@first >= canvas_width / 2:
    $Object.x is $Object.x@first - (canvas_width - 3)

if $Object.kind is l9100 and $Object.y@first >= canvas_height / 2:
    $Object.y is $Object.y@first - (canvas_height - 3)
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, a validation rule
checks what the kinds assume, and only then does the kind transform the object.

- **Kinds.** An object that takes in neither the middle row nor the middle
  column lies in one corner. It is a figure, `l9100`, a single shape as in
  `dae9d2b5`. Any other object is `unknown`.
- **Why the middle.** A figure moves with its corner, so the rules need its side
  of the middle, and an object across the middle has none. The worker compared
  two other kind rules that also give all five training outputs. One asks for a
  figure smaller than half of the canvas in both directions, and does not notice
  a missing `x` or `y`. The other asks for a figure at both outer edges of its
  corner, and refuses the solver's synthesized copies of four training pairs.
  This dataset's rule notices a missing `x` or `y`, and accepts all 19 copies.
- **Validation.** Every object must lie in one corner. An object across the
  middle starts to the left of it or above it. The rules would leave it there,
  and a part of it would lie outside the 3 by 3 output.
- **Transformation.** A figure to the right of the middle moves left by the
  columns that the grid loses, and one below the middle moves up by the rows
  that it loses. The lower right figure does both, and the upper left one
  neither.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the rules refuse

The worker ran the rules on wrong descriptions of the training grids. In the
first row one thing is wrong with a grid's description. In the second each grid
is divided into objects in other ways, each described by its own cells. These
are all divisions of the last three grids and 500 random ones of each of the
first two:

| Descriptions | Number | Refused | Output right | Output wrong |
| --- | --- | --- | --- | --- |
| One thing wrong | 1,140 | 274 | 254 | 612 |
| Divisions into objects | 1,981 | 1,962 | 19 | 0 |

The 19 right divisions keep to the corners, because a figure described in parts
still moves correctly. Of the 254 right outputs, 152 have a wrong or missing
orientation, which no rule reads. Without the validation rule, 844 of the 1,140
descriptions and 1,962 of the divisions would give a wrong output. Of the 612
wrong outputs the solver's workbench refuses 578 by measuring the objects, and
its checks on a training pair notice the 15 that leave out a figure. The other
19 leave out `volume`, which changes no drawing.

### Checks

The [dataset grammar](../arc.ebnf) already has every form of this dataset, so it
stays as it is. A throwaway recognizer derives all 833 programs of the 58
datasets from it, and at least one of them needs each alternative, optional
part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input masks merge to its input without overlap and its output masks to
its output, where overlapping figures always have one color, and all 23 input
states and all 23 output states come out again. So do the stored output states
of all 58 datasets, 611 of 611. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 54th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `234bbc79`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 27-Dec-2026 16:27 | 0 | 0, an exact match | 52.8s | 39 | 356,023 and 6,445 | $0.0072 |
| `further1` | 27-Dec-2026 16:28 | 0 | 0, an exact match | 82.7s | 24 | 341,004 and 8,557 | $0.0102 |
| `further2` | 27-Dec-2026 16:28 | 0 | 0, an exact match | 76.1s | 24 | 272,732 and 5,635 | $0.0096 |
| `further3` | 27-Dec-2026 16:28 | 0 | 0, an exact match | 73.7s | 25 | 275,600 and 7,081 | $0.0102 |
| `further4` | 27-Dec-2026 16:28 | 0 | 0, an exact match | 69.0s | 25 | 297,382 and 5,446 | $0.0066 |
| `further5` | 27-Dec-2026 16:28 | 0 | 0, an exact match | 73.4s | 25 | 325,965 and 7,240 | $0.0061 |

Each run was
`bun --no-env-file run agentic bc1d5164 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `5a53f347` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them, and they ran at the same time. In all six the agent read this dataset.
In every run it used this dataset's rules without a change, none of its calls
was refused, and it drew all four copies of a synthesized pair right at the
first try.

## Open items

- **A left-out argument goes unnoticed.** The workbench takes a figure without
  its `volume` to the end.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `instances` refuse an implementation that leaves out a constructor
    argument. Thirteen earlier records suggest the same change.
- **All training inputs have one size.** The pairs do not show how the size of
  an output depends on the size of its input. The rules name the three rows and
  the three columns that are left, whatever the size of the input.
- **Quote-free spellings.** The message of the validation rule is this dataset's
  only quote. The 58 datasets hold 70 in all, and none has an accepted bare
  spelling. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
