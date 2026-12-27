# ARC-NUC-9dfd6313 -- Mirrored Over the Diagonal

Progress record for ARC training puzzle `9dfd6313`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/9dfd6313.json`](../data/training/9dfd6313.json) |
| Instruction dataset | [`dataset.9dfd6313.json`](../dataset/dataset.9dfd6313.json): the puzzle's 3 original training pairs and its test pair, 14 instances; one rule decides each object's kind from its volume and its box; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; one is suggested, not applied: refuse an implementation that leaves out a constructor argument |
| Solver runs | 6 local runs of `agentic` on 27-Dec-2026 (UTC), all exact matches: the scored run and five further runs |
| Updated | 27-Dec-2026 |

## Puzzle

Every training input is a square grid, 3 by 3 to 5 by 5, with a gray line along
its main diagonal and one to three small figures of one color each below it. The
output is the same picture mirrored over the line: the line stays, and every
figure changes sides.

`/arc-dataset` chose this puzzle by default, among the 362 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 25. Other puzzles tie with it on that
measure, but none of them has as few cells in all its training matrices, 100.

## Gestalt overview

- **Whole grid.** Each input shows a diagonal line with figures on one side of
  it, and each output is its mirror image.
- **Figures.** The gray line, and the bars and single cells beside it, each of
  one color.
- **Relations.** The line is the mirror axis of every figure.
- **Change.** The whole picture is mirrored over the line. The line maps onto
  itself.
- **World model.** One object for the line and one for each whole figure. The
  picture as a single object fell short: it would keep its place, box,
  orientation, and volume, so the mirror could only be a note for whoever draws
  it, which the solver does not measure.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. Every
object takes the standard entries without `kind`, and its `color`:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, color: int):

$Object.kind is l9100 if $Object.volume@first is $Object.width * $Object.height else l8001 if $Object.volume@first is $Object.width and $Object.width is $Object.height else unknown

if $Object.kind is l8001 and $Object.x@first is not $Object.y@first:
    throw 'Line {{$Object.id}} must lie on the main diagonal of the canvas'

if $Object.kind is l9100:
    $Object.x is $Object.y@first
    $Object.y is $Object.x@first
    $Object.orientation is ($Object.orientation@first + 90) % 180

if $Object.kind is not l9100 and $Object.kind is not l8001:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, the line is checked,
and only then does the kind transform the object.

- **Kind.** `l9100` is a figure, whose cells fill its box. `l8001` is the line,
  which has as many cells as its box has rows and columns. The solver measures
  all three numbers. The color would tell the two apart as well, but it would
  not say that a figure fills its box, which the transformation needs.
- **Validation.** Swapping `x` and `y` mirrors a figure over the gray line only
  if the line lies on the main diagonal.
- **Transformation.** A figure swaps its column and row and takes a quarter
  turn, since the mirror image of a box that one color fills is also its quarter
  turn. It keeps its own width and height, as the solver measures a turned
  object. The line needs no rule.
- **Any other object** has no cell in the output, so it is not drawn. The last
  rule names both kinds, since a left-out number gives the kind `null` and not
  `unknown`.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the rules refuse

The worker ran the rules on 496 descriptions of the nine training objects, each
with one thing wrong:

| Result | Number | Descriptions |
| --- | --- | --- |
| Refused | 39 | Mostly a wrong or left-out place of the line |
| Nothing drawn | 159 | Nearly every wrong or left-out volume, width, or height |
| Accepted, output right | 105 | All 63 wrong orientations; a kind named in the implementation, which the rule overwrites; an object described twice |
| Accepted, output wrong | 193 | A wrong place or turn, 82; a wrong or left-out color, 90; a figure without its `x` or `y`, 12; an object left out, 9 |

The solver's workbench measures the objects itself. A second check ran it,
without a model, on the 478 descriptions that neither leave an object out nor
describe one twice. Of the wrong outputs among them it missed only the 12
without a place. A left-out color does no harm there, since the cells still show
it.

### Checks

[`arc/arc.ebnf`](../arc.ebnf) already derived every form that the dataset uses,
so it did not change. A throwaway recognizer derives all 589 programs of the 43
datasets from it, and at least one of them needs each alternative, optional
part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script
of its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input and output masks merge to its grids without overlap, and all 14
input states and all 14 output states come out again. So do the stored output
states of all 43 datasets, 437 of 437. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 39th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `88a62173`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 27-Dec-2026 06:14 | 0 | 0, an exact match | 45.9s | 28, 1 refused | 408,505 and 4,121 | $0.0057 |
| `further1` | 27-Dec-2026 06:14 | 0 | 0, an exact match | 60.9s | 23 | 227,033 and 4,109 | $0.0052 |
| `further2` | 27-Dec-2026 06:14 | 0 | 0, an exact match | 62.0s | 25, 1 refused | 267,729 and 3,887 | $0.0061 |
| `further3` | 27-Dec-2026 06:14 | 0 | 0, an exact match | 63.9s | 25, 1 refused | 252,921 and 4,256 | $0.0052 |
| `further4` | 27-Dec-2026 06:14 | 0 | 0, an exact match | 70.5s | 22 | 237,470 and 5,105 | $0.0040 |
| `further5` | 27-Dec-2026 06:14 | 0 | 0, an exact match | 58.5s | 24 | 230,119 and 3,877 | $0.0056 |

Each run was
`bun --no-env-file run agentic 9dfd6313 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `2f2e2e40` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them, and they ran at the same time. In all six the agent read this dataset.

## Open items

- **A left-out `x` or `y` passes the training checks.** The workbench compares
  only numbers, so a place that is `null` is never compared. The test input
  refuses it with `not_integer`.
  - Suggested, not applied: in
    `arc/agentic/src/workbench/tools/modeling.ts`, let `instances` refuse an
    implementation that leaves out a constructor argument. The records of
    `4c4377d9`, `49d1d64f`, and `b1948b0a` suggest the same change.
- **Quote-free spellings.** The message of the validation rule is this dataset's
  only quote. The 43 datasets hold 58 in all, and none has an accepted bare
  spelling. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
