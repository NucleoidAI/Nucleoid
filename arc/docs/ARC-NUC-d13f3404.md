# ARC-NUC-d13f3404 -- Slide the Picture Down the Diagonal

Progress record for ARC training puzzle `d13f3404`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/d13f3404.json`](../data/training/d13f3404.json) |
| Instruction dataset | [`dataset.d13f3404.json`](../dataset/dataset.d13f3404.json): the puzzle's 3 original training pairs and its test pair, 12 instances, three per pair; one rule decides a point's kind from its volume; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the prefix operator `min of` from [NUC 75](../../docs/nuc-0075.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the comparison `is` of [NUC 86](../../docs/nuc-0086.md), and the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md); this dataset holds no quote, and the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the others, so no quote-free NUC was started |
| Solver changes | None applied; three are suggested, not applied: name the blank rows and columns that are cut off a drawing, check that a drawing keeps the input's cells in place, and refuse an implementation that leaves out a constructor argument |
| Solver runs | 6 local runs of `agentic` on 27-Dec-2026 (UTC), all exact matches: the scored run and five further runs |
| Updated | 27-Dec-2026 |

## Puzzle

Every training input is a grid of 3 rows and 3 columns with three colored cells,
each in a color of its own. The output is twice as wide and twice as high.
There, every colored cell is the start of a line in its color that runs
diagonally down to the right, up to the edge of the grid.

`/arc-dataset` chose this puzzle by default, among the 341 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 36. Of the available puzzles with that
count, this one has the fewest cells in total, 135.

## Gestalt overview

- **Whole grid.** Each input shows a small picture of three cells. Each output
  shows three parallel stripes that cross a grid of twice the width and height.
- **Figures.** One picture per input. In the output, three stripes of 4 to 6
  cells, each in one color.
- **Relations.** The three cells of a picture lie on three different diagonals,
  so no two stripes share a cell. Each stripe starts at its cell of the picture.
- **Change.** The picture slides down to the right, one cell at a time, and
  leaves a copy of itself at every step until it is out of the grid. This gives
  all three training outputs.
- **World model.** One object per colored cell, which becomes one stripe of the
  trail. The worker started from the whole picture as one object. It fell short,
  because the place, the box, and the volume of a picture do not say how long
  its trail is. Among the 511 pictures that a grid of this size can hold, those
  that share all three with a training picture have trails of 3 or 5 different
  volumes. The rules would have to list the cells of the picture.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is one colored cell. It takes the standard entries without `kind`:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l7544 if $Object.volume@first is 1 else unknown

if $Object.kind is l7544:
    $Object.width is min of [2 * canvas_width - $Object.x, 2 * canvas_height - $Object.y]
    $Object.height is $Object.width
    $Object.orientation is 135
    $Object.volume is $Object.width
else:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kinds.** An object of one cell is `l7544`, a single point, as in `3618c87e`.
  Any larger object, such as two points or the whole picture, stays `unknown`,
  gives up its cells, and is not drawn.
- **Why the volume decides.** A point is exactly one cell, and the solver
  measures the volume from an object's cells, so it refuses a wrong one.
- **Transformation.** The output state is that of the stripe. Its length is the
  smaller of the point's distances to the right and the bottom edge of a grid
  twice as wide and twice as high. The width, the height, and the volume are
  that length, and `x` and `y` stay. The orientation 135 says that the stripe
  falls to the right.
- **What is plainer.** The rules name neither an extension direction, as those
  of `49d1d64f` do, nor a number of copies, as those of `28bf18c6` do. The
  orientation and the unchanged place already say where the stripe runs.
- **Validation.** There is no such rule, because each stripe depends on its own
  point alone. The worker tried one that asks for a diagonal of its own for
  every point. It refused only descriptions with a wrong or a missing place,
  which the solver finds as well, and points that are described twice, which do
  no harm.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the rules refuse

No rule of this dataset throws an error. The worker ran the rules on wrong
descriptions of the points, and on every division of a picture into objects that
are described by their own cells.

| Descriptions | Number | Output right | Nothing drawn | Output wrong |
| --- | --- | --- | --- | --- |
| One thing wrong | 333 | 154 | 3 | 176 |
| Divisions | 15 | 3 | 3 | 9 |

Only single cells give the right output. Of the 176 wrong outputs, 108 lose a
stripe, 50 have one in the wrong place, and 18 leave out `x` or `y`. The
solver's workbench refuses 131 of them by measuring the points and has an open
check for 27. The other 18 pass its checks of the training pairs, but it refuses
a test point without a place: with each training pair in turn as the test input,
its state failed as `not_integer`.

### Checks

The [dataset grammar](../arc.ebnf) already has every form of this dataset, so it
stays as it is. A throwaway recognizer derives all 898 programs of the 64
datasets from it, and at least one of them needs each alternative, optional
part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input and output masks merge to its grids without overlap, and all 12
input states and all 12 output states come out again. So do the stored output
states of all 64 datasets, 657 of 657. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 60th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `7fe24cdd`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 27-Dec-2026 19:26 | 0 | 0, an exact match | 42.9s | 21 | 231,848 and 3,704 | $0.0043 |
| `further1` | 27-Dec-2026 19:27 | 0 | 0, an exact match | 49.0s | 22 | 253,801 and 3,922 | $0.0073 |
| `further2` | 27-Dec-2026 19:27 | 0 | 0, an exact match | 105.6s | 67, 6 refused | 685,666 and 9,432 | $0.0137 |
| `further3` | 27-Dec-2026 19:27 | 0 | 0, an exact match | 61.7s | 38, 3 refused | 480,965 and 5,086 | $0.0080 |
| `further4` | 27-Dec-2026 19:27 | 0 | 0, an exact match | 48.5s | 21 | 234,861 and 4,166 | $0.0043 |
| `further5` | 27-Dec-2026 19:27 | 0 | 0, an exact match | 102.2s | 61, 2 refused | 724,819 and 9,223 | $0.0136 |

Each run was
`bun --no-env-file run agentic d13f3404 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `46fa91c4` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them, and they ran at the same time. In all six the agent read this dataset.
In all six runs the agent used this dataset's rules without a change. The
workbench refused eleven calls: nine drawings that were no rectangle, and two
descriptions of test points with a wrong place or size.

In `further2`, `further3`, and `further5`, the agent left the first row and the
first column of every practice drawing blank. The matrix had the right size, but
the stripe in it was one cell too short. The workbench cut off the blank edge
and rejected all 27 drawings, with the width, the height, and the volume as the
reasons. The agent then drew the test points in the same way. `further3` made
its matrix one cell larger, and the drawings passed. `further2` and `further5`
repeated the mistake until the solver's guard started the agent over, and the
second attempt was right. The 15 other practice drawings, three in each of the
other runs and of the two second attempts, were right as well.

## Open items

- **The answer to a short drawing does not say what is wrong with it.** The
  workbench cuts blank rows and columns off a drawing and then reports that it
  is too small, but not that it cut something off. In the 176 runs since
  `4c4377d9`, it rejected 105 drawings, in 30 runs, whose matrix had the wanted
  width or height and a blank edge. 66 of them were practice copies, and 39 were
  test objects.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/composition.ts`,
    let `render` name the rows and columns that it cut off on each side when the
    rest does not have the size of the output state.
- **A wrong drawing can pass.** The workbench compares a stripe cell by cell
  only when a training pair has one of the same color and length, and otherwise
  only its size and volume. Offline, each training pair in turn stood in for the
  test input. The workbench noticed 4 of 9 mirrored stripes and 32 of 72 stripes
  in another color.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, let
    `misdrawn` check that the input's cells stay in their place with their
    colors where they do so in every training drawing of the kind, as the record
    of `46442a0e` describes. This finds the other 45. On the training pairs of
    the datasets, one left out at a time, the check raised no false alarm in 64
    cases.
- **A left-out argument goes unnoticed.** The workbench accepts a training point
  without its `x` or `y`.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `instances` refuse an implementation that leaves out a constructor
    argument. Eighteen earlier records suggest the same change.
- **How far the grid grows.** Every grid here has 3 rows and 3 columns, and
  every output 6. The pairs do not tell whether a grid doubles or grows by three
  cells. The rules double it.
- **Two points on one diagonal.** No pair shows them. The stripe that is laid
  down later would cover the other.
- **Quote-free spellings.** This dataset holds no quote. The other 63 hold 71,
  and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
