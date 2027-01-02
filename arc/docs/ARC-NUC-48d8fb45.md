# ARC-NUC-48d8fb45 -- The Figure Under The Gray Cell Cut Out

Progress record for ARC training puzzle `48d8fb45`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/48d8fb45.json`](../data/training/48d8fb45.json) |
| Instruction dataset | [`dataset.48d8fb45.json`](../dataset/dataset.48d8fb45.json): the puzzle's 3 original training pairs and its test pair, 14 instances, the figures of each pair and its gray cell; one rule decides each object's kind from the color and place of the gray cell; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None |
| Solver changes | None applied; three are suggested, not applied, as in earlier records: let the agent name an object's cells instead of typing them, or at least report where a misplaced cell belongs, limit the examples it reads, and report a test input for which nothing is drawn; see [Open items](#open-items) |
| Solver runs | 11 local runs of `agentic` on 2-Jan-2027 (UTC): the scored run, which ended without a prediction, and ten further runs, two of them exact matches and eight without a prediction |
| Updated | 2-Jan-2027 |

## Puzzle

Each of the three training inputs shows two or three figures in one shared color
on an empty ground of ten by ten cells. Each figure fills a box of three by
three cells. A single gray cell, color 5, stands on top of one of them, above
the middle of its box. The output is that figure, cut out to its box, and the
gray cell and the other figures are gone. Four of the seven figures hang
together only at corners.

`/arc-dataset` chose this puzzle by default, among the 249 training puzzles that
were available. Its largest training matrix has the fewest cells, 100. Among the
puzzles of that size its training matrices together have the fewest, 327, as
those of two others do, and it has the lowest ID of the three.

## Gestalt overview

- **Whole grid.** A few small figures, all in one color, lie scattered on an
  empty ground, and a single gray cell stands out. The output shows one of the
  figures, cut out to its box.
- **Figures.** Two or three patterns of the same size and color, and the gray
  cell.
- **Relations.** The gray cell sits right on top of one figure and points it
  out. The figures do not touch each other.
- **Change.** The grid shrinks to the figure under the gray cell, which keeps
  its shape and its color. Everything else is gone.
- **World model.** Each object is one whole figure or the gray cell. The whole
  grid as one object falls short, because its box and its number of cells do not
  say which figure stays.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries and the color, as that of
[`be94b721`](datasets/be94b721.md) does:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, color: int):

$Object.kind is l2163 if any marker in Object: marker.color is 5 and marker.y@first + 1 is $Object.y@first and marker.x@first in $Object.x@first..<$Object.x@first + $Object.width else l1548

if $Object.color not in 1..=9:
    throw 'Object {{$Object.id}} must be a figure or the gray cell, in one color'

if $Object.kind is l2163 and not exactly 1 figure in Object: figure.kind is l2163:
    throw 'Figure {{$Object.id}} must be the only figure under a gray cell'

if $Object.kind is l2163:
    $Object.x is 0
    $Object.y is 0
    $Object.volume is $Object.volume@first
else:
    $Object.volume is 0
```

- **Kind.** `l2163` is the figure with the gray cell right above its box.
  `l1548` is any other object, the gray cell included.
- **Validation.** Each object has one color, and only one figure may lie under a
  gray cell. The first rule finds the gray cell and its figure described as one
  object, which the solver's measuring would let pass.
- **Transformation.** The marked figure moves to the output's origin. Everything
  else keeps no cell. The line with `volume@first` gives the figure its cells
  back when the gray cell is listed after it.

The [dataset's page](datasets/48d8fb45.md) describes it in full. The
[dataset grammar](../arc.ebnf) already fits: all 2,350 programs of the 153
datasets derive from it, and each of its 129 narrowings refuses at least one.

The worker compared three ways to find the marked figure, which all fit the
training pairs. It took the color of the gray cell and its place above the box.
A single cell in place of the color would let the gray cell and its figure pass
as one object. A gray cell on any side would need one more condition, and the
training pairs show it only above.

It also ran 125 descriptions of the training inputs with one thing wrong. Of
these, 26 are refused, 70 give the right output, 14 draw nothing, 6 leave the
figure without a height or a volume, and 9 give a wrong output. In the nine, a
figure is described in parts or two figures as one.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 2-Jan-2027 06:17 | 1 | unknown | 294.9s | 60, 24 refused | 923,769 and 38,043 | $0.0241 |
| `further1` | 2-Jan-2027 06:24 | 0 | 0, an exact match | 266.3s | 44, 14 refused | 1,114,890 and 27,870 | $0.0254 |
| `further2` | 2-Jan-2027 06:22 | 1 | unknown | 348.0s | 78, 16 refused | 2,211,173 and 26,762 | $0.0370 |
| `further3` | 2-Jan-2027 06:30 | 1 | unknown | 313.8s | 55, 26 refused | 934,809 and 40,540 | $0.0268 |
| `further4` | 2-Jan-2027 06:36 | 1 | unknown | 333.9s | 64, 28 refused | 1,274,376 and 45,032 | $0.0387 |
| `further5` | 2-Jan-2027 06:37 | 1 | unknown | 337.9s | 74, 30 refused | 1,672,234 and 44,327 | $0.0352 |
| `further6` | 2-Jan-2027 06:38 | 0 | 0, an exact match | 160.0s | 31, 6 refused | 891,286 and 15,598 | $0.0147 |
| `further7` | 2-Jan-2027 06:41 | 1 | unknown | 298.2s | 62, 27 refused | 1,230,886 and 41,202 | $0.0340 |
| `further8` | 2-Jan-2027 06:43 | 1 | unknown | 291.0s | 66, 30 refused | 1,476,587 and 49,351 | $0.0371 |
| `further9` | 2-Jan-2027 06:43 | 1 | unknown | 312.6s | 58, 26 refused | 796,431 and 40,728 | $0.0329 |
| `further10` | 2-Jan-2027 06:46 | 1 | unknown | 302.9s | 62, 22 refused | 928,539 and 36,037 | $0.0426 |

Each run was
`bun --no-env-file run agentic 48d8fb45 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `a216cfbf` (`nucleoid 1.0.0`), and no dataset changed
during them.

`run` is the scored run. The number of further runs was fixed before the first
of them, and three ran at a time, because the machine has no memory for more.
Two of the eleven are exact matches, `further6` in its first turn and `further1`
in its second. The other nine, the scored run among them, ended after three
turns without a prediction.

Of the 28 lost turns, 26 ended at a training input whose matrices were typed
wrong and sent again. The second pair went through at once every time. For the
first and the third, the workbench refused 236 descriptions with a misplaced
cell, although in 193 of them the box and the number of cells of every object
were right. Of the 217 wrongly typed objects with right numbers, 194 had one row
one column too far to the left or right. In 168 of them it was the first row of
a figure's box, typed from the left edge of the box although the figure has no
cell there. The answer names the wrong place and never the right one, and 160 of
185 direct retries sent the same matrices.

The other two lost turns went to 36 calls of `examples`, in `further2`, and to
one description of the test input with rows of unequal length, sent six times,
in `further5`.

## Open items

- **Typed matrices.** They decided all nine runs without a prediction.
  Suggested, not applied, as in the
  [record of `cf98881b`](ARC-NUC-cf98881b.md#open-items): in
  `arc/agentic/src/workbench/tools/modeling.ts`, let `instances` take an
  object's input cells by its colors and its box. The figures of a pair share a
  color here, but their boxes lie apart, so this names every training object,
  and 193 of the 236 refused descriptions would have been right. A smaller step,
  as in the [record of `dc1df850`](ARC-NUC-dc1df850.md#open-items): report the
  cells that no matrix covers along with a misplaced one. Here as many cells
  were uncovered as misplaced in 234 of the 236.
- **Examples without end.** Suggested, not applied, as in the
  [record of `bd4472b8`](ARC-NUC-bd4472b8.md#open-items): in
  `arc/agentic/src/workbench/tools/study.ts`, refuse further unrelated examples
  after a set number. They cost one turn here.
- **An empty prediction.** Suggested by the worker, not applied, as in the
  [record of `72ca375d`](ARC-NUC-72ca375d.md#open-items): in
  `arc/agentic/src/workbench/tools/composition.ts`, report a test input for
  which nothing is drawn. Neither of the two predictions here was empty.
- **Another side.** In all three training pairs the gray cell sits on top of its
  figure. A figure with a gray cell at its side or below it would vanish under
  these rules.
- **Quote-free spellings.** This dataset has two quotes, the messages of its two
  `throw` statements. Written bare, the first is a `SyntaxError`, and the second
  raises a `ReferenceError` instead of its text. The 153 datasets hold 141
  quotes in all, and none has a bare spelling with the same value. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
