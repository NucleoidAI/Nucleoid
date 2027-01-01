# ARC-NUC-b0c4d837 -- Empty Rows Of A Vessel Counted In Cells

Progress record for ARC training puzzle `b0c4d837`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/b0c4d837.json`](../data/training/b0c4d837.json) |
| Instruction dataset | [`dataset.b0c4d837.json`](../dataset/dataset.b0c4d837.json): the puzzle's 6 original training pairs and its test pair, 14 instances, two per pair: the vessel and what fills it; one rule decides an object's kind from its volume and box; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None |
| Solver changes | None applied; one is suggested, not applied, as in an earlier record: report the input cells that two objects share, also when a description is refused for its numbers; see [Open items](#open-items) |
| Solver runs | 11 local runs of `agentic` on 1-Jan-2027 (UTC): the scored run, which ended without a prediction, and ten further runs, nine of them exact matches |
| Updated | 1-Jan-2027 |

## Puzzle

Each training input shows one vessel in color 5, open at the top, and partly
filled with color 8 from its bottom. The grids and the vessels differ in size.
The output is a 3 by 3 grid that counts: it holds as many cells of color 8 as
the vessel has empty rows, one to four here. The cells run along the top row
from the left, and the fourth lies at the right end of the second row.

`/arc-dataset` chose this puzzle by default, among the 267 training puzzles that
were available. Its largest training matrix has the fewest cells, 81, and among
the puzzles of that size its training matrices together have the fewest, 412.

## Gestalt overview

- **Whole grid.** A vessel, partly filled, becomes a small grid with a few cells
  in the color of the filling.
- **Figures.** The vessel is open at the top, with two walls and a floor. The
  filling is a full rectangle on that floor, from wall to wall.
- **Relations.** The filling leaves some rows below the rim empty. Their number
  is what counts, not the size of the grid, the vessel or the filling.
- **Change.** The picture turns into a number: one cell for each empty row, laid
  out along the top row and on into the second.
- **World model.** The objects are the two shapes as they are seen first, the
  vessel and all of its filling, so no finer model was needed. One object for
  both gives the count too. But the solver's practice copies turn each object by
  itself, which can change that number, and never the distance between the tops
  of two objects.

## Dataset

The dataset holds the six original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class has only the six standard entries:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l9100 if $Object.volume@first is $Object.width@first * $Object.height@first else l8734 if $Object.volume@first < 2 * ($Object.width@first + $Object.height@first) - 4 else unknown

if $Object.kind is not l8734 and not exactly 1 water in Object: water.kind is l9100:
    throw 'Object {{$Object.id}} must be the glass alone or all the water in it'

if $Object.kind is l9100:
    $Object.volume is $Object.y@first - Object.min(part => part.y@first)
    $Object.points is (0..<$Object.volume).map(cell => [[0, 1, 2, 2, 1, 0][cell % 6], Math.floor(cell / 3)])
    $Object.x is 0
    $Object.y is 0
    $Object.width is min of [3, $Object.volume]
    $Object.height is Math.ceil($Object.volume / 3)
    $Object.orientation is 90 if $Object.volume in 2..=3 else 45 if $Object.volume is 4 else 0
else:
    $Object.volume is 0
```

- **Kind.** The box and the volume decide it. `l9100`, a whole figure, fills its
  box: the filling. `l8734`, the arch of [`54d82841`](datasets/54d82841.md), has
  fewer cells than the closed outline of its box: the vessel.
- **Validation.** It asks for the whole filling in one object, because each part
  of a divided one would count rows of its own. It also refuses a vessel
  described together with its filling.
- **Transformation.** The filling turns into the count. Its volume becomes the
  number of rows from the rim down to the filling, and `points` lists the place
  of each cell. The vessel is not drawn.

The [dataset's page](datasets/b0c4d837.md) describes it in full. The
[dataset grammar](../arc.ebnf) already fits: all 2,070 programs of the 137
datasets derive from it, and each of its 128 narrowings refuses at least one.

The worker ran 125 wrong descriptions of the training inputs. The rules refused
71 of them and were right for the other 54. It also checked 60 other vessels
with up to 12 empty rows against a count of their own, and all agreed.

It wrote the dataset with the runtime at `5d1387bc`. The Accepted
[NUC 290](../../docs/nuc-0290.md) changed the runtime before the runs, and the
finished dataset passed all checks again with the new one.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 1-Jan-2027 15:39 | 1 | unknown | 385.4s | 124, 72 refused | 2,953,032 and 39,913 | $0.0468 |
| `further1` | 1-Jan-2027 15:46 | 0 | 0, an exact match | 93.2s | 19 | 323,779 and 4,925 | $0.0092 |
| `further2` | 1-Jan-2027 15:47 | 0 | 0, an exact match | 100.1s | 21 | 344,295 and 4,856 | $0.0085 |
| `further3` | 1-Jan-2027 15:47 | 0 | 0, an exact match | 158.9s | 29, 4 refused | 878,395 and 7,090 | $0.0181 |
| `further4` | 1-Jan-2027 15:48 | 0 | 0, an exact match | 126.3s | 31 | 657,507 and 5,599 | $0.0135 |
| `further5` | 1-Jan-2027 15:49 | 1 | unknown | 556.6s | 127, 77 refused | 3,557,933 and 40,453 | $0.0588 |
| `further6` | 1-Jan-2027 15:54 | 0 | 0, an exact match | 175.4s | 33, 1 refused | 462,365 and 5,515 | $0.0138 |
| `further7` | 1-Jan-2027 15:59 | 0 | 0, an exact match | 120.6s | 22 | 344,928 and 4,893 | $0.0093 |
| `further8` | 1-Jan-2027 16:00 | 0 | 0, an exact match | 111.5s | 22, 1 refused | 357,085 and 4,942 | $0.0086 |
| `further9` | 1-Jan-2027 16:03 | 0 | 0, an exact match | 107.5s | 23, 2 refused | 473,003 and 5,633 | $0.0100 |
| `further10` | 1-Jan-2027 16:03 | 0 | 0, an exact match | 120.2s | 19 | 317,948 and 4,750 | $0.0116 |

Each run was
`bun --no-env-file run agentic b0c4d837 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `b8f5db4c` (`nucleoid 1.0.0`), and no dataset changed
during them.

`run` is the scored run. The number of further runs was fixed before the first
of them, and three ran at a time, because the machine has no memory for more.
Nine of the eleven are exact matches.

`run` and `further5` ended without a prediction after three turns, with 72 and
77 refused calls. In both, the agent typed the cells of the filling into the
vessel's matrix as well. The workbench refused the vessel's volume, which was
right, so the agent changed it to fit those cells, and the workbench accepted
that. The rules then refused the vessel, and the agent sent the same rules again
and again until the turn was over.

## Open items

- **Input cells that two objects share.** Suggested, not applied, as in the
  [record of `ff28f65a`](ARC-NUC-ff28f65a.md#open-items): in
  `arc/agentic/src/workbench/findings.ts`, report such cells beside `uncovered`.
  These runs add that the report should also come with a `state_mismatch`,
  before the agent changes its numbers.
  - In `run` and `further5` the workbench refused 20 such descriptions for their
    numbers alone, and then accepted them with other numbers. The nine exact
    runs had one such description, which the agent corrected.
  - The check of the cells outside an object's box, which the
    [record of `a5f85a15`](ARC-NUC-a5f85a15.md#open-items) suggests, would not
    find them, because the filling lies inside the vessel's box.
- **The path after the fourth cell.** No training pair shows a fifth cell. The
  rules run back along the second row, and a path down the right side would fit
  the pairs as well.
- **Quote-free spellings.** This dataset has one quote, the message of its
  `throw`. Written bare, it throws `class Object` instead of its text. The 137
  datasets hold 123 quotes in all, and none has a bare spelling with the same
  value. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
