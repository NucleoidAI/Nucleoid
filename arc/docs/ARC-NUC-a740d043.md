# ARC-NUC-a740d043 -- Cut the Picture out of Its Ground

Progress record for ARC training puzzle `a740d043`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/a740d043.json`](../data/training/a740d043.json) |
| Instruction dataset | [`dataset.a740d043.json`](../dataset/dataset.a740d043.json): the puzzle's 3 original training pairs and its test pair, 8 instances, a ground and a picture per pair; the rules drop the ground and move the picture to the corner; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the quantifier of [NUC 62](../../docs/nuc-0062.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; three are suggested, not applied: let a practice pair pass only on a drawing that was accepted, let the `components` tool leave out a color, and accept no submission over a failed training check while a turn is left |
| Solver runs | 11 local runs of `agentic` on 29-Dec-2026 and 30-Dec-2026 (UTC), the scored run among them, all exact matches |
| Updated | 30-Dec-2026 |

## Puzzle

Each training input is full of color 1, and a small picture in two other colors
lies on it. The output is the picture alone, cut out to its bounding box. Where
color 1 showed through inside that box, the output is empty.

`/arc-dataset` chose this puzzle by default, among the 321 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 49, like that of others, and among those
its training matrices have the fewest cells in all, 147.

## Gestalt overview

- **Whole grid.** An input shows a plain sheet with one small colored picture on
  it. The picture never touches an edge. An output shows only the picture.
- **Figures.** Two are seen at once: the ground, which runs around the picture
  and through its gaps, and the picture itself. In the second pair the picture
  is two separate bars.
- **Relations.** The two fill the grid together. The ground's box is the larger
  one and holds the picture's box.
- **Change.** The ground goes. The picture moves to the corner as a whole, and
  the grid shrinks to it. Its parts keep their places relative to each other.
- **World model.** The two figures seen first are the objects. Nothing finer is
  needed, because every part of the picture moves by the same step. The whole
  grid as one object would not do, because one part of it goes and the other
  stays.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. Each
pair has two objects, the ground and the picture. They take the six standard
entries without `kind` and nothing else:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l9100 if any ground in Object: ground.width * ground.height > $Object.width * $Object.height else l3652

if Object.length > 2:
    throw 'Object {{$Object.id}} must lie on a canvas with one ground and one picture'

if $Object.kind is l9100:
    $Object.x is 0
    $Object.y is 0

$Object.volume is $Object.volume@first if $Object.kind is l9100 else 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** An object beside one with a larger box is the picture, `l9100`. The
  other one is the ground, `l3652`, the same kind as the ground in
  [`dataset.f76d97a5.json`](../dataset/dataset.f76d97a5.json). No rule names a
  color or the size of the grid.
- **Change.** The picture moves to the corner and keeps its size and its cells.
  The ground loses its cells. The volume is one conditional value, so it does
  not depend on which object is declared first.
- **Validation.** There must not be more than two objects. Two pictures would
  both move to the corner and cover each other.
- **Quotes.** The message of the validation rule is the only one. Accepted
  Nucleoid cannot do without it.

This is the first of the datasets in which a colored sheet lies under a picture
and the output is cut out of it. The [README](../README.md#instruction-datasets)
describes the dataset in full.

### What the training pairs leave open

The worker combined eight ways to find the ground, five ways to frame the
output, and two ways to show the freed cells. Six of these 80 readings fit all
three pairs. They differ only in how they find the ground: by color 1, the most
frequent color, the color of the first cell, the color with the largest box, the
largest piece of one color, or the lowest color. The rules take the box, because
it names no color.

The second pair settles the frame. Its two bars keep the empty column between
them, so the output is not made by dropping every plain row and column.

### What the worker compared

| Formulation | Result |
| --- | --- |
| The ground is what has no larger box beside it | taken |
| The ground is the one object with the largest box, by `Object.maxBy` | as long, but with two equal boxes it can draw a wrong picture, where the taken rule draws nothing |
| The ground has the most cells | the kind then reads the volume that a later rule changes, which needs one more statement; right for 357 of 400 random other sheets, the taken rule for 374 |
| The ground fills the canvas | fails for all practice copies, whose grid is larger than their ground |
| The ground has color 1 | needs a seventh property and names a color |
| No limit on the number of objects | 474 of 546 divisions draw a wrong picture, instead of 118 |
| The volume in an `if` with an `else` | depends on which object is declared first |
| Several pictures that move together | a quarter longer, and at this level it subtracts every number from itself |

### What the rules do with other input

Each of the 463 descriptions has one thing wrong. The rules refuse 29 of them,
and 252 still give the right output. Of the other 182 the solver would notice
107, because a number does not fit the cells or a cell is left out. The last 75
pass both. Most of them give one cell to the wrong object or leave out a
property.

Of 546 divisions of the training grids the rules refuse 394, every one with more
than two objects. 118 of the others cut the grid in two along another line and
draw a wrong picture.

### Checks

The worker fixed every rule before it read the test pair and changed none
afterwards. The caller found nothing to send back. It had worked out the same
reading on its own before the handoff. All orders of the four rules and the two
objects give the same states.

The caller ran the worker's checks and its own on the final file. The training
pairs are the puzzle's, and every pair's masks merge to its input and to its
output. All 8 input states and all 8 output states come out again, and so do the
stored input and output states of all 84 datasets, 867 of 867 each.
[NUC 285](../../docs/nuc-0285.md) changed the runtime just before these checks.
They and all runs used the new one. No hint was given.

The [dataset grammar](../arc.ebnf) already covers the dataset and did not
change. All 1,188 programs of the 84 datasets derive from it.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 80th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `f9012d9b`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 29-Dec-2026 23:57 | 0 | 0, an exact match | 85.5s | 19, 1 refused | 310,245 and 2,593 | $0.0062 |
| `further1` | 29-Dec-2026 23:59 | 0 | 0, an exact match | 75.4s | 21 | 462,972 and 3,271 | $0.0081 |
| `further2` | 30-Dec-2026 00:00 | 0 | 0, an exact match | 342.4s | 21 | 466,481 and 3,544 | $0.0086 |
| `further3` | 30-Dec-2026 00:01 | 0 | 0, an exact match | 123.1s | 29, 8 refused | 865,297 and 5,133 | $0.0082 |
| `further4` | 30-Dec-2026 00:03 | 0 | 0, an exact match | 84.7s | 20 | 441,771 and 2,609 | $0.0071 |
| `further5` | 30-Dec-2026 00:05 | 0 | 0, an exact match | 83.5s | 21, 1 refused | 451,391 and 3,527 | $0.0065 |
| `further6` | 30-Dec-2026 00:05 | 0 | 0, an exact match | 77.3s | 17 | 285,403 and 2,480 | $0.0063 |
| `further7` | 30-Dec-2026 00:06 | 0 | 0, an exact match | 75.0s | 21 | 452,716 and 2,650 | $0.0051 |
| `further8` | 30-Dec-2026 00:08 | 0 | 0, an exact match | 80.1s | 25, 4 refused | 646,775 and 6,150 | $0.0105 |
| `further9` | 30-Dec-2026 00:09 | 0 | 0, an exact match | 95.0s | 34, 12 refused | 885,622 and 7,300 | $0.0102 |
| `further10` | 30-Dec-2026 00:10 | 0 | 0, an exact match | 73.0s | 19, 1 refused | 310,571 and 3,776 | $0.0047 |

Each run was
`bun --no-env-file run agentic a740d043 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `6f49b529` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

**Six runs took over the dataset's rules, the scored run among them.** They
changed only the names of the kinds. `further1` and `further2` took the rules
too, but gave the class a list that no rule reads. `further3`, `further9`, and
`further10` wrote rules of their own. They told the picture from the ground by a
list of cells that the agent had filled in differently for the two. All eleven
had read this dataset first and then one to five others.

**Two exact matches rest on rules that fail in training.** In `further3` and
`further9` one training pair came out wrong. The agent sent the same rules and
descriptions again until it had no try left. Then it submitted over the failed
check, which the solver allows. These two runs made 20 of the 27 refused calls.
There were 247 calls in all.

In every run the states and drawings of the test input follow this dataset's
rules: the picture moves to the corner with all its cells, and the ground goes.

**Four practice pairs passed without an accepted drawing.** Each run tried one
pair. Seven drawings of the picture are right, and three have wrong cells. The
solver noticed all three. The pairs passed all the same, because the copy of the
ground has nothing to draw and counts as validated. In `further9` nothing was
drawn at all, since its rules took the picture for a ground.

The solver samples at temperature 0 with a fixed seed, so these runs are no
independent trials and give no success rate.

## Open items

- **A practice pair can pass although its only drawing was refused.** Practice
  is meant to show that the agent can draw what the rules say.
  - Suggested, not applied: in `arc/agentic/src/workbench/progress.ts`, let
    `outcome` keep a pair only when at least one validated copy has cells to
    draw. The record of [`bd4472b8`](ARC-NUC-bd4472b8.md) suggests the same for
    pairs with nothing to draw.
  - Of the 181 practice pairs that passed in the runs of this command so far, 34
    had nothing to draw. In 3, all in this puzzle, every drawing was refused.
- **The solver cannot separate a picture from a colored ground.** Its
  `components` tool takes only 0 as empty. None of its twelve settings gives the
  picture in any training pair.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/study.ts`, give
    `components` an optional color to leave out. With color 1 left out, any
    color and a gap of 1 give the whole picture in all three pairs.
  - No run called the tool, because this dataset already shows the masks.
- **Rules that fail in training can be submitted.** Seven of the 198 runs so far
  that reached the model submitted over a failed training check, each in the
  first of its three turns.
  - Suggested, not applied, as in the record of
    [`2dee498d`](ARC-NUC-2dee498d.md): accept no such override while a turn is
    left, and start over instead.
- **Colors of the picture.** The solver compares the outline of a drawing with
  the picture, but not its colors, because the rules add `kind` to the state.
  The record of [`a87f7484`](ARC-NUC-a87f7484.md) suggests a check for this. In
  these runs no drawing had the right cells in wrong colors.
- **An empty prediction.** The worker showed offline that `submit` accepts a
  prediction in which nothing is drawn. None of the 197 predictions so far was
  empty, so no change is suggested.
- **A picture as large as its ground.** If a picture reached all four edges, its
  box would be as large as the ground's, and the rules would draw nothing. No
  training pair shows this.
- **Quote-free spellings.** This dataset holds one quote, the message of its
  validation rule. The 84 datasets hold 82 in all, and none has an accepted bare
  spelling. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
