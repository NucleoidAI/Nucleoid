# ARC-NUC-b8cdaf2b -- Rays from the Corners of a Hat

Progress record for ARC training puzzle `b8cdaf2b`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/b8cdaf2b.json`](../data/training/b8cdaf2b.json) |
| Instruction dataset | [`dataset.b8cdaf2b.json`](../dataset/dataset.b8cdaf2b.json): the puzzle's 4 original training pairs and its test pair, 5 hat instances, one per pair; the rules name the color, the corners and the length of two rays; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the prefix operator `max of` from [NUC 75](../../docs/nuc-0075.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; two are suggested, not applied: name the row when a drawing is refused for uneven rows, and start over when such refusals pile up |
| Solver runs | 11 local runs of `agentic` on 30-Dec-2026 (UTC): the scored run and all ten further runs are exact matches |
| Updated | 30-Dec-2026 |

## Puzzle

Each training input is a square grid of 3, 5, or 7 rows with one figure on its
last two rows. It looks like a hat. The brim, a bar as wide as the grid, has a
second color in its middle cells, and the cap lies over exactly these cells in
the color of the bar's free ends. In the output two rays of the inner color
leave the cap's upper corners, diagonally up and outward to the sides of the
grid. The hat itself stays as it is.

`/arc-dataset` chose this puzzle by default, among the 315 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 49, like that of others, and among those
its training matrices have the fewest cells in all, 216.

## Gestalt overview

- **Whole grid.** The input is an empty square with a flat hat in two colors
  along its lower edge. In the output a wide V opens above the same hat.
- **Figures.** One figure per grid, the hat, with its brim, its cap, and the
  inner cells under the cap.
- **Relations.** The cap lies in the middle of the bar and over exactly the
  inner cells. The bar reaches both sides of the grid.
- **Change.** Nothing moves and no color changes. Two rays are added, which
  touch the cap only at its corners.
- **World model.** One object per grid, the whole hat. This big-picture model
  was the start, and it was enough. Nothing finer is needed.

## Dataset

The dataset holds the four original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries and nothing else:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l9100 if ($Object.height@first if $Object.orientation % 180 is 0 else $Object.width@first) is 2 and $Object.volume@first % 2 is 0 and $Object.volume@first > max of [$Object.width@first, $Object.height@first] else unknown

if $Object.kind is not l9100:
    throw 'Object {{$Object.id}} must be a whole hat, its cap on the middle of its brim and two cells deep the way it points'

if $Object.kind is l9100:
    $Object.ray_color is inner
    $Object.ray_corners is [($Object.orientation + 315) % 360, $Object.orientation + 45]
    $Object.ray_length is ($Object.width@first * $Object.height@first - $Object.volume@first) / 2
    $Object.x is $Object.x@first - ($Object.ray_length if $Object.orientation is 270 else 0)
    $Object.y is $Object.y@first - ($Object.ray_length if $Object.orientation is 0 else 0)
    $Object.width is $Object.width@first + ($Object.ray_length if $Object.orientation % 180 is 90 else 0)
    $Object.height is $Object.height@first + ($Object.ray_length if $Object.orientation % 180 is 0 else 0)
    $Object.volume is $Object.volume@first + 2 * $Object.ray_length
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** A whole hat, `l9100`, is two cells deep in the direction it points.
  It has more cells than its bar, and their number is even, because a cap in the
  middle leaves as many cells of the bar free on its left as on its right.
- **Validation.** Every object must be such a hat. The length of the rays is
  read from the cells that the hat's box leaves empty, which holds only for a
  whole hat.
- **Change.** `ray_color` names the color inside the hat. `ray_corners` gives
  the two corners as angles, 315 for the upper left and 45 for the upper right
  one of an upright hat. The box grows in the direction the hat points, and the
  volume by the cells of both rays.
- **Quotes.** The message of the validation rule is the only one. Accepted
  Nucleoid cannot do without it.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the training pairs leave open

The worker tried 1,959,216 ways to draw two mirrored lines, each with a color, a
starting cell, a direction, and an end. 78 of them give all four outputs, and
all 78 draw this one line. They differ only in what they name:

- **Color.** The inner color is also the rarer one, and the one in the middle of
  the last row.
- **End.** The brim always ends at the side of the grid. So a ray could stop
  where the brim stops, or run on to the edge.

The rules take the brim. Turned with the whole picture, a hat then keeps its
rays, also on a larger grid.

### What the worker compared

| Formulation | Result |
| --- | --- |
| Color, corners and length of the rays, for a hat in any direction | taken |
| A list of all new cells, for a hat in any direction | the same drawings with as many statements, but longer by 255 characters |
| The same list for an upright hat only | two statements shorter, but wrong for all four turned practice copies |
| Color and length without the corners, for an upright hat only | three statements shorter, but also wrong for the turned copies |
| The inner color as a property of the class | the same drawings, but a property more, which the solver cannot measure |
| No validation rule | 513 of 544 divisions of the hats draw a wrong picture |

### What the rules do with other input

Of 544 divisions of the training hats into smaller objects, the rules refuse all
but two. These two cut one hat into two pieces that each have the numbers of a
hat.

Each of the 314 descriptions has one thing wrong. The rules refuse 194 of them,
and 54 still give the right output. Of the other 66 the solver would notice 62.
The last four are upright hats said to point down.

The rules hold in any order. Inside the case, the statements that read
`ray_length` have to follow the one that sets it.

### Checks

The worker fixed every rule before it read the test pair and changed none
afterwards. The caller found nothing to send back. It had worked out the same
reading on its own before the handoff, with rays up to the edge of the grid.

The caller ran the worker's checks and its own on the final file. The training
pairs are the puzzle's, and every pair's masks merge to its input and to its
output. All 5 input states and all 5 output states come out again, and so do the
stored input and output states of all 90 datasets, 927 of 927 each. No hint was
given.

The [dataset grammar](../arc.ebnf) already covers the dataset and did not
change. All 1,271 programs of the 90 datasets derive from it.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 86th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `67a3c6ac`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 30-Dec-2026 06:54 | 0 | 0, an exact match | 159.2s | 31, 4 refused | 635,952 and 5,902 | $0.0212 |
| `further1` | 30-Dec-2026 06:58 | 0 | 0, an exact match | 125.0s | 30, 2 refused | 731,659 and 4,305 | $0.0217 |
| `further2` | 30-Dec-2026 06:57 | 0 | 0, an exact match | 132.6s | 31, 4 refused | 545,332 and 4,280 | $0.0169 |
| `further3` | 30-Dec-2026 07:01 | 0 | 0, an exact match | 136.6s | 25, 1 refused | 462,609 and 14,753 | $0.0139 |
| `further4` | 30-Dec-2026 07:02 | 0 | 0, an exact match | 116.0s | 20 | 424,360 and 12,117 | $0.0082 |
| `further5` | 30-Dec-2026 07:04 | 0 | 0, an exact match | 318.9s | 98, 53 refused | 3,062,168 and 25,545 | $0.0365 |
| `further6` | 30-Dec-2026 07:05 | 0 | 0, an exact match | 324.8s | 97, 53 refused | 2,280,775 and 25,280 | $0.0350 |
| `further7` | 30-Dec-2026 07:11 | 0 | 0, an exact match | 99.9s | 29 | 896,448 and 3,383 | $0.0093 |
| `further8` | 30-Dec-2026 07:12 | 0 | 0, an exact match | 143.1s | 30, 3 refused | 567,161 and 3,873 | $0.0080 |
| `further9` | 30-Dec-2026 07:14 | 0 | 0, an exact match | 150.8s | 31, 2 refused | 495,951 and 3,838 | $0.0072 |
| `further10` | 30-Dec-2026 07:18 | 0 | 0, an exact match | 100.2s | 28, 1 refused | 510,956 and 3,739 | $0.0100 |

Each run was
`bun --no-env-file run agentic b8cdaf2b --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `4211da0f` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

**All eleven drew the test output right.** They took over this dataset's rules
unchanged, apart from the name of the kind, which the solver renames in its
examples.

**Practice nearly always failed.** The solver turns a hat by a quarter for it,
and no example shows a hat that points sideways. Of 40 practice drawings one is
right. The solver refused 38: 6 are empty, 9 show the turned hat without rays, 4
have rays in wrong places, and 19 change the hat itself. In nine runs no
practice pair passed. The last drawing passed although its rays have the color
of the brim.

**Two runs got stuck on one uneven row.** In `further5` and `further6` the agent
drew a practice copy whose fifth row had five cells, although the others had
four. The refusal says only that the drawing is not rectangular, not where. The
agent sent 50 and 51 such drawings in a row, always with the same first five
rows, and changed only the number of empty rows below them. The first turn ended
at its limit of 60 steps, and the second when the agent repeated itself. The
third turn, the last one, solved the puzzle.

These refusals are 101 of the 123 among all 450 calls. The others are 9 drawings
for a pair that was already skipped, 6 calls that came too early, 4 for a copy
that was not yet described, 2 descriptions that did not say which pair they
describe, and 1 with a grid of the wrong size.

The solver samples at temperature 0 with a fixed seed, so these runs are no
independent trials and give no success rate.

## Open items

- **Suggested solver changes**, not applied. No run shows yet whether they help.
  - `arc/agentic/src/domain/schema.ts`: when a grid is refused as
    `not_rectangular`, also give the row, its length, and the expected length.
    The issues of other refusals already have fields for what was expected and
    what was found.
  - `arc/agentic/src/workbench/workbench.ts`: `repeated` counts only calls with
    the same arguments. Also count refusals of the same kind for the same
    object, so that the agent starts over after a few of them. Here 44 of
    50 and 45 of 51 such drawings counted as new, because their number of empty
    rows was.
  - In the 264 runs of the last 24 puzzles, a drawing was refused for uneven
    rows in five places. Twice the next one was right, once the agent went on
    without it, and twice it ran on as described above.
- **The end of the rays**, at the brim or at the edge of the grid, which the
  pairs do not tell apart.
- **Figures that pass the check but cannot be drawn:** a cap beside the middle
  with an even number of cells, a hat in one color, and a hat with too few empty
  rows above it.
- **Quote-free spellings.** The 90 datasets hold 86 quotes, one of them in this
  dataset, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
