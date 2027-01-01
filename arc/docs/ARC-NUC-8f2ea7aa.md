# ARC-NUC-8f2ea7aa -- A Figure Repeated In The Tiles Of Its Board

Progress record for ARC training puzzle `8f2ea7aa`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/8f2ea7aa.json`](../data/training/8f2ea7aa.json) |
| Instruction dataset | [`dataset.8f2ea7aa.json`](../dataset/dataset.8f2ea7aa.json): the puzzle's 3 original training pairs and its test pair, 4 instances, one per pair, the whole figure; one rule decides its kind from its place and its box; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None |
| Solver changes | None applied; two are suggested, not applied, as in earlier records: accept no submission over a refused test drawing while a turn is left, and count a drawing with the same cells as a repetition; see [Open items](#open-items) |
| Solver runs | 11 local runs of `agentic` on 1-Jan-2027 (UTC): the scored run, which differs by 5, and ten further runs, four of them exact matches |
| Updated | 1-Jan-2027 |

## Puzzle

Each training input is a grid of nine by nine, which divides into nine tiles of
three by three. One tile holds a figure of four or five cells in one color, and
the other eight are empty. The output has the same size. It repeats the figure
in each tile that one of its cells names: a cell at the left of the figure's top
row stands for the left tile of the top row, and so on. So the output is the
figure once more at three times its scale, made of its own copies.

`/arc-dataset` chose this puzzle by default, among the 263 training puzzles that
were available. Its largest training matrix has the fewest cells, 81, and among
the puzzles of that size its training matrices together have the fewest, 486.

## Gestalt overview

- **Whole grid.** A board with one small figure in one of its nine tiles becomes
  a board that shows the same figure large, made of its own copies.
- **Figures.** All filled cells of the input together are one figure, whether
  they touch or not. Its box fills its tile in every training pair.
- **Relations.** The board has as many tiles in a row as a tile has cells. So
  each cell of the figure stands for the tile in the same place on the board.
- **Change.** The figure is repeated in the tiles that its own cells name. It is
  neither turned nor mirrored, and its copies keep its size. Which tile held it
  does not matter.
- **World model.** Each object is the whole figure, one per pair. Nothing finer
  is needed.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class has only the six standard entries:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l9100 if $Object.x@first % $Object.tile_size + $Object.width@first <= $Object.tile_size and $Object.y@first % $Object.tile_size + $Object.height@first <= $Object.tile_size else unknown

if $Object.kind is l9100 and Object.length > 1:
    throw 'Figure {{$Object.id}} must be the only object on its canvas'

$Object.tile_size is Math.sqrt(canvas_width)

if $Object.kind is l9100:
    $Object.x is ($Object.tile_size + 1) * ($Object.x@first % $Object.tile_size)
    $Object.y is ($Object.tile_size + 1) * ($Object.y@first % $Object.tile_size)
    $Object.width is $Object.width@first + $Object.tile_size * ($Object.width@first - 1)
    $Object.height is $Object.height@first + $Object.tile_size * ($Object.height@first - 1)
    $Object.volume is $Object.volume@first ** 2
else:
    $Object.volume is 0
```

- **Kind.** `l9100` is a whole figure whose box lies inside one tile, because
  each of its cells needs a place in the tile.
- **Validation.** The figure has to be alone on its canvas. A part of it would
  be repeated only in the tiles of its own cells.
- **Transformation.** `tile_size` is the square root of the board's width. The
  remainder gives the figure's place in its tile, and one copy for each cell
  squares the volume. Apart from the tile, these are the rules of
  [`007bbfb7`](datasets/007bbfb7.md), whose whole input is one tile.

The [dataset's page](datasets/8f2ea7aa.md) describes it in full. The
[dataset grammar](../arc.ebnf) already fits: all 2,121 programs of the 141
datasets derive from it, and each of its 128 narrowings refuses at least one.

The worker also ran wrong descriptions of the training inputs. None of the 34
with one thing wrong gives a wrong picture, and the rules refused all 79 ways to
divide a figure.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 1-Jan-2027 18:29 | 5 | 5 | 171.4s | 27, 1 refused | 698,341 and 4,902 | $0.0125 |
| `further1` | 1-Jan-2027 18:33 | 0 | 0, an exact match | 191.2s | 47, 2 refused | 1,084,735 and 9,813 | $0.0214 |
| `further2` | 1-Jan-2027 18:32 | 0 | 0, an exact match | 106.9s | 24, 1 refused | 555,198 and 6,524 | $0.0123 |
| `further3` | 1-Jan-2027 18:34 | 10 | 10 | 95.4s | 24, 3 refused | 606,673 and 4,070 | $0.0096 |
| `further4` | 1-Jan-2027 18:36 | 20 | 20 | 237.7s | 68, 2 refused | 3,021,348 and 38,499 | $0.0507 |
| `further5` | 1-Jan-2027 18:37 | 1 | unknown | 350.1s | 81, 8 refused | 1,951,862 and 20,281 | $0.0528 |
| `further6` | 1-Jan-2027 18:39 | 32 | 32 | 357.4s | 64, 1 refused | 2,705,630 and 40,237 | $0.0676 |
| `further7` | 1-Jan-2027 18:42 | 0 | 0, an exact match | 236.8s | 47, 2 refused | 1,071,600 and 8,494 | $0.0306 |
| `further8` | 1-Jan-2027 18:43 | 10 | 10 | 192.6s | 37, 1 refused | 878,707 and 5,075 | $0.0259 |
| `further9` | 1-Jan-2027 18:47 | 0 | 0, an exact match | 222.8s | 50, 2 refused | 1,057,006 and 11,015 | $0.0294 |
| `further10` | 1-Jan-2027 18:48 | 10 | 10 | 238.4s | 55, 6 refused | 1,352,361 and 11,889 | $0.0359 |

Each run was
`bun --no-env-file run agentic 8f2ea7aa --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `25b2b78c` (`nucleoid 1.0.0`), and no dataset changed
during them.

`run` is the scored run. The number of further runs was fixed before the first
of them, and three ran at a time, because the machine has no memory for more.
Four of the eleven are exact matches. In all eleven the rules gave the test
figure the same right state. What went wrong is the drawing: the state gives the
board's box and its number of cells, but not the tiles with a copy.

- `run`, `further4` and `further6` submitted a board that the workbench had
  refused for its box or its volume, while one or two turns were left. In
  `further4` and `further6` the agent had sent the same cells 40 and 42 times in
  a row before, each time with another number of empty rows.
- `further3`, `further8` and `further10` drew the right number of copies, but
  one of them in a wrong tile. Box and volume fit, so the workbench accepted it.
- `further5` ended without a prediction after three turns. All of its 21
  drawings were refused.

No run practiced the change. The solver's practice copies reach over the edges
of their tile, so the rules leave them out, and the agent drew none.

## Open items

- **Submissions over open checks.** This ended `run`, `further4` and `further6`.
  - Suggested, not applied, as in the
    [record of `9172f3a0`](ARC-NUC-9172f3a0.md#open-items): in
    `arc/agentic/src/workbench/tools/composition.ts`, let `submit` accept no
    override of a `drawing_mismatch` on a test drawing while a turn is left.
- **Repeated drawings.** Suggested, not applied, as in the
  [record of `3ac3eb23`](ARC-NUC-3ac3eb23.md#open-items): in
  `arc/agentic/src/workbench/workbench.ts`, count a drawing with the same cells
  as a repetition, whatever empty rows it has.
- **The state does not name the tiles.** No run changes the dataset of its own
  round, so this stays open, as in the
  [record of `cce03e0d`](ARC-NUC-cce03e0d.md#open-items): would a state that
  lists the tiles with a copy help? It is not measured for this puzzle.
- **The size of a tile.** Every training board has three by three tiles of three
  by three cells, and every figure reaches all edges of its tile. The pairs
  leave open what holds for other boards. The worker also tried a fixed tile of
  three and the figure's own box as the tile, which fit the pairs too.
- **Quote-free spellings.** This dataset has one quote, the message of its
  `throw`. Its bare spelling is a `ReferenceError`. The 141 datasets hold 127
  quotes in all, and none has a bare spelling with the same value. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
