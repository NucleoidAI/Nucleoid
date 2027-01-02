# ARC-NUC-5168d44c -- A Ring Moves On To The Next Dot

Progress record for ARC training puzzle `5168d44c`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/5168d44c.json`](../data/training/5168d44c.json) |
| Instruction dataset | [`dataset.5168d44c.json`](../dataset/dataset.5168d44c.json): the puzzle's 3 original training pairs and its test pair, 8 instances, the line and the ring of each pair; one rule decides each object's kind from its box and its number of cells; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None |
| Solver changes | None |
| Solver runs | 11 local runs of `agentic` on 2-Jan-2027 (UTC), all exact matches: the scored run and ten further runs |
| Updated | 2-Jan-2027 |

## Puzzle

Each training input shows a line of dots in color 3, one on every second cell of
a row or a column, and a square frame of eight cells in color 2 around one of
the dots. In the output the frame stands around the next dot: two cells to the
right when the dots form a row, two cells down when they form a column. The dots
stay where they are, and the grid keeps its size.

`/arc-dataset` chose this puzzle by default, among the 255 training puzzles that
were available. Its largest training matrix has the fewest cells, 91.

## Gestalt overview

- **Whole grid.** A dotted line runs over an empty ground, and a square ring
  sits on it. The output is the same picture with the ring further on.
- **Figures.** The line of dots and the ring.
- **Relations.** The ring stands around one dot of the line.
- **Change.** The ring moves on to the next dot, to the right or down. The line
  stays.
- **World model.** Each object is one of the two figures. The whole grid as one
  object falls short, because one figure moves and the other does not. The dot
  in the ring's hole belongs to the line, and nothing finer is needed.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l8001 if 1 in [$Object.width, $Object.height] else l9100 if $Object.volume is $Object.width * $Object.height - 1 else unknown

if $Object.kind is not l9100 and ($Object.kind is not l8001 or not exactly 1 line in Object: line.kind is l8001):
    throw 'Object {{$Object.id}} must be a ring around one empty cell or the only dotted line on its canvas'

if $Object.kind is l8001:
    $Object.step_x is ($Object.width - 1) / ($Object.volume - 1)
    $Object.step_y is ($Object.height - 1) / ($Object.volume - 1)

if $Object.kind is l9100:
    $Object.x is $Object.x@first + (the line in Object: line.kind is l8001).step_x
    $Object.y is $Object.y@first + (the line in Object: line.kind is l8001).step_y
```

- **Kind.** `l8001` is the line, one cell thick. `l9100` is the ring, whose box
  is full but for one cell. Anything else is `unknown`.
- **Validation.** Each object is a ring or the only line. So dots described one
  by one are refused, and so is a ring described with the dot in its hole.
- **Transformation.** The line says how far its dots lie apart, and the ring
  takes one such step. Across the line the step is 0.

The [dataset's page](datasets/5168d44c.md) describes it in full. The
[dataset grammar](../arc.ebnf) already fits: all 2,264 programs of the 149
datasets derive from it, and each of its 129 narrowings refuses at least one.

The worker also ran 94 descriptions of the training inputs that the solver's
measuring lets pass. Of these, 52 are refused, 18 give the right output, 19 give
no place to draw at, and 5 give a wrong output. Those five leave input cells
without an object, which the solver's check `uncovered_cells` reports.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 2-Jan-2027 01:48 | 0 | 0, an exact match | 136.6s | 19, 1 refused | 351,573 and 5,886 | $0.0156 |
| `further1` | 2-Jan-2027 01:50 | 0 | 0, an exact match | 123.5s | 24, 4 refused | 568,670 and 7,642 | $0.0194 |
| `further2` | 2-Jan-2027 01:53 | 0 | 0, an exact match | 131.9s | 25, 1 refused | 504,098 and 5,887 | $0.0156 |
| `further3` | 2-Jan-2027 01:52 | 0 | 0, an exact match | 271.0s | 24, 4 refused | 568,670 and 7,645 | $0.0278 |
| `further4` | 2-Jan-2027 01:57 | 0 | 0, an exact match | 127.7s | 19, 1 refused | 360,290 and 5,542 | $0.0134 |
| `further5` | 2-Jan-2027 01:59 | 0 | 0, an exact match | 138.1s | 21, 1 refused | 377,470 and 5,127 | $0.0161 |
| `further6` | 2-Jan-2027 02:01 | 0 | 0, an exact match | 149.0s | 19 | 325,243 and 6,119 | $0.0160 |
| `further7` | 2-Jan-2027 02:02 | 0 | 0, an exact match | 183.3s | 19, 1 refused | 357,354 and 5,166 | $0.0141 |
| `further8` | 2-Jan-2027 02:06 | 0 | 0, an exact match | 174.0s | 22, 1 refused | 504,692 and 5,275 | $0.0177 |
| `further9` | 2-Jan-2027 02:07 | 0 | 0, an exact match | 152.9s | 25 | 460,730 and 5,547 | $0.0181 |
| `further10` | 2-Jan-2027 02:10 | 0 | 0, an exact match | 122.2s | 19, 1 refused | 360,350 and 6,694 | $0.0156 |

Each run was
`bun --no-env-file run agentic 5168d44c --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `105218a7` (`nucleoid 1.0.0`), and no dataset changed
during them.

`run` is the scored run. The number of further runs was fixed before the first
of them, and three ran at a time, because the machine has no memory for more.
All eleven are exact matches, each in its first turn. The workbench refused 15
calls in all, at most four in a run: 8 repeated a practice drawing that was
already made, and 7 described the test input with cells in a wrong place.

## Open items

- **The direction.** The training pairs would also fit a move toward the end of
  the line that has more dots. The dataset takes the plain reading, right or
  down.
- **The last dot.** No ring stands around the last dot, so the pairs leave open
  where it would go from there.
- **Quote-free spellings.** This dataset has one quote, the message of its
  `throw`. Its bare spelling throws the class `Object` instead of the message.
  The 149 datasets hold 134 quotes in all, and none has a bare spelling with the
  same value. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
