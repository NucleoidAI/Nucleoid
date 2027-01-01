# ARC-NUC-f25fbde4 -- A Figure Cut Out at Twice Its Scale

Progress record for ARC training puzzle `f25fbde4`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/f25fbde4.json`](../data/training/f25fbde4.json) |
| Instruction dataset | [`dataset.f25fbde4.json`](../dataset/dataset.f25fbde4.json): the puzzle's 3 original training pairs and its test pair, 4 instances, one figure per pair; one rule decides an object's kind from its volume and box; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None |
| Solver changes | None applied; one is suggested, not applied, as in an earlier record: check a drawing against the enlargement that the training drawings show; see [Open items](#open-items) |
| Solver runs | 11 local runs of `agentic` on 1-Jan-2027 (UTC), all exact matches: the scored run and ten further runs |
| Updated | 1-Jan-2027 |

## Puzzle

Each training input is a 9 by 9 grid that is empty but for one small figure in
color 4. Its box is three or four cells wide and three or four high. The output
is the same figure at twice its size: each cell becomes a block of 2 by 2 cells,
and the output is exactly as large as the doubled box.

`/arc-dataset` chose this puzzle by default, among the 268 training puzzles that
were available. Its largest training matrix has the fewest cells, 81, and among
the puzzles of that size its training matrices together have the fewest, 375.

## Gestalt overview

- **Whole grid.** One small figure on an empty grid becomes the same figure,
  larger, without any ground around it.
- **Figures.** A single figure in color 4. Some of its cells touch the others
  only at a corner, and it is still seen as one.
- **Relations.** The output has the same form as the figure. Its place in the
  grid does not matter.
- **Change.** The figure is cut out to its box, and every cell grows into a
  block of two by two.
- **World model.** The object is the whole figure, as it is seen first. It
  explains every pair, so no finer model was needed.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class has only the six standard entries:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l9100 if $Object.volume@first <= $Object.width@first * $Object.height@first else unknown

if $Object.kind is l9100 and Object.length > 1:
    throw 'Figure {{$Object.id}} must be the only object on its canvas'

if $Object.kind is l9100:
    $Object.scale is 2
    $Object.x is 0
    $Object.y is 0
    $Object.width is $Object.scale * $Object.width@first
    $Object.height is $Object.scale * $Object.height@first
    $Object.volume is $Object.scale ** 2 * $Object.volume@first
else:
    $Object.volume is 0
```

- **Kind.** `l9100` is a whole figure of any form. Its volume, width and height
  decide it, the three numbers that the rules enlarge, so an object that leaves
  one of them out stays `unknown` and is not drawn.
- **Validation.** It asks for a figure alone on its canvas, because the parts of
  a divided one would all move to the output's corner and cover each other.
- **Transformation.** The figure moves to the corner of the output. Its state
  names the `scale`, 2, and the new box and volume. The scale is fixed: the
  second training figure would fit three times as large.

The [dataset's page](datasets/f25fbde4.md) describes it in full. Its rules
enlarge the figure as those of [`c59eb873`](datasets/c59eb873.md) enlarge a
whole grid. The [dataset grammar](../arc.ebnf) already fits: all 2,052 programs
of the 136 datasets derive from it, and each of its 128 narrowings refuses at
least one.

The worker ran 31 descriptions of the training inputs with one thing wrong. The
rules refused 10 of them, drew nothing for 9 and were right for the other 12.
Without the validation rule, all seven divided figures gave a wrong picture. The
rules were also right for 40 of 40 random single figures.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 1-Jan-2027 14:49 | 0 | 0, an exact match | 194.1s | 27, 2 refused | 583,673 and 3,814 | $0.0070 |
| `further1` | 1-Jan-2027 15:02 | 0 | 0, an exact match | 168.6s | 21 | 379,089 and 3,117 | $0.0056 |
| `further2` | 1-Jan-2027 15:04 | 0 | 0, an exact match | 126.2s | 26 | 578,767 and 3,604 | $0.0064 |
| `further3` | 1-Jan-2027 15:06 | 0 | 0, an exact match | 113.1s | 24 | 477,134 and 3,435 | $0.0073 |
| `further4` | 1-Jan-2027 15:08 | 0 | 0, an exact match | 126.7s | 22, 2 refused | 393,214 and 4,431 | $0.0088 |
| `further5` | 1-Jan-2027 15:09 | 0 | 0, an exact match | 130.2s | 22 | 436,865 and 3,158 | $0.0093 |
| `further6` | 1-Jan-2027 15:11 | 0 | 0, an exact match | 182.7s | 48 | 1,085,791 and 4,082 | $0.0189 |
| `further7` | 1-Jan-2027 15:12 | 0 | 0, an exact match | 106.2s | 20 | 358,166 and 3,023 | $0.0074 |
| `further8` | 1-Jan-2027 15:14 | 0 | 0, an exact match | 93.3s | 28 | 501,155 and 3,631 | $0.0076 |
| `further9` | 1-Jan-2027 15:15 | 0 | 0, an exact match | 107.8s | 26, 1 refused | 447,271 and 3,671 | $0.0068 |
| `further10` | 1-Jan-2027 15:16 | 0 | 0, an exact match | 81.3s | 18 | 302,582 and 2,778 | $0.0066 |

Each run was
`bun --no-env-file run agentic f25fbde4 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `7a08f5c1` (`nucleoid 1.0.0`), and no dataset changed
during them.

`run` is the scored run. The number of further runs was fixed before the first
of them, and three ran at a time, because the machine has no memory for more.
All eleven are exact matches. `further6` needed a second turn, the others one.

## Open items

- **A drawing that is not the enlarged figure passes.** Suggested, not applied,
  as in the [record of `c59eb873`](ARC-NUC-c59eb873.md#open-items): in
  `arc/agentic/src/workbench/findings.ts`, let `misdrawn` ask for the
  enlargement that every training drawing shows. For this puzzle it compares
  only the box and the volume.
  - Of 24 practice drawings only one showed the figure at twice its size. The
    workbench accepted that one and six wrong ones, and it refused the other 17.
  - The change could not have altered a result here, because all eleven test
    drawings were right at the first try.
- **A grid with several figures.** No training pair shows one. The rules refuse
  it.
- **Quote-free spellings.** This dataset has one quote, the message of its
  `throw`. Written bare, it raises `ReferenceError: Figure is not defined`. The
  136 datasets hold 122 quotes in all, and none has a bare spelling with the
  same value. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
