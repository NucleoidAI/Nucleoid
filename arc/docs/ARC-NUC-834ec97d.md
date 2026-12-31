# ARC-NUC-834ec97d -- A Falling Cell Leaves Stripes Above It

Progress record for ARC training puzzle `834ec97d`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/834ec97d.json`](../data/training/834ec97d.json) |
| Instruction dataset | [`dataset.834ec97d.json`](../dataset/dataset.834ec97d.json): the puzzle's 3 original training pairs and its test pair, 4 instances, one cell per pair; one rule decides an object's kind from its volume; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None |
| Solver changes | None applied; one is suggested, not applied: compare a drawing with the columns that its output state lists; see [Open items](#open-items) |
| Solver runs | 11 local runs of `agentic` on 31-Dec-2026 (UTC): the scored run, an exact match, and ten further runs, nine of them exact matches |
| Updated | 31-Dec-2026 |

## Puzzle

Each training input shows a single colored cell in an otherwise empty square
grid, of 3 by 3, 5 by 5, and 9 by 9 cells. In the output the cell lies one row
lower. Above it, stripes of color 4 fill the cell's own column and every second
column on both sides, from the top edge down to the row that the cell has left.
The rows below stay empty.

`/arc-dataset` chose this puzzle by default, among the 283 training puzzles that
were available. Its largest training matrix has the fewest cells, 81. All its
training matrices together have 230.

## Gestalt overview

- **Whole grid.** A single cell in an empty grid. The output shows a curtain of
  upright stripes that hangs from the top edge, with the cell under it.
- **Figures.** In the input the cell, and in the output the curtain and the cell
  as one picture.
- **Relations.** The stripes keep the cell's column and every second one beside
  it. They end where the cell was.
- **Change.** The cell falls by one row, and the stripes appear in all rows
  above it. The canvas keeps its size.
- **World model.** One object per grid, the cell, which grows into the whole
  picture. This big-picture model was the start, and it was enough. Nothing
  finer is needed.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes only the six standard entries:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l7544 if $Object.volume@first is 1 else unknown

if $Object.kind is l7544:
    $Object.point is [$Object.x@first, $Object.y@first + 1]
    $Object.stripe_columns is (those column in 0..<canvas_width: (column - $Object.x@first) % 2 is 0)
    $Object.stripe_color is 4
    $Object.x is min of $Object.stripe_columns
    $Object.y is 0
    $Object.width is max of $Object.stripe_columns - $Object.x + 1
    $Object.height is $Object.point[1] + 1
    $Object.volume is $Object.stripe_columns.length * $Object.point[1] + 1
else:
    $Object.volume is 0
```

- **Kind.** `l7544` is a single point, and its volume decides it. Any other
  object is left undrawn.
- **Transformation.** Two statements hold it: the cell's new place, and the
  columns at an even distance from the cell. The stripes fill all rows above
  that place, so the box and the volume follow from the two.
- **No validation rule.** Every single cell gets a whole picture. The dataset
  therefore holds no quote.

The [dataset's page](datasets/834ec97d.md) describes it in full. The
[dataset grammar](../arc.ebnf) already fits: all 1,782 programs of the 121
datasets derive from it, and each of its 125 narrowings refuses at least one.

The worker tried 24 descriptions of the training inputs with one thing changed.
None draws a wrong picture. 15 still give the right one, and 3, without a
volume, draw nothing. The other 6 leave out `x` or `y`, which gives output
states with `null` in place of numbers.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 31-Dec-2026 22:21 | 0 | 0, an exact match | 246.6s | 17, 1 refused | 252,270 and 5,614 | $0.0114 |
| `further1` | 31-Dec-2026 22:29 | 0 | 0, an exact match | 171.1s | 22, 1 refused | 392,200 and 2,825 | $0.0174 |
| `further2` | 31-Dec-2026 22:25 | 0 | 0, an exact match | 199.5s | 26, 1 refused | 509,114 and 3,359 | $0.0187 |
| `further3` | 31-Dec-2026 22:28 | 0 | 0, an exact match | 172.7s | 22, 2 refused | 406,919 and 3,643 | $0.0184 |
| `further4` | 31-Dec-2026 22:30 | 0 | 0, an exact match | 144.9s | 21, 1 refused | 374,256 and 2,783 | $0.0136 |
| `further5` | 31-Dec-2026 22:33 | 2 | 2 | 295.2s | 21, 2 refused | 358,582 and 4,634 | $0.0202 |
| `further6` | 31-Dec-2026 22:33 | 0 | 0, an exact match | 235.0s | 17 | 283,062 and 3,788 | $0.0167 |
| `further7` | 31-Dec-2026 22:34 | 0 | 0, an exact match | 214.6s | 20 | 351,775 and 2,730 | $0.0159 |
| `further8` | 31-Dec-2026 22:38 | 0 | 0, an exact match | 192.9s | 22, 1 refused | 394,893 and 2,873 | $0.0231 |
| `further9` | 31-Dec-2026 22:39 | 0 | 0, an exact match | 211.7s | 25, 1 refused | 479,807 and 3,375 | $0.0202 |
| `further10` | 31-Dec-2026 22:40 | 0 | 0, an exact match | 186.7s | 22, 1 refused | 392,092 and 3,047 | $0.0199 |

Each run was
`bun --no-env-file run agentic 834ec97d --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `d7e91216` (`nucleoid 1.0.0`), and no dataset changed
during them.

`run` is the scored run. The number of further runs was fixed before the first
of them, and three ran at a time, because the machine has no memory for more.
Ten of the eleven are exact matches. `further5` ended with a prediction that
differs by 2. The workbench had accepted its last drawing, because the box and
the volume were right, but a stripe cell lay outside the columns that its output
state lists in `stripe_columns`. The agent had described the cell as the dataset
does, and its state was right. The solver refused 11 calls over all runs, at
most 2 in one.

## Open items

- **A drawing that contradicts the list in its state.** This ended the one
  further run that did not pass.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, let
    `misdrawn` compare a drawing with the lists in its output state, here the
    columns of the stripes. The
    [record of `a3df8b1e`](ARC-NUC-a3df8b1e.md#open-items) suggests this check.
    The drawing of `further5` would not have passed it.
- **What the stripes follow.** In every training pair the grid's middle column
  is at an even distance from the cell too, so the pairs leave open whether the
  stripes follow the cell or the middle. The rules take the cell, which is all
  that an input shows.
- **A cell in the last row.** Its picture would reach one row past the grid. No
  training pair shows one.
- **Quote-free spellings.** This dataset has no quote. The 121 datasets hold 109
  in all, and none has a bare spelling with the same value. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
