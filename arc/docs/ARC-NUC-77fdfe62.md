# ARC-NUC-77fdfe62 -- Framed Picture in Its Corner Colors

Progress record for ARC training puzzle `77fdfe62`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/77fdfe62.json`](../data/training/77fdfe62.json) |
| Instruction dataset | [`dataset.77fdfe62.json`](../dataset/dataset.77fdfe62.json): the puzzle's 3 original training pairs and its test pair, 24 instances, six per pair: a picture, the lines that frame it, and four corner cells, whose colors the picture takes by quarters; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use `sortBy` of [NUC 105](../../docs/nuc-0105.md), `chunk` of [NUC 184](../../docs/nuc-0184.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; one suggested, that a practice pair counts only when something was drawn right in it |
| Solver runs | 11 local runs of `agentic` on 30-Dec-2026 (UTC), the scored run and ten further runs, all exact matches |
| Updated | 31-Dec-2026 |

## Puzzle

Each training input is a square grid of 8, 6, and 8 rows. Two rows and two
columns of color 1, each one cell in from an edge, frame a picture in color 8.
Each corner cell of the grid has a color of its own. The output is the picture
alone. Each quarter of it has the color of the corner cell on its side.

`/arc-dataset` chose this puzzle by default, among the 302 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Several of
them share the smallest largest training matrix, 64 cells. Of these, this puzzle
has the fewest training cells in all, 200.

## Gestalt overview

- **Whole grid.** An input is a small picture in a frame of lines, with one
  colored cell in each corner of the grid. The output is only the picture, in up
  to four colors.
- **Figures.** The picture, the lines, and four single corner cells.
- **Relations.** The lines enclose the picture. Each corner cell stands on the
  side of one quarter of it.
- **Change.** Lines and corner cells leave. The picture keeps its shape and
  takes the four corner colors, quarter by quarter.
- **World model.** One object for each figure seen first: the picture, the
  lines as a whole, and each corner cell. Nothing finer was needed.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries and the object's `color`:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, color: int):

$Object.kind is l3397 if $Object.color@first is 8 else l4830 if $Object.color@first is 1 else l7544

if $Object.kind is l7544 and $Object.volume@first is not 1:
    throw 'Corner {{$Object.id}} must be a single cell'

if $Object.kind is l3397:
    $Object.color is Object.filter(corner => corner.kind is l7544).sortBy(corner => corner.y * canvas_width + corner.x).map(corner => corner.color).chunk(2)
    $Object.middle is [canvas_width / 2 - 2, canvas_height / 2 - 2]
    $Object.x is $Object.x@first - 2
    $Object.y is $Object.y@first - 2
else:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kinds.** The color decides: `l3397` is the picture, `l4830` the lines, a new
  code, and `l7544` a single corner cell of any other color.
- **Colors.** One statement collects the corner cells in reading order and
  arranges their colors as two rows of two, such as `[[2, 3], [4, 6]]`. The
  picture's `color` becomes this table.
- **Middle.** The column and the row of the output where the right and the lower
  quarters begin. With it the state settles the color of every cell.
- **Place.** The picture moves two cells left and up, since the frame leaves.
- **Validation.** A corner cell must be a single cell. The check refuses an
  object described with several colors, and two corner cells described as one.
- **Quotes.** One, the message of that check. Its bare spelling raises
  `ReferenceError`.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the training pairs leave open

The reading is settled. The worker tried every way to turn or mirror the field
inside the lines, to divide it by one column and one row, and to give each part
one of the four corner colors. Of 51,200 ways only one fits the first pair, and
only this one fits all three. The pairs do not show:

- **A field with an odd number of rows or columns.** The rules give the middle
  one to the upper and left quarters.
- **A picture that leaves an edge of its field free.** The rules divide the
  grid, not the picture's own box.
- **Other lines or colors.** The rules expect the lines one cell in from the
  edges, in color 1, a picture in color 8, and corner cells in other colors.

### What the worker compared

All of these give the three training outputs. The last column counts 48
divisions of the training grids into objects of one color each.

| Rule set | Right outputs |
| --- | --- |
| The picture takes a table of the four corner colors | 48, taken |
| The quarters of the picture's own box, without `middle` | 16 |
| The middle taken from the lines | 18 |
| The middle taken from the corner cells | 48, but longer, with a number that needs explaining |
| One color per cell, with a list of its cells | 48, but at the level of cells |
| The quarters as four objects | 9; no input shows them apart |

### What the rules do with other input

Of 551 divisions of the training grids, the rules give the right output for all
187 in which each object has one color, and refuse the other 364. Of 500
descriptions with one thing wrong they refuse 87, and 267 still give the right
output. The solver notices 128 of the other 146 on any input, but not a corner
cell described twice or without its color.

The caller ran the rules on 99 random grids of its own, most of them not square
and with an odd field. All are right. It also turned and moved the objects of 42
grids as the solver does for practice. All 15 with an even field are right. In
the 27 with an odd field the middle row or column takes the color of the other
side, because the middle of the larger grid moves by half a cell only. All
training pairs have even fields, so no practice copy here is affected.

### Checks

The worker fixed every rule before it read the test pair and changed none
afterwards. The caller found nothing to send back. It had worked out the same
reading on its own before the handoff.

While it looked for old counts, the worker saw three lines of another puzzle's
progress record by mistake, which workers are not meant to read. They held only
counts of checks. The rules were already fixed, and it used nothing from them.

The training pairs are the puzzle's, and every pair's masks merge to its input
and to its output. All 24 input states and all 24 output states come out again,
and so do the stored input and output states of all 103 datasets, 1,072 of 1,072
each. No hint was given.

The [dataset grammar](../arc.ebnf) already covers this dataset, so it stays as
it was. All 1,483 programs of the 103 datasets derive from it, and each of its
117 narrowings refuses at least one of them.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). On its 258 pages no text overlaps another or
leaves its frame. The puzzle joined the **ARC Benchmark** workflow's list, as
its 99th puzzle, and became the default in `arc/agentic/arc.config.json`, in
place of `c59eb873`. No workflow was dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 30-Dec-2026 23:14 | 0 | 0, an exact match | 173.1s | 16 | 391,020 and 15,635 | $0.0091 |
| `further1` | 30-Dec-2026 23:18 | 0 | 0, an exact match | 140.7s | 18, 1 refused | 481,392 and 14,970 | $0.0094 |
| `further2` | 30-Dec-2026 23:23 | 0 | 0, an exact match | 129.1s | 20, 1 refused | 649,662 and 8,235 | $0.0079 |
| `further3` | 30-Dec-2026 23:28 | 0 | 0, an exact match | 159.5s | 22, 1 refused | 529,964 and 8,342 | $0.0099 |
| `further4` | 30-Dec-2026 23:29 | 0 | 0, an exact match | 143.6s | 19, 1 refused | 500,591 and 7,952 | $0.0069 |
| `further5` | 30-Dec-2026 23:34 | 0 | 0, an exact match | 174.6s | 19, 1 refused | 439,299 and 7,901 | $0.0062 |
| `further6` | 30-Dec-2026 23:37 | 0 | 0, an exact match | 127.8s | 19, 1 refused | 500,123 and 8,214 | $0.0092 |
| `further7` | 30-Dec-2026 23:39 | 0 | 0, an exact match | 114.2s | 19, 1 refused | 447,047 and 7,901 | $0.0064 |
| `further8` | 30-Dec-2026 23:41 | 0 | 0, an exact match | 290.7s | 32, 1 refused | 959,705 and 20,053 | $0.0183 |
| `further9` | 30-Dec-2026 23:48 | 0 | 0, an exact match | 177.8s | 21 | 635,228 and 13,575 | $0.0099 |
| `further10` | 30-Dec-2026 23:51 | 0 | 0, an exact match | 108.9s | 23, 3 refused | 544,046 and 8,449 | $0.0071 |

Each run was
`bun --no-env-file run agentic 77fdfe62 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `6c5488a5` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

**All eleven runs are exact matches.** Each took over the dataset's rules
unchanged, apart from the names of the kinds, which the solver changes in its
examples.

**Eight runs drew the practice picture wrong.** For practice the solver turns
the picture of a training pair. In seven of these runs the agent drew that
pair's own output instead, without the turn. The workbench noticed the wrong
outline and allowed no second drawing. It counted the pair all the same, because
the five figures that draw nothing count as drawn right.

**`further8` needed a second turn.** The agent asked for the same example five
times in a row, and the workbench let it start over.

The solver samples at temperature 0 with a fixed seed, so these runs are no
independent trials and give no success rate.

## Open items

- **A practice pair counts although its only drawing is wrong.** Suggested, not
  applied, much as in the record of [`bbc9ae5d`](ARC-NUC-bbc9ae5d.md): in
  `arc/agentic/src/workbench/progress.ts`, let a practice pair count only when a
  copy that has something to draw was drawn right. In eight runs here the
  workbench would then have asked for the next pair.
  - In the 407 runs of this command so far that reached the model, 372 practice
    pairs counted. In 81 of them nothing was drawn, and in 11 every drawing was
    rejected.
  - Nothing shows yet that this would raise the score. All eight runs are exact
    matches.
- **The readings above** that the training pairs leave open stay open.
- **Quote-free spellings.** The 103 datasets hold 94 quotes, one of them in this
  dataset, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
