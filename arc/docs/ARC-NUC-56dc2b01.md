# ARC-NUC-56dc2b01 -- A Figure Slid To A Line And Closed In By Another

Progress record for ARC training puzzle `56dc2b01`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/56dc2b01.json`](../data/training/56dc2b01.json) |
| Instruction dataset | [`dataset.56dc2b01.json`](../dataset/dataset.56dc2b01.json): the puzzle's 3 original training pairs and its test pair, 8 instances, two per pair, the figure and the line; one rule decides each object's kind from its box and its volume; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None |
| Solver changes | None applied; six are suggested, not applied, as in earlier records: two checks of a drawing, no submission over a refused test drawing, a stricter count of repeated drawings, naming cells instead of typing a matrix, no kind with the name of a bound object, and a limit on examples; see [Open items](#open-items) |
| Solver runs | 11 local runs of `agentic` on 1-Jan-2027 (UTC): the scored run, an exact match, and ten further runs, four of them exact matches |
| Updated | 1-Jan-2027 |

## Puzzle

Each training input shows a figure of color 3 and a straight line of color 2
that runs across the whole grid, as a row or as a column. In the output the
figure has moved straight toward the line until it touches it. A new line of
color 8, as long as the first and parallel to it, stands right behind the
figure, on its other side. The line of color 2 stays where it is.

`/arc-dataset` chose this puzzle by default, among the 260 training puzzles that
were available. Its largest training matrix has the fewest cells, 85.

## Gestalt overview

- **Whole grid.** A figure stands apart from a line that crosses the grid. In
  the output the same figure stands between two lines.
- **Figures.** The figure and the line are seen first. Nothing else is on the
  grid.
- **Relations.** The line gives the figure its direction, and its place along
  the line stays the same. Both lines touch the figure, one on each side.
- **Change.** The figure slides to the line until the two touch. A second line,
  in color 8, closes the side that it came from.
- **World model.** The objects are the two shapes seen first. The second line
  has no cell in the input, so it is no object of its own. The line gains it, as
  its mirror image over the figure.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l8001 if [$Object.width@first, $Object.height@first].sort() is [1, $Object.volume@first] else l9100

if $Object.kind is null or not exactly 1 twin in Object: twin.kind is $Object.kind:
    throw 'Object {{$Object.id}} must be the only line or the only figure on its canvas'

if $Object.kind is l8001:
    $Object.mirror_color is 8
    $Object.orientation is 0
    $Object.volume is 2 * $Object.volume@first

if $Object.kind is l8001 and $Object.width@first is 1:
    $Object.mirror_direction is left if (the figure in Object: figure.kind is l9100).x@first < $Object.x@first else right
    $Object.width is (the figure in Object: figure.kind is l9100).width + 2
    $Object.x is $Object.x@first - ($Object.width - 1 if $Object.mirror_direction is left else 0)

if $Object.kind is l8001 and $Object.height@first is 1:
    $Object.mirror_direction is up if (the figure in Object: figure.kind is l9100).y@first < $Object.y@first else down
    $Object.height is (the figure in Object: figure.kind is l9100).height + 2
    $Object.y is $Object.y@first - ($Object.height - 1 if $Object.mirror_direction is up else 0)

if $Object.kind is l9100:
    $Object.x is $Object.x@first if (the line in Object: line.kind is l8001).width@first > 1 else (the line in Object: line.kind is l8001).x + 1
    $Object.y is $Object.y@first if (the line in Object: line.kind is l8001).height@first > 1 else (the line in Object: line.kind is l8001).y + 1
```

- **Kind.** `l8001` is a line, one cell thick and without a gap. Every other
  object is a figure, `l9100`.
- **Validation.** Each object must be the only line or the only figure, because
  each of them reads the other.
- **Transformation.** The line becomes a pair of lines, as far apart as the
  figure is wide or high. The figure starts one cell past the first of them.
- **Created entries.** `mirror_direction` says on which side the new line
  stands, and `mirror_color` is its color.

The [dataset's page](datasets/56dc2b01.md) describes it in full. The
[dataset grammar](../arc.ebnf) already fits: all 2,190 programs of the 144
datasets derive from it, and each of its 128 narrowings refuses at least one.

The worker also ran 60 wrong descriptions of the training inputs, and none gives
a wrong picture. The rules refused 33 of them, 15 leave an object without a
place, and 12 differ only in the orientation, which no rule reads.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 1-Jan-2027 21:43 | 0 | 0, an exact match | 285.6s | 49, 4 refused | 1,195,125 and 12,650 | $0.0151 |
| `further1` | 1-Jan-2027 21:50 | 0 | 0, an exact match | 112.5s | 21, 1 refused | 411,941 and 5,967 | $0.0075 |
| `further2` | 1-Jan-2027 21:51 | 1 | unknown | 408.4s | 91, 33 refused | 2,684,670 and 31,014 | $0.0336 |
| `further3` | 1-Jan-2027 21:49 | 1 | unknown | 324.1s | 74, 20 refused | 1,365,504 and 29,203 | $0.0256 |
| `further4` | 1-Jan-2027 21:55 | 0 | 0, an exact match | 302.0s | 43, 9 refused | 857,489 and 14,111 | $0.0121 |
| `further5` | 1-Jan-2027 22:01 | 0 | 0, an exact match | 249.2s | 61, 4 refused | 1,566,643 and 18,873 | $0.0194 |
| `further6` | 1-Jan-2027 22:03 | 8 | 8 | 315.3s | 88, 9 refused | 2,915,152 and 37,067 | $0.0373 |
| `further7` | 1-Jan-2027 22:07 | 8 | 8 | 202.8s | 67, 1 refused | 2,269,707 and 24,479 | $0.0226 |
| `further8` | 1-Jan-2027 22:10 | 1 | unknown | 371.8s | 164, 2 refused | 3,522,932 and 17,861 | $0.0416 |
| `further9` | 1-Jan-2027 22:10 | 4 | 4 | 124.6s | 23, 1 refused | 430,778 and 5,922 | $0.0070 |
| `further10` | 1-Jan-2027 22:11 | 0 | 0, an exact match | 162.2s | 21, 1 refused | 491,061 and 10,428 | $0.0115 |

Each run was
`bun --no-env-file run agentic 56dc2b01 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `d2480a0f` (`nucleoid 1.0.0`), and no dataset changed
during them.

`run` is the scored run. The number of further runs was fixed before the first
of them, and three ran at a time, because the machine has no memory for more.
Five of the eleven are exact matches, two in the first turn and three in the
second, the scored run among them. The state of the line stands for two lines,
and that drawing is what failed most. In seven runs the agent drew only one of
the two, in 86 refused drawings. Of the 20 drawings of such a pair for practice,
15 were refused as well.

- `further7` (8) submitted a single line that the workbench had refused, with a
  turn left. It had sent the same cells 44 times before.
- `further6` (8) sent one wide row 43 times. Then it drew both lines in each
  other's color, and the workbench accepted them.
- `further9` (4) drew the second line at a right angle to the first. Box and
  volume fit, so the workbench accepted it.
- `further2` had no prediction. In its first turn it named the kinds `line` and
  `figure`, like the objects that the rules bind, so neither object found the
  other. The other two turns were lost to wrongly typed matrices of the test
  figure.
- `further3` had no prediction. Its first turn ended with single lines, the
  other two with wrongly typed matrices.
- `further8` had no prediction. Two turns ended with single lines, and in the
  third it read 110 examples and did nothing else.

## Open items

- **Drawings with the right box and volume pass.** This ended `further6` and
  `further9`. Suggested, not applied, as in the
  [record of `760b3cac`](ARC-NUC-760b3cac.md#open-items): in
  `arc/agentic/src/workbench/findings.ts`, let `misdrawn` require that an
  object's own cells stay, and that a drawing is its own mirror image, where the
  training drawings show it. The first check would refuse the drawing of
  `further6`, the second that of `further9`.
- **Submissions over open checks.** This ended `further7`. Suggested, not
  applied, as in the [record of `9172f3a0`](ARC-NUC-9172f3a0.md#open-items): in
  `arc/agentic/src/workbench/tools/composition.ts`, let `submit` accept no
  override of a `drawing_mismatch` on a test drawing while a turn is left.
- **Repeated drawings.** Suggested, not applied, as in the
  [record of `3ac3eb23`](ARC-NUC-3ac3eb23.md#open-items): in
  `arc/agentic/src/workbench/workbench.ts`, count a drawing with the same cells
  as a repetition, whatever empty rows it has.
- **Typed matrices.** They cost six turns, two each of `further2` and `further3`
  and one each of `further4` and `further6`. Suggested, not applied, as in the
  [record of `cf98881b`](ARC-NUC-cf98881b.md#open-items): in
  `arc/agentic/src/workbench/tools/modeling.ts`, let `instances` take an
  object's input cells by its colors and its box. Here each object has a color
  of its own.
- **Kinds named like a bound object.** Suggested, not applied, as in the
  [record of `3618c87e`](ARC-NUC-3618c87e.md#open-items): in the same file, let
  `define` refuse rules in which a kind has the name of an object that a rule
  binds.
- **Examples without end.** Suggested, not applied, as in the
  [record of `bd4472b8`](ARC-NUC-bd4472b8.md#open-items): in
  `arc/agentic/src/workbench/tools/study.ts`, refuse further unrelated examples
  after a set number.
- **Two lines in one state.** The state of the line gives the box and the volume
  of the pair, but does not say that it is two lines. No run changes the dataset
  of its own round, so it stays open whether a list of both places, or a second
  line that belongs to the figure, would be easier to draw.
- **What no pair shows.** A figure that is itself a straight bar would count as
  a second line and be refused. A figure with no free row or column behind it
  would put the second line outside the grid.
- **Quote-free spellings.** This dataset has one quote, the message of its
  `throw`. Its bare spelling throws `class Object` instead. The 144 datasets
  hold 130 quotes in all, and none has a bare spelling with the same value. The
  Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
