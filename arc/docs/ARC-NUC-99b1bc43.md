# ARC-NUC-99b1bc43 -- The Cells Only One Figure Covers

Progress record for ARC training puzzle `99b1bc43`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/99b1bc43.json`](../data/training/99b1bc43.json) |
| Instruction dataset | [`dataset.99b1bc43.json`](../dataset/dataset.99b1bc43.json): the puzzle's 4 original training pairs and its test pair, 15 instances, three per pair; one rule decides each object's kind from its place and its height; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the counting quantifier of [NUC 176](../../docs/nuc-0176.md), the plural description of [NUC 228](../../docs/nuc-0228.md), the integer range of [NUC 148](../../docs/nuc-0148.md), the membership tests of [NUC 97](../../docs/nuc-0097.md), the subscript with two axes of [NUC 180](../../docs/nuc-0180.md), the `min of` and `max of` of [NUC 75](../../docs/nuc-0075.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; three are suggested, not applied: compare lists of places with the cells they stand for, refuse an implementation that leaves out a constructor argument, and stop an answer that repeats itself |
| Solver runs | 11 local runs of `agentic` on 28-Dec-2026 (UTC), the scored run among them, all exact matches |
| Updated | 28-Dec-2026 |

## Puzzle

Every training input shows two panels of 4 rows and 4 columns, one above and one
below a wall, with a figure of one color in each. The output is one panel. It is
filled, in another color, wherever exactly one of the two figures covers its
panel. The grids are laid out like those of [`6430c8c4`](ARC-NUC-6430c8c4.md),
whose outputs fill the cells that both figures leave empty.

`/arc-dataset` chose this puzzle by default, among the 336 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 36. Of the available puzzles with that
count, this one and `ce4f8723` have the fewest cells in total, 208, and this one
has the lower ID.

## Gestalt overview

- **Whole grid.** Each input shows two equal panels, one above the other, with a
  wall between them. Each output shows a single panel.
- **Figures.** One figure in each panel, with all its cells whether they touch
  or not, and the wall.
- **Relations.** The two panels have one size, so every place in one has a
  counterpart in the other, five rows away. What counts is where the two figures
  coincide and where they differ.
- **Change.** The lower panel slides up over the upper one. What both figures
  cover disappears, and what only one of them covers remains, in another color.
  There are 1,024 ways to turn or mirror each panel and to choose which cells to
  fill by the figures that cover them. Only this one gives all four training
  outputs, and no other gives more than one.
- **World model.** Three objects, the two figures and the wall. The big picture
  was enough, so nothing finer is needed. Whole masks laid over each other show
  every cell that either figure covers, never which ones both cover. So each
  figure also lists its own cells, but it stays one object. Single cells as
  objects give the same outputs with 18 to 26 objects in place of three.

## Dataset

The dataset holds the four original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is one of the two figures, with all its cells, or the wall. It takes the
standard entries without `kind`, and `points`, the `[column, row]` places of its
own cells, counted from the corner of the grid:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, points: list):

$Object.kind is l9100 if (canvas_height - 1) / 2 not in $Object.y@first..<$Object.y@first + $Object.height@first else l3058 if $Object.height@first is 1 else unknown

if $Object.points@first.length is not $Object.volume@first:
    throw 'Object {{$Object.id}} must have one point per input cell'

if $Object.kind is l9100:
    $Object.points is $Object.points@first.map(point => [point[0], point[1] % ((canvas_height + 1) / 2)])
    $Object.unshared is those point in $Object.points: exactly 1 figure in Object: point in figure.points
    $Object.fill_color is 3
    $Object.x is min of $Object.unshared[:, 0]
    $Object.y is min of $Object.unshared[:, 1]
    $Object.width is max of $Object.unshared[:, 0] - $Object.x + 1
    $Object.height is max of $Object.unshared[:, 1] - $Object.y + 1
    $Object.volume is $Object.unshared.length
else:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, a validation rule
checks what the transformation assumes, and only then does the kind transform
the object.

- **Kinds.** An object clear of the grid's middle row is a figure, `l9100`, a
  single shape. One that lies in that row alone is the wall, `l3058`, a
  horizontal line. One that reaches across it is `unknown`. The rule is that of
  [`d23f8c26`](ARC-NUC-d23f8c26.md), turned on its side.
- **Why the place decides.** In `6430c8c4` cells and holes fill a panel, which
  tells a figure from the wall. Here every object lists as many points as it has
  cells, the wall too, so the list tells nothing about the kind.
- **Validation.** Every object must have one point per input cell. The solver
  measures an object's volume, so a point too many or too few contradicts it.
- **Transformation.** The points of the lower figure move up by a panel and the
  wall. Each figure then keeps the points that exactly one figure has, which can
  only be itself, and its place, its box and its volume follow from them. The
  wall gives up its cells.
- **What each figure draws.** Only what is its own, so no cell is drawn twice.
  The two figures together give the output.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the worker compared

All of these formulations give the four training outputs:

| Formulation | Why not taken |
| --- | --- |
| `exactly 1 figure in Object: point in figure.points` | taken |
| `one figure in Object: ...` | same meaning, but a form that no dataset uses, where eleven now use `exactly 1` |
| `none other in Object: ...` | has to say that the other object is another one |
| The panel slides in a rule for every object, before the kind's case | transforms before the kind has decided anything |
| `holes`, as in `6430c8c4` | a hole that only one figure has is a cell of the other, so each figure would draw the other's cells |
| Both figures draw the whole output | every cell is drawn twice |
| The whole grid as one object | names neither figure and relates no objects |
| Single cells as objects | 18 to 26 objects per pair, which nothing in the training pairs calls for |

The worker also weighed a second validation rule, against objects that reach
across the wall. A strict one would refuse the wall's own practice copy in the
third training pair. One that asks for a wall beside the object would refuse 33
of the 268 divisions in the last row below. So there is none.

### What the rules refuse

The worker ran the rules on wrong descriptions of the training grids. In the
first row one thing is wrong with a grid's description, up to 24 of each of 35
sorts, drawn at random. In the others each grid is divided into objects in
another way, each object described by its own cells:

| Descriptions | Number | Refused | Output right | Nothing drawn | Output wrong |
| --- | --- | --- | --- | --- | --- |
| One thing wrong | 498 | 137 | 215 | 4 | 142 |
| Divisions, no object across the wall | 276 | 0 | 276 | 0 | 0 |
| Divisions, an object across the wall | 268 | 0 | 0 | 151 | 117 |

A figure may be cut in any way, because a place counts once for each panel that
covers it. Without the validation rule, 215 of the 498 descriptions would give a
wrong output instead of 142. The solver's measuring accepts 102 of the 137
refused ones. Of the 142 wrong outputs, the measuring refuses 29, and on a
training pair the checks of the solver's workbench notice all but 11 of the
rest. In those 11 a point stands in a wrong place, and every box and every
volume stays right.

### Checks

The dataset uses no form that the [dataset grammar](../arc.ebnf) lacked, so the
grammar stays as it was. A throwaway recognizer derives all 977 programs of the
69 datasets from it, and at least one of them needs each alternative, optional
part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input masks merge to its input and its output masks to its output, both
without overlap, and all 15 input states and all 15 output states come out
again. So do the stored input and output states of all 69 datasets, 715 of 715
each. A second script read the four training pairs anew: in each, the output is
what exactly one figure covers, and each figure draws just its own part of it.
No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 65th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `6430c8c4`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 28-Dec-2026 19:04 | 0 | 0, an exact match | 616.9s | 27, 1 refused | 1,676,921 and 73,511 | $0.0479 |
| `further1` | 28-Dec-2026 19:16 | 0 | 0, an exact match | 248.5s | 22, 1 refused | 563,438 and 17,123 | $0.0215 |
| `further2` | 28-Dec-2026 19:16 | 0 | 0, an exact match | 367.9s | 59, 4 refused | 1,465,991 and 18,280 | $0.0364 |
| `further3` | 28-Dec-2026 19:20 | 0 | 0, an exact match | 144.8s | 25 | 509,221 and 5,767 | $0.0136 |
| `further4` | 28-Dec-2026 19:22 | 0 | 0, an exact match | 139.6s | 20 | 389,614 and 5,177 | $0.0117 |
| `further5` | 28-Dec-2026 19:22 | 0 | 0, an exact match | 146.1s | 28, 1 refused | 639,539 and 5,995 | $0.0137 |
| `further6` | 28-Dec-2026 19:24 | 0 | 0, an exact match | 129.2s | 20 | 389,569 and 5,177 | $0.0115 |
| `further7` | 28-Dec-2026 19:25 | 0 | 0, an exact match | 146.7s | 23, 2 refused | 509,267 and 8,269 | $0.0155 |
| `further8` | 28-Dec-2026 19:26 | 0 | 0, an exact match | 123.7s | 20 | 352,909 and 5,138 | $0.0104 |
| `further9` | 28-Dec-2026 19:27 | 0 | 0, an exact match | 116.4s | 19 | 355,901 and 5,080 | $0.0115 |
| `further10` | 28-Dec-2026 19:28 | 0 | 0, an exact match | 130.1s | 23, 1 refused | 499,445 and 12,043 | $0.0182 |

Each run was
`bun --no-env-file run agentic 99b1bc43 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `14158eb5` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time. In every run the agent read this dataset and its
sibling `6430c8c4`.

In ten runs the agent used this dataset's rules without a change but for the
names of the kinds. In `further7` it shortened them: every object that is not
one row high is a figure, and there is no validation rule.

The scored run took so long because of one answer. After reading the examples,
the model wrote the same few lines over and over, 2,470 lines with only 13
different ones, until it reached the output limit of 65,536 tokens. That took
440 of the 617 seconds. The run then went on as usual. `further2` took two
turns, because the workbench noticed repeated calls and let the agent start
over.

Every list of points and every drawing was right on the training pairs and on
the test input. On the practice copies, 14 of 42 lists of points named a wrong
place, and 6 of the 14 drawings that the workbench validated had a cell or two
in the wrong place.

## Open items

- **Cells in the wrong place go unnoticed.** The workbench compares an object's
  numbers with its cells, but not its lists of places. A wrong list or drawing
  passes when its box and its number of cells are right, as in the runs above.
  On a training pair the output shows such a mistake. On the test input nothing
  does.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, let
    `misdescribed` and `misdrawn` compare a list of `[column, row]` places with
    the object's cells wherever the two are the same in every training pair.
    Here `points` are the input cells and `unshared` the output cells. In the
    runs, this would have noticed all 14 lists and all 6 drawings.
  - Offline, 1,185 wrong lists of the right length were made from the twelve
    training objects. This check notices all of them. The one that the record of
    [`6430c8c4`](ARC-NUC-6430c8c4.md) suggests, for a place named twice or a mix
    of covered and empty cells, notices 1,155. Neither raises a false alarm on
    the right lists. The record of [`662c240a`](ARC-NUC-662c240a.md) suggests
    comparing `points` as well.
- **A left-out argument goes unnoticed on the test input.** The workbench
  accepts a figure without its height. The rules then give it no kind, so it is
  not drawn, and the agent can submit the wrong output.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `instances` refuse an implementation that leaves out a constructor
    argument, as the record of [`67e8384a`](ARC-NUC-67e8384a.md) and earlier
    ones suggest.
- **An answer can repeat itself up to its limit.** The solver's guard against
  going round in circles counts calls, not text. The scored run lost seven
  minutes to one such answer, which also made every later request about 65,000
  tokens longer. The record of [`27a28665`](ARC-NUC-27a28665.md) reports such
  runaway answers from `static`, and one that ended a run of `agentic`.
  - Suggested, not applied: in `arc/agentic/src/conductor/opencode-worker.ts`,
    follow the text as it arrives (`session.text.delta`) and interrupt an answer
    that repeats the same lines, so that the agent starts over as it does after
    repeated calls. A lower output limit in `arc/agentic/agent/opencode.jsonc`
    would be simpler. The longest of the other 538 answers in the runs of this
    puzzle, `6430c8c4` and `67e8384a` took 6,135 tokens, but larger grids may
    need more.
- **Most practice copies lose the lower figure.** The copies of three training
  pairs stand on ten rows, which have no middle one. The lower figure then lands
  between two rows, and the workbench leaves it out. One validated copy in a
  pair is enough, and every run had one.
- **Quote-free spellings.** The message of the validation rule is this dataset's
  only quote. The 69 datasets hold 75 in all, and none has an accepted bare
  spelling. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
