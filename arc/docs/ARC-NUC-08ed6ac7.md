# ARC-NUC-08ed6ac7 -- Bars Colored By Their Rank In Length

Progress record for ARC training puzzle `08ed6ac7`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/08ed6ac7.json`](../data/training/08ed6ac7.json) |
| Instruction dataset | [`dataset.08ed6ac7.json`](../dataset/dataset.08ed6ac7.json): the puzzle's 2 original training pairs and its test pair, 12 instances, one per bar; one rule decides an object's kind from its box and volume; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None |
| Solver changes | None applied; one is suggested, not applied: let the agent name an object's input cells instead of typing them; see [Open items](#open-items) |
| Solver runs | 11 local runs of `agentic` on 1-Jan-2027 (UTC): the scored run, an exact match, and ten further runs, eight of them exact matches |
| Updated | 1-Jan-2027 |

## Puzzle

Each training input is a 9 by 9 grid with four gray bars. They are one cell
wide, two to nine cells long, and stand on the bottom row with a gap of one
column between them. No two bars of a grid have the same length. The output
shows the same bars in the same places, and only their colors change: the
longest bar gets color 1, the next one 2, then 3, and the shortest 4.

`/arc-dataset` chose this puzzle by default, among the 279 training puzzles that
were available. Its largest training matrix has the fewest cells, 81. All its
training matrices together have 324, as many as those of several other puzzles,
and its ID comes first.

## Gestalt overview

- **Whole grid.** A bar chart in gray. The output is the same chart in four
  colors.
- **Figures.** Four upright bars of different lengths on one base line.
- **Relations.** What matters is the order of the bars by length, not the length
  itself: a bar of eight cells is second in the first pair and first in the
  second.
- **Change.** Nothing moves. Each bar takes the number of its rank as its color.
- **World model.** One object per bar. The whole chart as one object was tried
  first and falls short, because its box and its volume do not say how long each
  bar is.

## Dataset

The dataset holds the two original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries and the color:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, color: int):

$Object.kind is l8001 if [$Object.width, $Object.height].sort() is [1, $Object.volume] else unknown

if $Object.kind is not l8001 or not exactly 1 bar in Object: bar.volume is $Object.volume:
    throw 'Object {{$Object.id}} must be one whole bar with a length of its own'

if $Object.kind is l8001:
    $Object.color is count bar in Object: bar.volume >= $Object.volume
```

- **Kind.** `l8001` is a straight bar. The box and the volume decide it, in
  either direction.
- **Validation.** Each object must be one whole bar, with a length that no other
  bar has. The color counts the objects, so two bars described as one would
  shift the ranks of the others.
- **Transformation.** One statement: the color is the number of bars that are at
  least as long as this one, itself included.

The [dataset's page](datasets/08ed6ac7.md) describes it in full. The
[dataset grammar](../arc.ebnf) already fits: all 1,884 programs of the 125
datasets derive from it, and each of its 125 narrowings refuses at least one.

The worker tried 94 descriptions of the training inputs with one thing wrong.
The rules refuse 52 of them, 24 still give the right picture, and 16 cannot be
drawn. 2 give a wrong picture: a bar that is cut into two parts of new lengths.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 1-Jan-2027 04:43 | 0 | 0, an exact match | 201.3s | 23 | 374,368 and 7,986 | $0.0060 |
| `further1` | 1-Jan-2027 04:53 | 0 | 0, an exact match | 201.2s | 23, 1 refused | 349,872 and 8,161 | $0.0078 |
| `further2` | 1-Jan-2027 04:59 | 0 | 0, an exact match | 492.8s | 64, 15 refused | 1,172,033 and 44,564 | $0.0265 |
| `further3` | 1-Jan-2027 05:07 | 0 | 0, an exact match | 142.1s | 20 | 264,934 and 6,727 | $0.0051 |
| `further4` | 1-Jan-2027 05:09 | 0 | 0, an exact match | 134.8s | 21 | 311,155 and 6,801 | $0.0054 |
| `further5` | 1-Jan-2027 05:11 | 0 | 0, an exact match | 281.4s | 39, 8 refused | 585,654 and 25,203 | $0.0147 |
| `further6` | 1-Jan-2027 05:13 | 0 | 0, an exact match | 156.2s | 22 | 365,616 and 8,827 | $0.0075 |
| `further7` | 1-Jan-2027 05:18 | 1 | unknown | 423.9s | 40, 24 refused | 681,791 and 56,202 | $0.0269 |
| `further8` | 1-Jan-2027 05:20 | 0 | 0, an exact match | 381.0s | 50, 18 refused | 811,297 and 46,386 | $0.0254 |
| `further9` | 1-Jan-2027 05:27 | 0 | 0, an exact match | 138.2s | 25, 3 refused | 486,085 and 12,536 | $0.0098 |
| `further10` | 1-Jan-2027 05:31 | 1 | unknown | 310.1s | 39, 23 refused | 570,705 and 52,101 | $0.0265 |

Each run was
`bun --no-env-file run agentic 08ed6ac7 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `0cae3689` (`nucleoid 1.0.0`), and no dataset changed
during them.

`run` is the scored run. The number of further runs was fixed before the first
of them, and three ran at a time, because the machine has no memory for more.
Nine of the eleven are exact matches. `further7` and `further10` gave up after
their third turn without a prediction. In every turn the agent typed one bar of
a training pair one column off, the workbench refused the description with
`cell_mismatch`, and the agent sent the same matrices again. Neither run got as
far as running the rules.

`further2`, `further5` and `further8` were caught in the same way for one or two
turns, and passed after they had started over. In the other six runs no
description was refused.

## Open items

- **Typing matrices is what fails.** This ended both runs that did not pass.
  - Suggested, not applied, as in the
    [record of `cf98881b`](ARC-NUC-cf98881b.md#open-items): in
    `arc/agentic/src/workbench/tools/modeling.ts`, let `instances` take an
    object's input cells by name, as all cells of its color inside its box, and
    build the matrix in the workbench.
  - Over all runs, 80 descriptions of training pairs were refused, each for one
    bar in a wrong place. In all 80 the bar's own statement in the same call
    named the right place, size, and color. 66 repeated the last description of
    the same pair.
- **Two bars of one length.** No training pair shows them. The rules refuse such
  a grid, because the pairs leave open which color the two would get.
- **A bar cut in two.** When both parts have lengths of their own, the rules
  take them for two bars. A training output shows the mistake, a test input does
  not.
- **Quote-free spellings.** The one quote of this dataset is the message of its
  `throw`, and its bare spelling is a `SyntaxError`. The 125 datasets hold 113
  quotes in all, and none has a bare spelling with the same value. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
