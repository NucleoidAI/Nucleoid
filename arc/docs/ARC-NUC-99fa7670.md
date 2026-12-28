# ARC-NUC-99fa7670 -- Points Grow Into Hooks

Progress record for ARC training puzzle `99fa7670`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/99fa7670.json`](../data/training/99fa7670.json) |
| Instruction dataset | [`dataset.99fa7670.json`](../dataset/dataset.99fa7670.json): the puzzle's 4 original training pairs and its test pair, 11 instances, one per point: 2, 1, 2, and 3 in the training pairs and 3 in the test pair; one rule decides each object's kind from its volume; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the prefix operator `min of` from [NUC 75](../../docs/nuc-0075.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the comparison `is` of [NUC 86](../../docs/nuc-0086.md), and the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md); this dataset holds no quote, and the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the others, so no quote-free NUC was started |
| Solver changes | None applied; three are suggested, not applied: compare a drawing's colors with those of its object, compare a drawn corner's direction with the state's orientation, and check the kind that the rules give a test object |
| Solver runs | 11 local runs of `agentic` on 28-Dec-2026 (UTC), the scored run among them, all exact matches |
| Updated | 28-Dec-2026 |

## Puzzle

Every training input shows one to three single colored cells on an empty grid,
each in a row and a color of its own. In the output every cell has grown into a
hook of its color. The hook runs right to the edge of the grid and then down
along that edge, to the row before the next cell's, or to the last row. The
grids have 6 by 6, 3 by 3, 6 by 6, and 7 by 5 cells, rows by columns.

`/arc-dataset` chose this puzzle by default, among the 333 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 36, and it has the fewest cells in total
among the available puzzles with that count, 232.

## Gestalt overview

- **Whole grid.** Each input is an almost empty grid with one to three points.
  Each output is a stack of hooks that share the right edge of the grid. From
  the first point down, the last column is colored without a gap.
- **Figures.** The points in the input, and one hook for each of them in the
  output.
- **Relations.** Each hook starts at its point and turns at the right edge. It
  ends where the next one begins, and the last one ends with the grid.
- **Change.** Every point stays where it is and grows into a whole hook. Nothing
  moves, vanishes, or changes its color.
- **World model.** One object per point, the figures seen first, so nothing
  finer is needed. The whole grid falls short as an object, because its box and
  its volume do not say where the points lie.

## Dataset

The dataset holds the four original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is one point. It takes the standard entries without `kind`, and nothing
else:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l7544 if $Object.volume@first is 1 else unknown

if $Object.kind is l7544:
    $Object.width is canvas_width - $Object.x
    $Object.height is min of Object.map(point => point.y).concat(canvas_height).filter(row => row > $Object.y) - $Object.y
    $Object.orientation is 45
    $Object.volume is $Object.width + $Object.height - 1
else:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** `l7544` is a single point, selected by the statement of
  [`d13f3404`](ARC-NUC-d13f3404.md), word for word.
- **Reach.** The height is the only relation between the points. The rule takes
  the rows of all points, adds the end of the grid as one more row, and measures
  to the nearest of them below the point's own. So the first and the last point
  need no case of their own, and the order in which the points are listed
  changes nothing.
- **Orientation.** 45, because a hook is a corner whose vertex lies at the top
  right.
- **Volume.** The width plus the height less one, because the two arms share a
  cell.
- **No validation rule.** A rule that asked for a row of its own for each point
  would stop none of the wrong outputs that the solver does not notice.
- **No quote.** The kinds are bare words, the class has no default, and nothing
  throws a message.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the worker compared

The worker ran each formulation on the training pairs with the points listed in
every order and the two rules in both, 22 worlds in all:

| Formulation | Right outputs | Why not taken |
| --- | --- | --- |
| The rows of the points and the end of the grid, filtered once | 22 | taken |
| Every hook down to the last row, as in `d037b0a7` | 8 | shorter, but right only when the points are listed from top to bottom |
| The end of the grid beside the smallest row among the points below | 22 | reads the other point's row twice, and relies on the minimum of an empty list |
| The first row below that holds a point or ends the grid | 22 | makes the end of the grid a case of its own |
| The count of rows below without a point | 22 | puts one quantifier inside another for the same number |
| Neighbors in the sorted rows | 22 | longer, and fails as soon as two points share a row |
| Only the rows of points of the kind `l7544` | 22 | the filter changes no right output |
| Orientation 90 or 0 for a hook with one arm | 22 | two cases that no training pair shows |

### What the rules refuse

The rules refuse nothing on purpose. The worker ran them on wrong descriptions
of the training grids:

| Descriptions | Number | Error raised | Output right | Nothing drawn | Output wrong |
| --- | --- | --- | --- | --- | --- |
| One thing wrong with a point | 417 | 0 | 218 | 16 | 183 |
| Points described as one object | 6 | 0 | 0 | 3 | 3 |
| Points left out | 10 | 0 | 0 | 0 | 10 |
| Points left out and others joined | 3 | 0 | 0 | 3 | 0 |

The worker also sent all of them through the solver's workbench offline, as an
unseen input. It refuses all but 14 of those without a right output: the 8 that
leave out a point's volume and the 6 that join points.

### Checks

The dataset uses no form that the [dataset grammar](../arc.ebnf) lacked, so the
grammar stays as it was. A throwaway recognizer derives all 1,016 programs of
the 72 datasets from it, and at least one of them needs each alternative,
optional part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, and every
pair's masks merge to its input and to its output without overlap. All 11 input
states and all 11 output states come out again, and so do the stored input and
output states of all 72 datasets, 745 of 745 each. A second script read the four
training pairs anew and came to the same transformation. The worker tried 15,360
readings, and the four that give all four outputs draw the same picture. No hint
was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 68th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `93b581b8`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 28-Dec-2026 21:53 | 0 | 0, an exact match | 91.2s | 22 | 287,827 and 3,772 | $0.0080 |
| `further1` | 28-Dec-2026 21:55 | 0 | 0, an exact match | 113.3s | 23, 1 refused | 296,747 and 4,286 | $0.0045 |
| `further2` | 28-Dec-2026 21:55 | 0 | 0, an exact match | 110.9s | 20 | 246,191 and 3,857 | $0.0055 |
| `further3` | 28-Dec-2026 21:57 | 0 | 0, an exact match | 108.6s | 23, 1 refused | 329,753 and 3,872 | $0.0045 |
| `further4` | 28-Dec-2026 21:57 | 0 | 0, an exact match | 108.6s | 22 | 296,796 and 3,779 | $0.0045 |
| `further5` | 28-Dec-2026 21:59 | 0 | 0, an exact match | 130.6s | 23, 1 refused | 301,078 and 4,013 | $0.0058 |
| `further6` | 28-Dec-2026 21:59 | 0 | 0, an exact match | 120.8s | 23 | 303,688 and 3,764 | $0.0039 |
| `further7` | 28-Dec-2026 22:01 | 0 | 0, an exact match | 101.1s | 22 | 302,027 and 3,750 | $0.0068 |
| `further8` | 28-Dec-2026 22:01 | 0 | 0, an exact match | 103.4s | 22 | 301,622 and 3,717 | $0.0054 |
| `further9` | 28-Dec-2026 22:02 | 0 | 0, an exact match | 117.5s | 27, 2 refused | 295,835 and 4,664 | $0.0046 |
| `further10` | 28-Dec-2026 22:03 | 0 | 0, an exact match | 116.1s | 24 | 261,334 and 4,302 | $0.0050 |

Each run was
`bun --no-env-file run agentic 99fa7670 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `332ba7c2` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

In every run the agent read this dataset first and took over its rules
unchanged, apart from the kind's name, which the solver renames in its examples.
All 33 drawings of test objects were right at the first try. The workbench
refused 5 of 251 calls.

Before the test input, the agent draws moved copies of the training points,
which no dataset shows. Of 23 such drawings, 17 are right and were validated.
The workbench rejected 5 with misplaced or missing cells. In `further5` it
validated one that has every cell in place but the color of another point.

## Open items

- **A drawing in a wrong color passes.** The workbench compares the colors of a
  drawing only with a training object of the same figure and state, or where a
  figure keeps its shape. A point that grows has neither.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, let
    `misdrawn` report a drawing in a color that its object does not have in the
    input, wherever every training drawing uses only colors of its own object.
    Measured offline on the 68 datasets that belong to a training puzzle: this
    holds in 37 of them. There it would refuse none of the 71 drawn objects of
    their other pairs, and notice 738 of 904 drawings with one color replaced.
    Of the 32 practice drawings that the workbench validated in such runs since
    `67e8384a`, it would have refused one, the drawing in `further5`.
- **A hook on the wrong edges passes.** Offline, the workbench took a hook drawn
  along the left and the lower edge of its box, which has the same size and
  volume.
  - Suggested, not applied: in the same function, compare the direction of a
    drawn corner with the `orientation` of the output state. All 132 corners in
    the input and output masks of the 72 datasets point where their state says.
- **Nothing checks the kind that the rules give a test object.** This lets the
  14 descriptions above pass.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, let
    `unseen` compare the kind in the output state with the kinds that the
    training objects end with, as the record of
    [`ce4f8723`](ARC-NUC-ce4f8723.md) proposes. It would catch all 14.
- **Cases that no pair shows.** Two points in one row would both get a whole
  hook. A hook with one arm keeps the orientation 45, although the README's
  convention gives a row 90 and a column 0.
- **Quote-free spellings.** This dataset holds no quote. The 72 datasets hold 75
  in all, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
