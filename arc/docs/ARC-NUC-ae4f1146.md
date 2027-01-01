# ARC-NUC-ae4f1146 -- The Square With The Most Marks Stays

Progress record for ARC training puzzle `ae4f1146`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/ae4f1146.json`](../data/training/ae4f1146.json) |
| Instruction dataset | [`dataset.ae4f1146.json`](../dataset/dataset.ae4f1146.json): the puzzle's 4 original training pairs and its test pair, 20 instances, four per pair, one per square; one rule decides an object's kind from its box and volume; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None |
| Solver changes | None |
| Solver runs | 11 local runs of `agentic` on 1-Jan-2027 (UTC), all exact matches: the scored run and ten further runs |
| Updated | 1-Jan-2027 |

## Puzzle

Each training input is a 9 by 9 grid with four panels of 3 by 3 cells in the
colors 8 and 1, strewn without touching at an edge. The panels hold up to six
cells of color 1, and no two in a grid hold equally many. The output is the
panel with the most cells of color 1, unchanged. The other three are left out.

`/arc-dataset` chose this puzzle by default, among the 269 training puzzles that
were available. Its largest training matrix has the fewest cells, 81, and among
the puzzles of that size its training matrices together have the fewest, 360.

## Gestalt overview

- **Whole grid.** Four equal squares lie strewn over an empty grid. Of these,
  one is left, alone.
- **Figures.** Each square is a full block of 3 by 3 cells in color 8 with zero
  to six marks, cells of color 1.
- **Relations.** The squares differ only in place and in their marks. One has
  more marks than every other.
- **Change.** That square is kept as it is and fills the output. The other three
  vanish.
- **World model.** Each object is one whole square with its marks, as it is seen
  first, so no finer model was needed. The whole grid as one object falls short,
  because its numbers do not say which square stays.

## Dataset

The dataset holds the four original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. All
squares have the same size and volume, so the class adds one count,
`mark_count`:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, mark_count: int):

$Object.kind is l9100 if $Object.width is $Object.height and $Object.volume@first is $Object.width * $Object.height else unknown

if $Object.kind is not l9100:
    throw 'Object {{$Object.id}} must be one whole square'

if Object.length > 3 and none square in Object: square.volume > 0:
    throw 'Object {{$Object.id}} must lie on a canvas on which one square has more marks than every other'

if $Object.kind is l9100:
    $Object.x is 0
    $Object.y is 0
    $Object.volume is $Object.volume@first if exactly 1 square in Object: square.mark_count >= $Object.mark_count else 0
```

- **Kind.** `l9100` is a whole figure, here a full square. The box and the
  volume decide it, and the solver measures both.
- **Validation.** The first rule refuses anything but one whole square, because
  the marks of two squares described as one would add up. The second refuses a
  tie for the most marks. It waits for the fourth square, as in
  [`88a62173`](datasets/88a62173.md).
- **Transformation.** Only a square with more marks than every other keeps its
  cells. All four get the place at the output's origin, so that the states do
  not depend on the order of the objects.

The [dataset's page](datasets/ae4f1146.md) describes it in full. The
[dataset grammar](../arc.ebnf) already fits: all 2,044 programs of the 135
datasets derive from it, and each of its 128 narrowings refuses at least one.

The worker ran 251 descriptions of the training inputs with one thing wrong. The
rules refused 147 of them and were right for the other 104. Nothing measures
`mark_count`, so it also tried wrong counts. Off by one in 31 cases, they never
let another square win. Off by two or more, they did so in 62 of 113 cases.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 1-Jan-2027 13:59 | 0 | 0, an exact match | 127.8s | 19 | 394,317 and 7,618 | $0.0114 |
| `further1` | 1-Jan-2027 14:02 | 0 | 0, an exact match | 114.2s | 17 | 492,088 and 8,469 | $0.0103 |
| `further2` | 1-Jan-2027 14:07 | 0 | 0, an exact match | 116.0s | 20 | 490,434 and 7,484 | $0.0117 |
| `further3` | 1-Jan-2027 14:04 | 0 | 0, an exact match | 161.1s | 18 | 436,956 and 7,624 | $0.0188 |
| `further4` | 1-Jan-2027 14:09 | 0 | 0, an exact match | 115.5s | 19 | 492,333 and 7,408 | $0.0118 |
| `further5` | 1-Jan-2027 14:10 | 0 | 0, an exact match | 116.3s | 20 | 445,726 and 7,856 | $0.0072 |
| `further6` | 1-Jan-2027 14:11 | 0 | 0, an exact match | 108.6s | 18 | 432,260 and 7,367 | $0.0065 |
| `further7` | 1-Jan-2027 14:15 | 0 | 0, an exact match | 120.5s | 20 | 446,680 and 7,685 | $0.0116 |
| `further8` | 1-Jan-2027 14:18 | 0 | 0, an exact match | 117.8s | 20 | 449,260 and 7,708 | $0.0066 |
| `further9` | 1-Jan-2027 14:23 | 0 | 0, an exact match | 112.8s | 18 | 426,232 and 7,605 | $0.0103 |
| `further10` | 1-Jan-2027 14:25 | 0 | 0, an exact match | 176.1s | 23 | 563,660 and 7,669 | $0.0122 |

Each run was
`bun --no-env-file run agentic ae4f1146 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `7ee166aa` (`nucleoid 1.0.0`), and no dataset changed
during them.

`run` is the scored run. The number of further runs was fixed before the first
of them, and three ran at a time, because the machine has no memory for more.
All eleven are exact matches, each in its first turn and without a refused call.

## Open items

- **Another reading.** In all four training pairs the square that stays also has
  the largest group of marks that touch, corners included. The rules count all
  marks, which says it with less.
- **A tie for the most marks.** No training pair shows one. The rules refuse it.
- **Quote-free spellings.** This dataset has two quotes, the messages of its
  `throw` statements. One bare message is a syntax error, and the other throws
  `class Object` instead of its text. The 135 datasets hold 121 quotes in all,
  and none has a bare spelling with the same value. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
