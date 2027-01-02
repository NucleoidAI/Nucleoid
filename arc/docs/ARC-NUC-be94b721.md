# ARC-NUC-be94b721 -- The Figure With The Most Cells Cut Out

Progress record for ARC training puzzle `be94b721`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/be94b721.json`](../data/training/be94b721.json) |
| Instruction dataset | [`dataset.be94b721.json`](../dataset/dataset.be94b721.json): the puzzle's 4 original training pairs and its test pair, 16 instances, one per figure; one rule decides each object's kind by comparing the numbers of cells; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None |
| Solver changes | None applied; two are suggested, not applied, as in earlier records: name an object's input cells instead of typing a matrix, or at least report where a misplaced cell belongs, and a limit on examples; see [Open items](#open-items) |
| Solver runs | 11 local runs of `agentic` on 2-Jan-2027 (UTC): the scored run, an exact match, and ten further runs, six of them exact matches |
| Updated | 2-Jan-2027 |

## Puzzle

Each training input is a grid with three figures, each of one color and each
color once. The output shows the figure with the most cells alone, cut out to
its own box of two or three columns and three or four rows. The other two are
gone. In each pair one figure has more cells than the others. In the second pair
its box is not the largest, so the cells count and not the box.

`/arc-dataset` chose this puzzle by default, among the 256 training puzzles that
were available. Its largest training matrix has the fewest cells, 91, and among
the puzzles of that size its training matrices together have the fewest, 309.

## Gestalt overview

- **Whole grid.** A few colored figures lie apart on an empty ground. The output
  shows one of them, close up.
- **Figures.** Each figure is one piece in a color of its own.
- **Relations.** The figures are compared by size, and one leads.
- **Change.** The largest figure is cut out to its box. The others vanish with
  the ground.
- **World model.** Each object is one whole figure. The whole grid as one object
  falls short, because its box and its number of cells do not say which figure
  stays. Nothing finer than a figure is needed.

## Dataset

The dataset holds the four original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries and the color:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, color: int):

$Object.kind is l2163 if exactly 1 figure in Object: figure.volume@first >= $Object.volume@first else l1548

if not exactly 1 figure in Object: figure.color > 0 and figure.color is $Object.color:
    throw 'Object {{$Object.id}} must hold all cells of one color'

$Object.x is 0

$Object.y is 0

if $Object.kind is not l2163:
    $Object.volume is 0
```

- **Kind.** `l2163` is the largest figure, the one that no other reaches in its
  number of cells. `l1548` is any other.
- **Validation.** Each color belongs to one object, so a figure that is cut in
  two or joined with another is refused.
- **Transformation.** Every figure gets the place at the output's origin, and
  all but the largest lose their cells.

The [dataset's page](datasets/be94b721.md) describes it in full. The
[dataset grammar](../arc.ebnf) already fits: all 2,251 programs of the 148
datasets derive from it, and each of its 129 narrowings refuses at least one.

The worker also ran 152 descriptions of the training inputs, 148 of them wrong.
Of all, 64 are refused, 68 give the right output, 12 draw nothing, and 8 draw
the figure without its width or height in the state. None draws a wrong picture.
Without the color, 11 of 140 do.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 2-Jan-2027 00:53 | 0 | 0, an exact match | 133.2s | 20 | 432,681 and 6,319 | $0.0063 |
| `further1` | 2-Jan-2027 00:56 | 1 | unknown | 564.0s | 165, 61 refused | 9,739,354 and 58,946 | $0.0801 |
| `further2` | 2-Jan-2027 00:58 | 0 | 0, an exact match | 266.3s | 57, 13 refused | 2,341,516 and 24,494 | $0.0298 |
| `further3` | 2-Jan-2027 00:56 | 0 | 0, an exact match | 131.0s | 21 | 665,805 and 5,873 | $0.0111 |
| `further4` | 2-Jan-2027 01:03 | 0 | 0, an exact match | 160.6s | 37, 1 refused | 804,324 and 7,763 | $0.0091 |
| `further5` | 2-Jan-2027 01:05 | 1 | unknown | 386.8s | 81, 26 refused | 2,656,778 and 37,410 | $0.0334 |
| `further6` | 2-Jan-2027 01:06 | 1 | unknown | 437.3s | 75, 33 refused | 1,798,377 and 49,153 | $0.0325 |
| `further7` | 2-Jan-2027 01:09 | 0 | 0, an exact match | 255.1s | 40, 10 refused | 763,699 and 18,243 | $0.0145 |
| `further8` | 2-Jan-2027 01:14 | 0 | 0, an exact match | 365.2s | 157, 17 refused | 5,376,566 and 29,661 | $0.0453 |
| `further9` | 2-Jan-2027 01:15 | 1 | unknown | 343.9s | 96, 25 refused | 15,958,296 and 27,621 | $0.1041 |
| `further10` | 2-Jan-2027 01:21 | 0 | 0, an exact match | 134.7s | 28, 4 refused | 880,418 and 10,851 | $0.0126 |

Each run was
`bun --no-env-file run agentic be94b721 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `e25d2088` (`nucleoid 1.0.0`), and no dataset changed
during them.

`run` is the scored run. The number of further runs was fixed before the first
of them, and three ran at a time, because the machine has no memory for more.
Seven of the eleven are exact matches: four in the first turn, the scored run
among them, `further2` and `further7` in the second, and `further8` in the
third. The other four had no prediction. Whatever was submitted was right.

One mistake cost the rest, and only `run` and `further3` did not make it. The
agent types each figure into a matrix as large as the grid, and set one row of a
figure, or all of it, one column too far to the left. The workbench refused 129
such descriptions, 70 of training pairs and 59 of the test input. In 85 of 106
direct retries the agent sent the same matrices again. This ended 14 turns: all
three of `further1`, `further5` and `further6`, two of `further9`, and one each
of `further2`, `further7` and `further8`.

`further8` and `further9` each lost another turn to the tool `examples`, with
111 and 59 calls.

## Open items

- **Typed matrices.** This decided all four runs without a prediction.
  Suggested, not applied, as in the
  [record of `cf98881b`](ARC-NUC-cf98881b.md#open-items): in
  `arc/agentic/src/workbench/tools/modeling.ts`, let `instances` take an
  object's input cells by its colors and its box. Here each figure has a color
  of its own, and its described box and number of cells were right in 114 of the
  129 refused descriptions. A smaller step, as in the
  [record of `dc1df850`](ARC-NUC-dc1df850.md#open-items): report the cells that
  no matrix covers along with a misplaced one. Here as many cells were uncovered
  as misplaced in 121 of the 129, and the answer named only the wrong place.
- **Examples without end.** Suggested, not applied, as in the
  [record of `bd4472b8`](ARC-NUC-bd4472b8.md#open-items): in
  `arc/agentic/src/workbench/tools/study.ts`, refuse further unrelated examples
  after a set number. It cost two turns here.
- **Equal figures.** No pair shows two largest figures. The rules then draw
  nothing.
- **A color given as a list.** An object of two colors that states a list with
  one of them, `color=[2]`, passes the validation rule.
- **Quote-free spellings.** This dataset has one quote, the message of its
  `throw`. Its bare spelling is a `SyntaxError` at the keyword `of`. The 148
  datasets hold 133 quotes in all, and none has a bare spelling with the same
  value. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
