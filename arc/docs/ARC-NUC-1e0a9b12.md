# ARC-NUC-1e0a9b12 -- Let Every Column Fall

Progress record for ARC training puzzle `1e0a9b12`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/1e0a9b12.json`](../data/training/1e0a9b12.json) |
| Instruction dataset | [`dataset.1e0a9b12.json`](../dataset/dataset.1e0a9b12.json): the puzzle's 3 original training pairs and its test pair, 17 instances; one rule decides an object's kind from its width; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the counting quantifiers of [NUC 176](../../docs/nuc-0176.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the comparison `is` of [NUC 86](../../docs/nuc-0086.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; three are suggested, not applied: report a test object that the rules leave undrawn although they draw every training object, check that a drawing has the colors of the input's cells, and refuse an implementation that leaves out a constructor argument |
| Solver runs | 6 local runs of `agentic` on 27-Dec-2026 (UTC), all exact matches: the scored run and five further runs |
| Updated | 27-Dec-2026 |

## Puzzle

Every training input is a square grid with 5 to 8 colored cells in four of its
columns, and each of these columns has a color of its own. In the output all
colored cells have fallen straight down, so that those of a column lie in a pile
on the bottom row.

`/arc-dataset` chose this puzzle by default, among the 339 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 36. Of the available puzzles with that
count, this one has the fewest cells in total, 154.

## Gestalt overview

- **Whole grid.** Each input shows a few colored cells scattered over the grid.
  Each output shows the same cells in four piles on the bottom row.
- **Figures.** Four columns per input, each in one color. Four of the twelve
  have gaps between their cells.
- **Relations.** Each column falls for itself. Cells of neighboring columns do
  not hold each other up, even where they touch.
- **Change.** The whole picture sinks to the bottom, and every gap closes.
- **World model.** One object per column, with all its colored cells. The worker
  started from the whole picture as one object. It fell short, because its box
  and its volume do not say how many cells each column has. A group of touching
  cells fell short as well: in the second training pair the 7s stay while the 8
  beside them falls, and two 8s that do not touch end as one pile.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is one column of the grid with all its colored cells, whether they touch
or not. It takes the standard entries without `kind`:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l9622 if $Object.width is 1 else unknown

if $Object.kind is l9622 and not exactly 1 column in Object: column.x is $Object.x:
    throw 'Object {{$Object.id}} must hold every cell of its column'

if $Object.kind is l9622:
    $Object.height is $Object.volume
    $Object.y is canvas_height - $Object.height
else:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, a validation rule
checks what the kinds assume, and only then does the kind transform the object.

- **Kinds.** An object that is one column wide is `l9622`, a column. The code is
  new, because the cells of a column need not touch, as those of a line do. Any
  wider object, such as two columns or the whole picture, stays `unknown`, gives
  up its cells, and is not drawn.
- **Why the width decides.** A figure can fall straight down as one pile only
  when it lies in one column. The solver measures the width, so it refuses a
  wrong one.
- **Validation.** Every object must be the only one in its column. Two parts of
  one column would both fall to the bottom row and cover each other. The rule
  does not refuse an object that is wider than a column, because the solver
  turns its practice copies by a quarter, which makes a row of a column.
- **Transformation.** The height becomes the number of cells, which closes the
  gaps, and the pile ends at the bottom row. A column that already lies there
  without a gap keeps its state, so it needs no case of its own.
- **What is plainer.** `3618c87e` moves its caps to the last row, which fits
  single cells only. Here an object's own height sets its place, so the same two
  statements hold for a single cell, a full column, and a column with gaps.
- **What the worker compared.** Two models with finer objects give the training
  outputs as well, one with the unbroken runs of a column and one with single
  cells. Both have to count the cells from an object down, and neither refuses
  any wrong description.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the rules refuse

The worker ran the rules on wrong descriptions of the training grids. In the
first row one thing is wrong with a grid's description. In the second the
colored cells of a grid are divided into objects in every way, or in 500 random
ways for the grid with 8 cells, and each object is described by its own cells.

| Descriptions | Number | Refused | Output right | Nothing drawn | Output wrong |
| --- | --- | --- | --- | --- | --- |
| One thing wrong | 631 | 64 | 240 | 0 | 327 |
| Divisions | 1,429 | 829 | 2 | 252 | 346 |

The two divisions with the right output are the ones into whole columns. Without
the validation rule, 52 of the 64 refused descriptions and all 829 refused
divisions would give a wrong output. The other 12 descriptions state a column
twice, which does no harm. Of the 327 wrong outputs, the solver's workbench
refuses 261 by measuring the columns and has an open check for 42. It notices
nothing in the other 24, which leave out the `x` or the `volume` of a column.

### Checks

The [dataset grammar](../arc.ebnf) already has every form of this dataset, so it
stays as it is. A throwaway recognizer derives all 931 programs of the 66
datasets from it, and at least one of them needs each alternative, optional
part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input and output masks merge to its grids without overlap, and all 17
input states and all 17 output states come out again. So do the stored output
states of all 66 datasets, 680 of 680. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 62nd puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `bdad9b1f`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 27-Dec-2026 20:21 | 0 | 0, an exact match | 42.3s | 24 | 238,314 and 4,797 | $0.0051 |
| `further1` | 27-Dec-2026 20:23 | 0 | 0, an exact match | 53.0s | 22 | 238,405 and 4,966 | $0.0060 |
| `further2` | 27-Dec-2026 20:23 | 0 | 0, an exact match | 50.4s | 22 | 234,979 and 4,374 | $0.0065 |
| `further3` | 27-Dec-2026 20:23 | 0 | 0, an exact match | 53.7s | 22 | 245,372 and 5,638 | $0.0065 |
| `further4` | 27-Dec-2026 20:23 | 0 | 0, an exact match | 52.0s | 23 | 264,418 and 5,025 | $0.0048 |
| `further5` | 27-Dec-2026 20:23 | 0 | 0, an exact match | 49.1s | 22 | 246,143 and 4,347 | $0.0065 |

Each run was
`bun --no-env-file run agentic 1e0a9b12 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `d0b2801e` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them, and they ran at the same time. In all six the agent read this dataset.
In all six runs the agent used this dataset's rules without a change, and the
workbench refused no call. Every drawing was right, those of the 18 practice
copies and those of the 30 test columns. The practice pair did not test how a
gap closes. The solver turns its copies by a quarter, which made a row of the
only column with a gap, and the rules leave a row undrawn.

## Open items

- **A test object can drop out unnoticed.** An object that is wider than a
  column is not drawn. On a training pair the workbench notices the missing
  cells, but the test input has no output to compare with. Offline, each
  training pair in turn stood in for the test input, with two of its columns
  described as one object. The workbench accepted all 18 such descriptions and
  raised no check.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, report
    an object of the test input that the rules leave undrawn although they draw
    every training object. This finds all 18. In 140 of the 188 runs since
    `4c4377d9` the rules drew every training object. Among the 141 test
    executions of these runs the check would have reported one, in `further5` of
    `d13f3404`, for an object of more than one cell.
- **A column in another color can pass.** The workbench compares a drawing cell
  by cell only when a training object has the same figure and the same change,
  and otherwise only its size and volume. Offline, it noticed 32 of 96 test
  columns in another color.
  - Suggested, not applied: in the same file, let `misdrawn` check that a
    drawing has the colors of the input's cells, each as often, where every
    training drawing of the kind does. This finds the other 64. It raised no
    false alarm in 132 cases on the training pairs of the datasets, one left out
    at a time, and none on 295 accepted drawings in the 188 runs. None of those
    drawings was wrong in this way, so the check would not have changed a run so
    far.
- **A left-out argument goes unnoticed.** The workbench accepts a training
  column without its `x` or its `volume`. When a training pair stood in for the
  test input, it refused both.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `instances` refuse an implementation that leaves out a constructor
    argument. Twenty earlier records suggest the same change.
- **Several colors in one column.** Every training column has one color. The
  rules do not mention colors, so a column with several would fall in the same
  way, and its cells would keep their order. The training pairs do not show one.
- **Quote-free spellings.** The message of the validation rule is this dataset's
  only quote. The 66 datasets hold 73 in all, and none has an accepted bare
  spelling. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
