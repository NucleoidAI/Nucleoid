# ARC-NUC-1f0c79e5 -- A Square Swept Toward Its Marked Corners

Progress record for ARC training puzzle `1f0c79e5`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/1f0c79e5.json`](../data/training/1f0c79e5.json) |
| Instruction dataset | [`dataset.1f0c79e5.json`](../dataset/dataset.1f0c79e5.json): the puzzle's 4 original training pairs and its test pair, 5 instances, one per pair, each the whole square; one rule decides its kind from its box, its volume and its marks; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None |
| Solver changes | None |
| Solver runs | 11 local runs of `agentic` on 1-Jan-2027 (UTC): the scored run and ten further runs, all exact matches |
| Updated | 1-Jan-2027 |

## Puzzle

Each training input is a grid of nine by nine that is empty except for one block
of two by two cells. One to three cells of the block are of color 2, and the
others share one other color. In the output the block is swept diagonally to the
edge of the grid, once toward each corner that holds a cell of color 2. The
whole trail, the block included, has the other color, and color 2 is gone.

`/arc-dataset` chose this puzzle by default, among the 261 training puzzles that
were available. Its largest training matrix has the fewest cells, 81, and among
the puzzles of that size its training matrices together have the fewest, 648.

## Gestalt overview

- **Whole grid.** One small square stands on an empty grid. In the output it has
  become one or more broad diagonal beams.
- **Figures.** The square is the only figure. Some of its corners are marked in
  color 2.
- **Relations.** A marked corner points along its diagonal to the edge of the
  grid.
- **Change.** The square slides along each marked diagonal until it leaves the
  grid and colors every cell on its way. The marks give way to the color of the
  rest.
- **World model.** The object is the whole square, as it is seen first. Nothing
  finer is needed, because a marked corner only gives a direction.

## Dataset

The dataset holds the four original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class has two entries beside the six standard ones, the color of the unmarked
cells and the places of the marked ones:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, body_color: int, marks: list):

$Object.kind is l9100 if $Object.width@first is $Object.height@first and $Object.volume@first is $Object.width@first ** 2 and $Object.marks.length in 1..<$Object.volume@first and all mark in $Object.marks: mark[0] in [$Object.x@first, $Object.x@first + $Object.width@first - 1] and mark[1] in [$Object.y@first, $Object.y@first + $Object.height@first - 1] else unknown

if $Object.kind is not l9100 or $Object.body_color is 2:
    throw 'Object {{$Object.id}} must be one whole square, with its marks in some of its corners and a body color other than 2 in the rest'

if $Object.kind is l9100:
    $Object.color is $Object.body_color
    $Object.trail is (those row in 0..<canvas_height, column in 0..<canvas_width: any mark in $Object.marks: any step in (0..<canvas_width): (column - step if mark[0] > $Object.x@first else column + step) in $Object.x@first..<$Object.x@first + $Object.width@first and (row - step if mark[1] > $Object.y@first else row + step) in $Object.y@first..<$Object.y@first + $Object.height@first).map(cell => [cell.column, cell.row])
    $Object.x is min of $Object.trail[:, 0]
    $Object.y is min of $Object.trail[:, 1]
    $Object.width is max of $Object.trail[:, 0] - $Object.x + 1
    $Object.height is max of $Object.trail[:, 1] - $Object.y + 1
    $Object.volume is $Object.trail.length
```

- **Kind.** `l9100` is a full square whose marks all lie in its corners, with at
  least one cell marked and at least one not.
- **Validation.** The square is all that a grid shows, so any other object is
  refused. So is a body color of 2, because then the two colors are swapped.
- **Transformation.** A cell belongs to the trail when some number of diagonal
  steps, 0 included, leads back from it into the square. The box and the volume
  follow from the trail.
- **Size.** Every square of the pairs is two by two. The rules slide a larger
  one the same way.

The [dataset's page](datasets/1f0c79e5.md) describes it in full. The
[dataset grammar](../arc.ebnf) already fits: all 2,175 programs of the 143
datasets derive from it, and each of its 128 narrowings refuses at least one.

The worker also ran 118 wrong descriptions of the training squares. The rules
refused 95 of them, among these all 56 that cut a square into parts, and 2 still
gave the right output. The other 21 name wrong corners and gave a wrong output.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 1-Jan-2027 21:09 | 0 | 0, an exact match | 124.0s | 30, 5 refused | 703,952 and 5,973 | $0.0090 |
| `further1` | 1-Jan-2027 21:11 | 0 | 0, an exact match | 131.5s | 25, 2 refused | 761,630 and 7,239 | $0.0081 |
| `further2` | 1-Jan-2027 21:13 | 0 | 0, an exact match | 130.5s | 22, 1 refused | 512,100 and 6,976 | $0.0065 |
| `further3` | 1-Jan-2027 21:14 | 0 | 0, an exact match | 112.7s | 24, 2 refused | 654,443 and 6,748 | $0.0070 |
| `further4` | 1-Jan-2027 21:14 | 0 | 0, an exact match | 108.6s | 22, 1 refused | 492,391 and 5,037 | $0.0063 |
| `further5` | 1-Jan-2027 21:16 | 0 | 0, an exact match | 107.1s | 31, 1 refused | 532,315 and 6,948 | $0.0065 |
| `further6` | 1-Jan-2027 21:17 | 0 | 0, an exact match | 110.5s | 22, 1 refused | 487,374 and 4,758 | $0.0056 |
| `further7` | 1-Jan-2027 21:18 | 0 | 0, an exact match | 109.4s | 19 | 351,683 and 4,551 | $0.0048 |
| `further8` | 1-Jan-2027 21:18 | 0 | 0, an exact match | 119.9s | 27, 2 refused | 766,066 and 5,306 | $0.0091 |
| `further9` | 1-Jan-2027 21:19 | 0 | 0, an exact match | 116.0s | 28, 3 refused | 797,878 and 5,169 | $0.0089 |
| `further10` | 1-Jan-2027 21:20 | 0 | 0, an exact match | 110.2s | 22, 2 refused | 506,547 and 6,858 | $0.0081 |

Each run was
`bun --no-env-file run agentic 1f0c79e5 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `17a7a9ec` (`nucleoid 1.0.0`), and no dataset changed
during them.

`run` is the scored run. The number of further runs was fixed before the first
of them, and three ran at a time, because the machine has no memory for more.
All eleven are exact matches, each in its first turn. The agent drew the test
square once in each run, and the workbench accepted it. In nine of the runs the
workbench had refused a practice drawing before, and the agent then drew another
practice pair right.

## Open items

- **Wrong corners.** Nothing notices a mark in a wrong corner of the test
  square, because its state and its drawing then agree with each other. In a
  training pair the output shows it.
- **Quote-free spellings.** This dataset has one quote, the message of its
  `throw`. Its bare spelling is a `SyntaxError`. The 143 datasets hold 129
  quotes in all, and none has a bare spelling with the same value. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
