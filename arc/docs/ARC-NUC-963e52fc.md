# ARC-NUC-963e52fc -- The Band Runs on to Twice the Width

Progress record for ARC training puzzle `963e52fc`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/963e52fc.json`](../data/training/963e52fc.json) |
| Instruction dataset | [`dataset.963e52fc.json`](../dataset/dataset.963e52fc.json): the puzzle's 3 original training pairs and its test pair, 4 instances, one band per pair; one rule decides an object's kind from its volume and its period; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None |
| Solver changes | None |
| Solver runs | 11 local runs of `agentic` on 31-Dec-2026 (UTC): the scored run and ten further runs, all exact matches |
| Updated | 31-Dec-2026 |

## Puzzle

Each training input shows one band, one or two rows high, that reaches from the
left edge of the grid to the right one. Its colors start over after every two or
three columns. The output has the same rows and twice as many columns, and the
pattern goes on in its rhythm to the new right edge.

The inputs have 5 rows and 6, 7, and 8 columns. In the second and the third pair
the grid ends inside a repetition, so the output is not the band set twice side
by side.

`/arc-dataset` chose this puzzle by default, among the 287 training puzzles that
were available. Its largest training matrix has the fewest cells, 80. All its
training matrices together have 315.

## Gestalt overview

- **Whole grid.** One colored band across an otherwise empty grid. The output is
  the same picture on a canvas of twice the width.
- **Figures.** The band, and within it a short tile that starts over again and
  again.
- **Relations.** The band touches both side edges, and each column looks like
  the one a period to its left.
- **Change.** The canvas grows to the right, and the pattern runs on into the
  new half. Nothing already there changes.
- **World model.** One object per grid, the whole band. This big-picture model
  was the start, and it was enough. Nothing finer is needed.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries and `period`, the smallest number of
columns after which the pattern starts over:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, period: int):

$Object.kind is l9100 if $Object.volume@first is canvas_width * $Object.height and $Object.period in 1..<canvas_width else unknown

if $Object.kind is l9100:
    $Object.width is $Object.width@first * 2
    $Object.volume is $Object.volume@first * 2
else:
    $Object.volume is 0
```

- **Kind.** `l9100` is a pattern that repeats. Its rows are full from edge to
  edge of the grid, and it starts over before the right edge. A single color, a
  half, or one tile of the band has too few cells for that. It stays `unknown`
  and is not drawn.
- **Transformation.** Width and volume double. The state keeps `period`, which
  says what each new column shows.
- **No validation rule.** The kind already asks for all that the rules assume of
  the measured numbers. The dataset therefore holds no quote.

The [README](../README.md#instruction-datasets) describes the dataset in full.
The [dataset grammar](../arc.ebnf) already fits: all 1,740 programs of the 117
datasets derive from it, and each of its 125 narrowings refuses at least one.

The caller sent the first version back. It described the tile by a list with the
number of cells in each of its columns. In every training pair these numbers
equal the band's height, so only the length of the list said something new. The
worker had also remembered, wrongly, that the test pattern has empty cells. The
second version takes that length as one number, for reasons from the training
pairs alone. The worker had already seen the test pair by then, and no script of
the revision read it before the rules were fixed again.

The worker tried 62 wrong descriptions of the training bands that the solver's
measuring lets pass. In 43 of them nothing is drawn, 7 still give the right
output, and 12 give a wrong one. These 12 name another period within the grid.
Of all 2,110 ways to split the first two training bands into two objects, 2,109
draw nothing, and the split by rows gives the right output.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 31-Dec-2026 20:03 | 0 | 0, an exact match | 92.8s | 22 | 385,243 and 3,228 | $0.0060 |
| `further1` | 31-Dec-2026 20:05 | 0 | 0, an exact match | 105.1s | 24 | 382,405 and 3,533 | $0.0077 |
| `further2` | 31-Dec-2026 20:04 | 0 | 0, an exact match | 157.5s | 36 | 594,951 and 3,508 | $0.0096 |
| `further3` | 31-Dec-2026 20:06 | 0 | 0, an exact match | 103.8s | 17 | 231,679 and 2,748 | $0.0044 |
| `further4` | 31-Dec-2026 20:07 | 0 | 0, an exact match | 82.7s | 19 | 254,335 and 2,734 | $0.0047 |
| `further5` | 31-Dec-2026 20:08 | 0 | 0, an exact match | 94.2s | 16 | 233,618 and 2,930 | $0.0062 |
| `further6` | 31-Dec-2026 20:09 | 0 | 0, an exact match | 119.6s | 21 | 355,710 and 4,554 | $0.0120 |
| `further7` | 31-Dec-2026 20:10 | 0 | 0, an exact match | 97.0s | 18 | 274,878 and 2,883 | $0.0060 |
| `further8` | 31-Dec-2026 20:13 | 0 | 0, an exact match | 105.5s | 18 | 284,356 and 3,552 | $0.0079 |
| `further9` | 31-Dec-2026 20:13 | 0 | 0, an exact match | 151.3s | 21 | 353,554 and 3,522 | $0.0103 |
| `further10` | 31-Dec-2026 20:16 | 0 | 0, an exact match | 99.0s | 22 | 372,724 and 2,629 | $0.0080 |

Each run was
`bun --no-env-file run agentic 963e52fc --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `82eac898` (`nucleoid 1.0.0`), and no dataset
changed during them. The dataset was written on the runtime before
[NUC 295](../../docs/nuc-0295.md), and the runtime with it gives every state
again.

`run` is the scored run. The number of further runs was fixed before the first
of them, and three ran at a time, because the machine has no memory for more.
All eleven are exact matches, and the solver refused no call.

## Open items

- **A wrong period.** Every column of a full band has as many cells as the next,
  so none of the measured numbers contradicts a wrong period. In a training pair
  the output shows it, but the test input has none to compare with.
- **A pattern with empty cells, or one that does not reach both edges.** The
  rules leave it undrawn. No training pair shows one.
- **Quote-free spellings.** This dataset has no quote. The 117 datasets hold 107
  in all, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
