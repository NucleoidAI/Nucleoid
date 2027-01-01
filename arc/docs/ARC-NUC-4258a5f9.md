# ARC-NUC-4258a5f9 -- Every Point Gets A Ring

Progress record for ARC training puzzle `4258a5f9`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/4258a5f9.json`](../data/training/4258a5f9.json) |
| Instruction dataset | [`dataset.4258a5f9.json`](../dataset/dataset.4258a5f9.json): the puzzle's 2 original training pairs and its test pair, 12 instances, one per point; one rule decides an object's kind from its volume; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None |
| Solver changes | None applied; one is suggested, not applied: let the agent name an object's input cells instead of typing them; see [Open items](#open-items) |
| Solver runs | 11 local runs of `agentic` on 1-Jan-2027 (UTC): the scored run, an exact match, and ten further runs, eight of them exact matches |
| Updated | 1-Jan-2027 |

## Puzzle

Each training input is a 9 by 9 grid with three or four single gray cells, none
of them at the edge. In the output every gray cell stays where it is, and the
eight cells around it get color 1. No two of these rings overlap.

`/arc-dataset` chose this puzzle by default, among the 277 training puzzles that
were available. Its largest training matrix has the fewest cells, 81. All its
training matrices together have 324, as many as those of several other puzzles,
and its ID comes first.

## Gestalt overview

- **Whole grid.** A few scattered points become as many equal tiles.
- **Figures.** Single gray points in the input. In the output, squares of 3 by 3
  cells, each a ring with its point in the middle.
- **Relations.** The points have nothing to do with each other. Each ring
  belongs to its own point and lies evenly around it.
- **Change.** Nothing moves and nothing goes away. Each point grows by one cell
  in every direction, in a new color.
- **World model.** One object per point, which grows into a whole square. The
  whole picture as one object was tried first and falls short, because its box
  and its volume do not say where its points lie.

## Dataset

The dataset holds the two original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l7544 if $Object.volume@first is 1 else unknown

if $Object.kind is l7544:
    $Object.rim_color is 1
    $Object.x is max of [0, $Object.x@first - 1]
    $Object.y is max of [0, $Object.y@first - 1]
    $Object.width is min of [canvas_width, $Object.x@first + 2] - $Object.x
    $Object.height is min of [canvas_height, $Object.y@first + 2] - $Object.y
    $Object.center_offset is [$Object.x@first - $Object.x, $Object.y@first - $Object.y]
    $Object.volume is $Object.width * $Object.height
else:
    $Object.volume is 0
```

- **Kind.** `l7544` is a single point. The volume alone decides it, and an
  object that joins several cells contradicts it. Any other object is not drawn.
- **Validation.** None, because each point gets its ring on its own.
- **Transformation.** The box grows by one cell on each side, as far as the
  canvas reaches. `rim_color` is the color of the ring, and `center_offset` says
  where in the box the point lies. For a whole ring that is always `[1, 1]`.

The [dataset's page](datasets/4258a5f9.md) describes it in full. The
[dataset grammar](../arc.ebnf) already fits: all 1,909 programs of the 127
datasets derive from it, and each of its 125 narrowings refuses at least one.

The worker tried 67 descriptions of the training inputs with one thing wrong. 35
still give the right picture, and 14 cannot be drawn, because they leave out `x`
or `y`. In the other 18 an object without its volume, or of several cells, is
not drawn.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 1-Jan-2027 06:25 | 0 | 0, an exact match | 147.1s | 26, 3 refused | 443,695 and 11,755 | $0.0078 |
| `further1` | 1-Jan-2027 06:32 | 0 | 0, an exact match | 149.4s | 30, 2 refused | 573,614 and 7,576 | $0.0090 |
| `further2` | 1-Jan-2027 06:28 | 0 | 0, an exact match | 124.6s | 24, 1 refused | 388,549 and 8,190 | $0.0065 |
| `further3` | 1-Jan-2027 06:34 | 0 | 0, an exact match | 141.3s | 24, 1 refused | 491,945 and 8,849 | $0.0074 |
| `further4` | 1-Jan-2027 06:39 | 0 | 0, an exact match | 335.4s | 52, 14 refused | 1,130,339 and 39,597 | $0.0282 |
| `further5` | 1-Jan-2027 06:42 | 0 | 0, an exact match | 249.1s | 47, 10 refused | 1,057,910 and 28,117 | $0.0186 |
| `further6` | 1-Jan-2027 06:47 | 1 | unknown | 523.6s | 58, 24 refused | 1,473,732 and 55,095 | $0.0351 |
| `further7` | 1-Jan-2027 06:48 | 0 | 0, an exact match | 140.9s | 26, 2 refused | 434,998 and 9,595 | $0.0072 |
| `further8` | 1-Jan-2027 06:49 | 1 | unknown | 394.8s | 47, 22 refused | 1,221,611 and 54,190 | $0.0342 |
| `further9` | 1-Jan-2027 06:51 | 0 | 0, an exact match | 130.2s | 23 | 521,386 and 6,624 | $0.0070 |
| `further10` | 1-Jan-2027 06:53 | 0 | 0, an exact match | 160.6s | 29, 6 refused | 924,376 and 14,923 | $0.0125 |

Each run was
`bun --no-env-file run agentic 4258a5f9 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `658892b5` (`nucleoid 1.0.0`), and no dataset changed
during them.

`run` is the scored run. The number of further runs was fixed before the first
of them, and three ran at a time, because the machine has no memory for more.
Nine of the eleven are exact matches. `further6` and `further8` gave up after
their third turn without a prediction. Both typed a point one row or column off,
the workbench refused the description with `cell_mismatch`, and the agent sent
the same matrices again. `further8` never got past the second training pair.
`further6` did in its third turn, ran the rules and drew a practice copy, and
then failed in the same way on the test input.

`further4` and `further5` were caught like that too, and passed after they had
started over.

## Open items

- **Typing matrices is what fails.** This ended both runs that did not pass.
  - Suggested, not applied, as in the
    [record of `cf98881b`](ARC-NUC-cf98881b.md#open-items): in
    `arc/agentic/src/workbench/tools/modeling.ts`, let `instances` take an
    object's input cells by name, as all cells of its color inside its box, and
    build the matrix in the workbench.
  - Over all runs, 73 descriptions were refused for a cell in the wrong place,
    44 of the second training pair and 29 of the test input. 54 of them repeated
    the last description of the same input. Of 47 points typed in the wrong
    place on the training pairs, 40 had a statement in the same call that named
    the right one.
- **A point at the edge.** No training pair shows one. The rules cut its ring
  off there, because every output keeps the size of its input.
- **Two points that touch.** No training pair shows them either. The later ring
  would cover the other point.
- **Quote-free spellings.** This dataset has no quote. The 127 datasets hold 114
  quotes in all, and none has a bare spelling with the same value. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
