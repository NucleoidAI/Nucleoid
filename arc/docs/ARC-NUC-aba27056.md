# ARC-NUC-aba27056 -- Light Fills A Box And Leaves Through Its Gap

Progress record for ARC training puzzle `aba27056`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/aba27056.json`](../data/training/aba27056.json) |
| Instruction dataset | [`dataset.aba27056.json`](../dataset/dataset.aba27056.json): the puzzle's 3 original training pairs and its test pair, 4 instances, one box per pair; one rule decides an object's kind from its size, volume and gap; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None |
| Solver changes | None applied; two are suggested, not applied: compare a drawing with the list in its own state, and accept no override of a wrong test drawing while a turn is left; see [Open items](#open-items) |
| Solver runs | 11 local runs of `agentic` on 1-Jan-2027 (UTC): the scored run did not pass, with a difference of 2; one of ten further runs is an exact match |
| Updated | 1-Jan-2027 |

## Puzzle

Each training input shows the outline of one box in one color, with a gap in one
of its sides. The grids are 7 by 7, 9 by 9 and 6 by 6. The gap is one cell wide
in the top side, three in the left side and two in the bottom side.

In the output the box stays as it is. Color 4 fills its inside and the gap, and
runs out of it in three ways. A beam as wide as the gap goes straight on to the
edge of the grid, and from each end of the gap a diagonal ray leads away from
the beam, to the edge of the grid as well.

`/arc-dataset` chose this puzzle by default, among the 272 training puzzles that
were available. Its largest training matrix has the fewest cells, 81, and all
its training matrices together have 332, fewer than any other puzzle with that
largest matrix.

## Gestalt overview

- **Whole grid.** One open box on an empty ground becomes a box full of light
  that shines out of its opening.
- **Figures.** One box outline, a single cell thick. In the output, also its
  filled inside, a straight beam and two diagonal rays.
- **Relations.** The gap in the box decides everything: the side it is in gives
  the direction, its width is the width of the beam, and its two ends are where
  the rays start.
- **Change.** The box stays. The light is added, and only the edge of the grid
  stops it.
- **World model.** One object per grid, the whole box, which is the figure seen
  first. Nothing finer was needed.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. Besides
the six standard entries the class takes `gap`, the cells missing from the
frame, as a column and a row each:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, gap: list):

$Object.kind is l9100 if $Object.volume@first + $Object.gap.length is 2 * ($Object.width@first + $Object.height@first) - 4 else unknown

if $Object.kind is not l9100 or not exactly 1 side in [$Object.x@first in $Object.gap[:, 0], $Object.y@first in $Object.gap[:, 1], $Object.x@first + $Object.width@first - 1 in $Object.gap[:, 0], $Object.y@first + $Object.height@first - 1 in $Object.gap[:, 1]]: side:
    throw 'Object {{$Object.id}} must be one whole box, one cell thick, with its gap in one side and in no corner'

if $Object.kind is l9100:
    $Object.light_color is 4
    $Object.light_cells is (those row in 0..<canvas_height, column in 0..<canvas_width, distance in [max of [$Object.x@first - column, column - $Object.x@first - $Object.width@first + 1, $Object.y@first - row, row - $Object.y@first - $Object.height@first + 1]]: distance < 0 or all offset in [max of [0, min of $Object.gap[:, 0] - column, column - max of $Object.gap[:, 0]], max of [0, min of $Object.gap[:, 1] - row, row - max of $Object.gap[:, 1]]]: offset in [0, distance]).map(cell => [cell.column, cell.row])
    $Object.x is min of [$Object.x@first, min of $Object.light_cells[:, 0]]
    $Object.y is min of [$Object.y@first, min of $Object.light_cells[:, 1]]
    $Object.width is max of [$Object.x@first + $Object.width@first, max of $Object.light_cells[:, 0] + 1] - $Object.x
    $Object.height is max of [$Object.y@first + $Object.height@first, max of $Object.light_cells[:, 1] + 1] - $Object.y
    $Object.volume is $Object.volume@first + $Object.light_cells.length
```

- **Kind.** `l9100` is a whole figure: its cells and those of its gap are
  together as many as a closed frame of its size has. A gap with a cell missing
  or too many contradicts it.
- **Validation.** It refuses any other object, and a gap in a corner or in two
  sides, for which no training pair shows a light.
- **Transformation.** `light_cells` lists every cell of color 4. `distance` is a
  cell's number of steps from the frame, and negative inside it, where every
  cell is lit. Any other cell is lit when its column and its row are each in
  line with the gap or exactly `distance` away from it. That one condition gives
  the gap, the beam and both rays, whichever side the gap is in. The other
  statements let the box and the volume take in the light.

The [dataset's page](datasets/aba27056.md) describes it in full. Its rules list
the lit cells as those of [`67a423a3`](datasets/67a423a3.md) list the cells of a
ring. One sentence of `arc/README.md` listed all names of such properties. It
now gives examples.

The dataset uses two forms that the [dataset grammar](../arc.ebnf) lacked, so
the round added them: a third group after two ranges in `those`, and a list with
a single expression, as in `distance in [max of [...]]`, which names a value
once for the whole condition. All 1,972 programs of the 132 datasets derive from
the grammar, and each of its 128 narrowings refuses at least one.

The worker checked the rules on turned and mirrored training pairs and against a
separate ray tracer on random boxes, 24 cases each, and all came out right. It
also ran 77 descriptions of the training inputs, among them the three right
ones. 46 are refused, 16 still give the right picture, and 4 cannot be drawn,
because they leave out `x` or `y`. The other 11 give a wrong picture, each
because of a gap in the wrong place.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 1-Jan-2027 11:26 | 2 | 2 | 183.2s | 24, 4 refused | 529,408 and 5,031 | $0.0117 |
| `further1` | 1-Jan-2027 11:34 | 2 | 2 | 147.0s | 23, 3 refused | 490,317 and 3,703 | $0.0095 |
| `further2` | 1-Jan-2027 11:33 | 2 | 2 | 118.9s | 21, 3 refused | 446,166 and 3,392 | $0.0102 |
| `further3` | 1-Jan-2027 11:30 | 2 | 2 | 156.7s | 21, 3 refused | 437,808 and 3,401 | $0.0133 |
| `further4` | 1-Jan-2027 11:37 | 2 | 2 | 270.7s | 43, 12 refused | 853,141 and 8,102 | $0.0132 |
| `further5` | 1-Jan-2027 11:39 | 2 | 2 | 136.6s | 24, 3 refused | 579,419 and 4,849 | $0.0096 |
| `further6` | 1-Jan-2027 11:42 | 35 | 35 | 179.9s | 25, 3 refused | 575,591 and 4,777 | $0.0111 |
| `further7` | 1-Jan-2027 11:44 | 2 | 2 | 338.4s | 83, 20 refused | 1,874,094 and 16,001 | $0.0296 |
| `further8` | 1-Jan-2027 11:46 | 0 | 0, an exact match | 121.2s | 25, 2 refused | 555,026 and 3,817 | $0.0100 |
| `further9` | 1-Jan-2027 11:47 | 2 | 2 | 218.0s | 40, 10 refused | 831,380 and 9,368 | $0.0187 |
| `further10` | 1-Jan-2027 11:50 | 2 | 2 | 122.5s | 22, 3 refused | 395,286 and 3,438 | $0.0096 |

Each run was
`bun --no-env-file run agentic aba27056 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `ba638148` (`nucleoid 1.0.0`), and no dataset changed
during them.

`run` is the scored run. The number of further runs was fixed before the first
of them, and three ran at a time, because the machine has no memory for more.
Only `further8` is an exact match. In all eleven runs the agent described the
test input correctly, and the rules gave the right state. The other ten drew
that state wrongly:

- The scored run and eight further runs put one cell of a diagonal ray in a
  wrong column, although `light_cells` names the right one. Eight of them made
  the same mistake, one column too far to the right. The workbench compares only
  the box and the number of cells, so it accepted each of these drawings. Each
  run differs by 2.
- `further6` left out all 17 cells of the box and put three cells of the rays in
  a wrong column. The workbench refused this drawing five times, and the agent
  submitted it with an override in the first of its three turns. The run differs
  by 35.

The practice copies did not help. For 37 of the 41 that the agent described it
gave a wrong gap, and the validation rule refused 33 of them.

## Open items

- **A drawing can contradict the list in its own state.** This ended all ten
  runs that did not pass.
  - Suggested, not applied, as in the
    [record of `a3df8b1e`](ARC-NUC-a3df8b1e.md#open-items): in
    `arc/agentic/src/workbench/findings.ts`, let `misdrawn` compare a drawing
    with a list of its output state, wherever every training drawing agrees with
    that list. It should name the cells that are missing and those that are too
    many.
  - In all three training drawings here, `light_cells` holds exactly the cells
    that the output adds. The check would refuse the last test drawing of each
    of the ten runs, and accept the one of `further8`.
- **An override of a refused test drawing.** `further6` submitted one with two
  turns left.
  - Suggested, not applied, as in the
    [record of `9172f3a0`](ARC-NUC-9172f3a0.md#open-items): in
    `arc/agentic/src/workbench/tools/composition.ts`, let `submit` accept no
    override of a `drawing_mismatch` on a test drawing while a turn is left.
- **Two gaps in one side.** No training pair shows them. The rules treat them as
  one gap that reaches from the first cell to the last.
- **A gap in a corner or in two sides.** No training pair shows one, and the
  validation rule refuses it.
- **Quote-free spellings.** This dataset has one quote, the message of its
  `throw`. The bare message is a syntax error, and a bare word raises
  `ReferenceError`. The 132 datasets hold 117 quotes in all, and none has a bare
  spelling with the same value. The Rejected [NUC 279](../../docs/nuc-0279.md)
  proposed them.
