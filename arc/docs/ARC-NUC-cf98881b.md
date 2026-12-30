# ARC-NUC-cf98881b -- Three Panels Laid over Each Other

Progress record for ARC training puzzle `cf98881b`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/cf98881b.json`](../data/training/cf98881b.json) |
| Instruction dataset | [`dataset.cf98881b.json`](../dataset/dataset.cf98881b.json): the puzzle's 5 original training pairs and its test pair, 30 instances, three figures and two walls per pair; the figures slide onto one panel, where the left one covers the others; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the none quantifier of [NUC 189](../../docs/nuc-0189.md), the plural description of [NUC 228](../../docs/nuc-0228.md), the noun queries `min of` and `max of` of [NUC 75](../../docs/nuc-0075.md), the subscript with two axes of [NUC 180](../../docs/nuc-0180.md), the membership tests of [NUC 97](../../docs/nuc-0097.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; two suggested, naming an object's cells instead of typing a matrix, and no submission over a failed training check while a turn is left |
| Solver runs | 11 local runs of `agentic` on 30-Dec-2026 (UTC): the scored run ended without a prediction, and so did `further1`, `further4`, and `further9`; `further5` differs by 9; the other six further runs are exact matches |
| Updated | 30-Dec-2026 |

## Puzzle

Each training input shows three panels of four by four cells side by side, with
a wall of color 2 between them. Each panel holds a figure: color 4 on the left,
9 in the middle, and 1 on the right. The output is one such panel. The three
figures lie over each other there. Where several of them have a cell in the same
place, the left one is seen first, then the middle one, then the right one.

`/arc-dataset` chose this puzzle by default, among the 305 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 56, and its training matrices have 360
cells in all.

## Gestalt overview

- **Whole grid.** An input is a strip of three equal panels with two walls
  between them. The output is a single panel.
- **Figures.** One figure in one color per panel, and two walls as high as the
  grid. A figure need not fill its panel.
- **Relations.** The panels share one frame, so each cell of a figure has its
  counterpart in the other panels. A figure covers those further right.
- **Change.** The panels slide onto the first one and lie there as a stack. The
  walls are gone.
- **World model.** One object for each whole figure and each wall. Whole figures
  alone fell short: they do not say which one is seen where two meet, and two
  output masks would give one cell two colors. So each object also lists its
  cells. Nothing finer was needed.

## Dataset

The dataset holds the five original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries and `points`, the object's cells:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, points: list):

$Object.kind is l9100 if $Object.x@first % (canvas_height + 1) + $Object.width@first <= canvas_height else l8001 if $Object.width@first is 1 else unknown

if $Object.points@first.length is not $Object.volume@first:
    throw 'Object {{$Object.id}} must have one point per input cell'

if $Object.kind is l9100:
    $Object.points is those point in $Object.points@first.map(point => [point[0] % (canvas_height + 1), point[1]]): none figure in Object: figure.x@first < $Object.x@first and point in figure.points
else:
    $Object.points is []

$Object.x is min of $Object.points[:, 0]

$Object.y is min of $Object.points[:, 1]

$Object.width is max of $Object.points[:, 0] - $Object.x + 1

$Object.height is max of $Object.points[:, 1] - $Object.y + 1

$Object.volume is $Object.points.length
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** `l9100` is a figure that lies inside one panel, and `l8001` a wall,
  as in [`dataset.8e5a5113.json`](../dataset/dataset.8e5a5113.json). An object
  that reaches across a wall is `unknown`.
- **Covering.** One statement holds the whole transformation. It slides a figure
  onto the first panel and keeps the cells that no figure further left shows.
  It counts no panels and names no color.
- **Box and volume.** Both follow from the list, once for every kind. A wall or
  a covered figure ends with an empty list and volume 0. Its place and size are
  `null`, which no other dataset has in a saved state.
- **Validation.** Each object must list as many cells as it has.
- **Quotes.** One, the message of the validation rule. Its bare spelling is a
  `SyntaxError`.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the training pairs leave open

All eight combinations of figures on one place occur, each always with the same
color. Of 3,072 ways to turn or mirror the panels and to stack them, only one
gives all five outputs. The pairs do not show:

- **Place or color.** The panels hold 4, 9, and 1 from left to right in every
  pair, so the order could also go by color. The rules go by place.
- **Other strips.** The rules take more or fewer panels, other colors, and
  panels of another size, as long as they are as wide as the grid is high.

### What the worker compared

All of these give the five training outputs.

| Formulation | Result |
| --- | --- |
| One list, with the box and the volume read from it for every object | taken |
| The same with the box and the volume inside the case of the figures | the same states in only 81 of 160 random orders of the rules and objects; the taken one in all 160 |
| A second list for the cells that are seen | one statement more |
| Validation that also asks for the box of the listed cells | refuses 275 of 500 wrong descriptions instead of 106; 166 of these would have come out right, against 81 |
| No validation rule | 98 instead of 80 wrong descriptions could pass on a test input |

### What the rules do with other input

Of 500 descriptions of the training objects with something wrong, the rules
refuse 106, and 231 still give the right output. The solver would notice 159 of
the other 163, but 76 of these only by the output of a training pair. Of 498
other ways to divide the training grids into objects, all 73 in which no object
reaches across a wall are right, and 18 of the other 425.

In the solver's practice copies the walls lie on their side, across the panels.
The rules then draw the left figure whole and leave out most of the others.

### Checks

The worker fixed every rule before it read the test pair and changed none
afterwards. The caller found nothing to send back. It had worked out the same
reading on its own before the handoff. All orders tried of the rules and the
objects give the same states, 600 of 600 on the training pairs.

While the worker wrote the dataset, another session changed Nucleoid itself with
[NUC 289](../../docs/nuc-0289.md). The caller rebuilt the runtime and repeated
all checks with it before the first run. The training pairs are the puzzle's,
and every pair's masks merge to its input and to its output. All 30 input states
and all 30 output states come out again, and so do the stored input and output
states of all 100 datasets, 1,038 of 1,038 each. No hint was given.

This dataset is the first to assign an empty list, so the round added that form
to `listDisplay` in the [dataset grammar](../arc.ebnf). With it all 1,433
programs of the 100 datasets derive from the grammar, and each of its 114
narrowings refuses at least one of them.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). On its 249 pages no text overlaps another or
leaves its frame. The puzzle joined the **ARC Benchmark** workflow's list, as
its 96th puzzle, and became the default in `arc/agentic/arc.config.json`, in
place of `995c5fa3`. No workflow was dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 30-Dec-2026 19:00 | 1 | unknown | 426.5s | 55, 28 refused | 759,819 and 52,537 | $0.0272 |
| `further1` | 30-Dec-2026 19:08 | 1 | unknown | 378.7s | 56, 23 refused | 1,233,477 and 54,180 | $0.0300 |
| `further2` | 30-Dec-2026 19:10 | 0 | 0, an exact match | 163.2s | 21 | 488,884 and 10,736 | $0.0080 |
| `further3` | 30-Dec-2026 19:13 | 0 | 0, an exact match | 316.8s | 48, 12 refused | 1,500,767 and 49,300 | $0.0296 |
| `further4` | 30-Dec-2026 19:14 | 1 | unknown | 324.6s | 97, 23 refused | 10,883,671 and 42,244 | $0.0809 |
| `further5` | 30-Dec-2026 19:21 | 9 | 9 | 394.4s | 76, 21 refused | 2,948,205 and 34,262 | $0.0266 |
| `further6` | 30-Dec-2026 19:27 | 0 | 0, an exact match | 273.6s | 38, 7 refused | 1,778,809 and 49,016 | $0.0285 |
| `further7` | 30-Dec-2026 19:28 | 0 | 0, an exact match | 197.8s | 47, 9 refused | 2,072,899 and 11,789 | $0.0190 |
| `further8` | 30-Dec-2026 19:32 | 0 | 0, an exact match | 135.6s | 28, 7 refused | 718,660 and 20,238 | $0.0125 |
| `further9` | 30-Dec-2026 19:33 | 1 | unknown | 334.2s | 64, 26 refused | 1,580,140 and 53,041 | $0.0355 |
| `further10` | 30-Dec-2026 19:34 | 0 | 0, an exact match | 110.4s | 22 | 498,635 and 10,771 | $0.0085 |

Each run was
`bun --no-env-file run agentic cf98881b --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `eb688789` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

**The scored run did not pass.** The solver ended it after three turns: "The
agent went round in circles without submitting a prediction". `further1`,
`further4`, and `further9` ended the same way. Six further runs drew the test
output right.

**Those four runs never got past the training pairs.** To describe an object,
the agent types a matrix in the size of the grid. It gave the right figure one
to four cells that the grid does not have. The workbench refused this and named
each wrong cell, and most of the time the agent sent the same matrix again. Over
all eleven runs, 119 of 186 training descriptions were refused, 115 of them for
this one figure, and 88 of the 115 were a repetition. In `further8` the agent
looked at the puzzle again after six refusals, and then every matrix was right.

**`further5` left the dataset's rules.** The agent wrote rules of its own, whose
kind depended on a width that the same rules change. Nucleoid went on until the
solver's limit of 60 seconds. In the end the agent let every figure show all its
cells. It submitted this over 34 failed training checks, in the first of its
three turns. All other runs took over the dataset's rules unchanged, apart from
the names of the kinds, which the solver changes in its examples.

**Practice was hard too.** The lists of cells were wrong for 14 of the 27
figures in the practice copies. The six exact runs got the test input's lists
right all the same. The dataset holds them, as said above.

The solver samples at temperature 0 with a fixed seed, so these runs are no
independent trials and give no success rate.

## Open items

- **Typing matrices is what fails.** In the 374 runs of this command so far that
  reached the model, six ended without a prediction, and five of these had ten
  or more descriptions refused for wrong input cells. Where the agent looked at
  nothing after such a refusal, the next try was the same matrix in 221 of 248
  cases, and right in 23. Before three tries, all in one run, it looked at the
  puzzle again, and it was right each time.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `instances` take an object's input cells by name, as all cells of its
    colors inside its box, and build the matrix in the workbench. That names 735
    of the 738 training objects in the datasets, and a part that the tool
    `components` gives names the other three. For the output cells, colors and
    box name all but 25.
  - A smaller step: answer a refused input matrix with the pair's input grid.
  - Neither is measured in runs.
- **A submission over failed training checks**, as in `further5`. Suggested, not
  applied, as in the record of [`2dee498d`](ARC-NUC-2dee498d.md): accept no
  override of a training check while a turn is left.
- **Two messages of Nucleoid that did not help the agent** in `further5`. No
  dataset needs a change here, so no NUC was requested.
  - Rules that never settle end in an error that says so, but late. For this
    dataset's rules without the `@first` of the width it took 107 seconds on
    this host, longer than the solver waits.
  - In an assigned value, the body of a quantifier does not know the comparison
    `is`. `none figure in Object: figure.kind is shape` raises
    `ReferenceError: is is not defined` there, as
    [NUC 86](../../docs/nuc-0086.md) says of a plain assigned comparison. With
    `==` and quotes it works.
- **The readings above** that the training pairs leave open stay open.
- **Quote-free spellings.** The dataset's one quote waits for them. The 100
  datasets hold 93 in all, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
