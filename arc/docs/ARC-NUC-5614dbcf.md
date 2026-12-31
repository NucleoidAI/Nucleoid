# ARC-NUC-5614dbcf -- A Board of Blocks Shrinks to One Cell per Tile

Progress record for ARC training puzzle `5614dbcf`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/5614dbcf.json`](../data/training/5614dbcf.json) |
| Instruction dataset | [`dataset.5614dbcf.json`](../dataset/dataset.5614dbcf.json): the puzzle's 2 original training pairs and its test pair, 13 instances: 10 blocks and, in each pair, the gray cells as one; one rule decides an object's kind from its color and its box; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None |
| Solver changes | None |
| Solver runs | 11 local runs of `agentic` on 31-Dec-2026 (UTC): the scored run and ten further runs, all exact matches |
| Updated | 31-Dec-2026 |

## Puzzle

Each training input is a board of 9 by 9 cells in tiles of 3 by 3. Some tiles
are blocks of one color, and the others are empty. Six gray cells, color 5, lie
strewn over the board, and some of them hide a cell of a block. The output has 3
by 3 cells, one for each tile. A block becomes a cell of its color at the tile's
place, an empty tile stays empty, and the gray cells vanish.

`/arc-dataset` chose this puzzle by default, among the 285 training puzzles that
were available. Its largest training matrix has the fewest cells, 81. All its
training matrices together have 180, as many as those of `9172f3a0`, and it has
the lower ID.

## Gestalt overview

- **Whole grid.** A board of nine tiles with a few gray specks on it. The output
  is the same board seen from far away, clean and three times smaller.
- **Figures.** The blocks, each in one color, and the specks as a scatter that
  belongs to no block.
- **Relations.** The blocks keep to the tiles. The specks lie anywhere, on the
  blocks and beside them.
- **Change.** Each block shrinks to one cell and keeps its place among the
  others. The specks disappear.
- **World model.** One object per block, and all gray cells together as one
  more. The whole board as one object falls short, because its state would not
  say which cell gets which color. Nothing finer than the blocks is needed.

## Dataset

The dataset holds the two original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries and `color`:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, color: int):

$Object.kind is l7129 if $Object.color is 5 else l9100 if $Object.width@first <= 3 and $Object.height@first <= 3 else unknown

if $Object.kind is not l9100 and $Object.kind is not l7129:
    throw 'Object {{$Object.id}} must be a block in one color within 3 by 3 cells or gray cells in color 5'

if $Object.kind is l9100:
    $Object.x is Math.floor($Object.x@first / 3)
    $Object.y is Math.floor($Object.y@first / 3)
    $Object.width is 1
    $Object.height is 1
    $Object.volume is 1
else:
    $Object.volume is 0
```

- **Kind.** `l7129` is the gray scatter, and its color decides it. `l9100` is a
  block. It fits into one tile, which two blocks described as one never do.
- **Validation.** A board holds only blocks and gray cells, so an object of
  neither kind is refused with a message.
- **Transformation.** A block becomes one cell, at the column and the row of its
  tile. The place is rounded down, because gray cells can hide a whole side of a
  block. The gray cells are not drawn.

The [dataset's page](datasets/5614dbcf.md) describes it in full.
The [dataset grammar](../arc.ebnf) already fits: all 1,764 programs of the 119
datasets derive from it, and each of its 125 narrowings refuses at least one.

The worker compared a stricter model that asks for a full box of 3 by 3 cells
and takes the block's own size as the scale. On 80 made-up boards the chosen
rules drew 79 right. In the other one, gray cells hide a block completely. The
stricter rules drew 58 right and refused 22.

It also tried 122 wrong or incomplete descriptions of the training inputs that
the solver's measuring lets pass. The rules refuse 40 of them, above all blocks
described as one. 68 still give the right output, and 14 leave out `x` or `y`,
which the solver itself refuses. None draws a wrong picture. Without the
validation, 35 would.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 31-Dec-2026 21:13 | 0 | 0, an exact match | 174.9s | 28, 5 refused | 697,832 and 15,758 | $0.0158 |
| `further1` | 31-Dec-2026 21:18 | 0 | 0, an exact match | 321.3s | 29, 6 refused | 690,492 and 17,492 | $0.0153 |
| `further2` | 31-Dec-2026 21:16 | 0 | 0, an exact match | 193.1s | 22, 2 refused | 323,898 and 10,204 | $0.0100 |
| `further3` | 31-Dec-2026 21:17 | 0 | 0, an exact match | 126.2s | 21 | 300,094 and 5,573 | $0.0094 |
| `further4` | 31-Dec-2026 21:21 | 0 | 0, an exact match | 168.1s | 24, 2 refused | 376,957 and 10,845 | $0.0115 |
| `further5` | 31-Dec-2026 21:22 | 0 | 0, an exact match | 494.4s | 46, 6 refused | 927,179 and 16,917 | $0.0228 |
| `further6` | 31-Dec-2026 21:24 | 0 | 0, an exact match | 111.1s | 20 | 270,573 and 5,440 | $0.0078 |
| `further7` | 31-Dec-2026 21:26 | 0 | 0, an exact match | 115.3s | 22 | 386,761 and 5,676 | $0.0079 |
| `further8` | 31-Dec-2026 21:29 | 0 | 0, an exact match | 115.5s | 22 | 386,252 and 5,626 | $0.0077 |
| `further9` | 31-Dec-2026 21:31 | 0 | 0, an exact match | 123.1s | 24, 3 refused | 495,375 and 12,349 | $0.0133 |
| `further10` | 31-Dec-2026 21:32 | 0 | 0, an exact match | 365.0s | 79, 16 refused | 1,533,909 and 41,779 | $0.0347 |

Each run was
`bun --no-env-file run agentic 5614dbcf --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `49f6259e` (`nucleoid 1.0.0`), and no dataset
changed during them.

`run` is the scored run. The number of further runs was fixed before the first
of them, and three ran at a time, because the machine has no memory for more.
All eleven are exact matches. The solver refused 40 calls, all of them
`instances`: 34 because a typed mask did not show the cells of the input or had
rows of different lengths, and 6 because a description did not fit its mask. The
agent corrected them each time, but `further5` needed a second turn for it, and
`further10` a second and a third. Each of the turns before had ended after a row
of such calls.

## Open items

- **A block that gray cells hide completely.** Nothing in the input shows its
  color, so no rule can draw it. No training pair has one.
- **Tiles of another size.** Both training boards have tiles of 3 by 3 cells, so
  the rules name the 3.
- **Quote-free spellings.** The message of the validation is this dataset's only
  quote. Its bare spelling is accepted, but it throws only `class Object`. The
  119 datasets hold 109 quotes, and none has a bare spelling with the same
  value. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
