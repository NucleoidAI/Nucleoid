# ARC-NUC-7fe24cdd -- Turn the Grid Around Its Corner

Progress record for ARC training puzzle `7fe24cdd`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/7fe24cdd.json`](../data/training/7fe24cdd.json) |
| Instruction dataset | [`dataset.7fe24cdd.json`](../dataset/dataset.7fe24cdd.json): the puzzle's 3 original training pairs and its test pair, 4 instances, one per pair; one rule decides the picture's kind from its place and its box; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the prefix operator `max of` from [NUC 75](../../docs/nuc-0075.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the comparison `is` of [NUC 86](../../docs/nuc-0086.md), and the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md); this dataset holds no quote, and the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the others, so no quote-free NUC was started |
| Solver changes | None applied; two are suggested, not applied: check that a drawing keeps the input's cells in place and looks the same after a quarter turn wherever the training drawings do, and refuse an implementation that leaves out a constructor argument |
| Solver runs | 16 local runs of `agentic` on 27-Dec-2026 (UTC), thirteen of them exact matches, the scored run among them; the other three ended with exit status 18, 8, and 13 |
| Updated | 27-Dec-2026 |

## Puzzle

Every training input is a grid of 3 rows and 3 columns with a picture in two or
four colors. The output is twice as wide and twice as high. It shows the input
grid four times around its middle: as it is in the top left, and clockwise from
there turned by 90, 180, and 270 degrees.

`/arc-dataset` chose this puzzle by default, among the 342 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 36. Two available puzzles with that count
share the fewest cells in total, 135, and this one has the lower ID.

## Gestalt overview

- **Whole grid.** Each input shows one small picture in two or four colors. Each
  output shows a picture of twice the width and height that looks the same after
  every quarter turn.
- **Figures.** One picture per input, with 7, 9, and 5 cells. It reaches all
  four edges of its grid.
- **Relations.** The four copies meet in the middle of the output. Clockwise,
  each one stands a quarter turn further than the one before.
- **Change.** The grid turns around its bottom right corner. Of the 4,096 ways
  to fill the four quarters with a turned or mirrored image of the grid, only
  this one gives the first or the second training output. The third picture is a
  cross that looks the same in both mirrors, so 256 ways give its output.
- **World model.** One object per grid, the whole picture with all its colors.
  It turns as one, so nothing finer is needed.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is the whole picture, every nonzero cell of its grid in all its colors.
It takes the standard entries without `kind`:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l9100 if canvas_width >= $Object.x@first + $Object.width@first and canvas_height >= $Object.y@first + $Object.height@first else unknown

if $Object.kind is l9100:
    $Object.orientations is [0, 90, 180, 270]
    $Object.width is 2 * max of [canvas_width - $Object.x@first, canvas_height - $Object.y@first]
    $Object.height is $Object.width
    $Object.x is canvas_width - $Object.width / 2
    $Object.y is canvas_height - $Object.height / 2
    $Object.orientation is 0
    $Object.volume is $Object.volume@first * $Object.orientations.length
else:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kinds.** The statement is that of `46442a0e`, word for word. An object that
  ends on its canvas is `l9100`, a single shape, and any other object is
  `unknown`.
- **Why the place decides.** An object that ends on its canvas lies above and
  left of the corner around which it turns, so its copies share no cell. An
  object that is measured correctly always ends there.
- **Transformation.** The output state is that of the figure which the four
  copies form, and the statements are those of `46442a0e`. `orientations` lists
  how the copies stand. The figure is a square around the grid's corner, and
  half its width is the distance from that corner to the farther of the
  picture's left and top edges. An object of no kind gives up its cells and is
  not drawn.
- **What is new.** `$Object.orientation is 0`. A picture can be a line or a
  corner, which points somewhere, but the figure of its four copies points
  nowhere. No training picture needs this statement. It makes the state right
  for all 511 outlines that a grid of this size can hold, instead of 450.
- **Another form.** The worker also tried rules like those of `62c24649`, which
  leave the place of the picture alone. They fit the training pairs too, but
  give the right state for only 379 of the 511 outlines.
- **Validation.** There is no such rule. On a square grid, as in every pair, an
  object that is measured correctly breaks no assumption of the others.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the rules refuse

No rule of this dataset throws an error. The worker ran the rules on wrong
descriptions of the three pictures, and on divisions of a picture into objects
that are described by their own cells: all 877 of the first picture, all 52 of
the third, and 500 random ones of the second.

| Descriptions | Number | Output right | Nothing drawn | Output wrong |
| --- | --- | --- | --- | --- |
| One thing wrong | 106 | 45 | 30 | 31 |
| Divisions | 1,429 | 1,429 | 0 | 0 |

A division does no harm, because the rules turn every part around the same
corner. The 31 wrong outputs have only a wrong volume, or none, which changes no
drawing. The solver's workbench refuses 28 of them by measuring the picture. The
other 3 leave out the volume.

### Checks

The [dataset grammar](../arc.ebnf) already has every form of this dataset, so it
stays as it is. A throwaway recognizer derives all 883 programs of the 63
datasets from it, and at least one of them needs each alternative, optional
part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input and output masks merge to its grids without overlap, and all 4
input states and all 4 output states come out again. So do the stored output
states of all 63 datasets, 645 of 645. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 59th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `62c24649`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 27-Dec-2026 19:05 | 0 | 0, an exact match | 32.6s | 19 | 230,158 and 1,906 | $0.0027 |
| `further1` | 27-Dec-2026 19:06 | 0 | 0, an exact match | 43.2s | 19 | 245,024 and 2,281 | $0.0031 |
| `further2` | 27-Dec-2026 19:06 | 18 | 18 | 42.5s | 17 | 194,158 and 2,060 | $0.0028 |
| `further3` | 27-Dec-2026 19:06 | 0 | 0, an exact match | 49.3s | 26, 1 refused | 368,156 and 2,456 | $0.0047 |
| `further4` | 27-Dec-2026 19:06 | 0 | 0, an exact match | 49.4s | 34, 1 refused | 346,056 and 2,840 | $0.0045 |
| `further5` | 27-Dec-2026 19:06 | 8 | 8 | 46.6s | 20 | 267,963 and 2,510 | $0.0051 |
| `further6` | 27-Dec-2026 19:07 | 0 | 0, an exact match | 40.7s | 17 | 194,265 and 1,934 | $0.0042 |
| `further7` | 27-Dec-2026 19:07 | 0 | 0, an exact match | 47.7s | 28, 1 refused | 329,222 and 2,542 | $0.0050 |
| `further8` | 27-Dec-2026 19:07 | 0 | 0, an exact match | 63.0s | 82 | 834,768 and 4,536 | $0.0083 |
| `further9` | 27-Dec-2026 19:07 | 0 | 0, an exact match | 46.4s | 34, 1 refused | 360,180 and 2,838 | $0.0060 |
| `further10` | 27-Dec-2026 19:07 | 0 | 0, an exact match | 69.1s | 24, 2 refused | 424,323 and 10,699 | $0.0077 |
| `further11` | 27-Dec-2026 19:08 | 13 | 13 | 47.1s | 20, 1 refused | 249,058 and 3,262 | $0.0042 |
| `further12` | 27-Dec-2026 19:08 | 0 | 0, an exact match | 45.6s | 25 | 367,618 and 2,430 | $0.0053 |
| `further13` | 27-Dec-2026 19:08 | 0 | 0, an exact match | 48.0s | 27, 1 refused | 295,621 and 2,485 | $0.0042 |
| `further14` | 27-Dec-2026 19:08 | 0 | 0, an exact match | 100.7s | 83, 2 refused | 7,471,803 and 9,265 | $0.0474 |
| `further15` | 27-Dec-2026 19:08 | 0 | 0, an exact match | 44.4s | 18 | 219,569 and 2,224 | $0.0044 |

Each run was
`bun --no-env-file run agentic 7fe24cdd --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `ab0daeb1` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. Five further runs were fixed before the first of them.
Two of them failed, so ten more were fixed, to see how often that happens. They
ran in batches of five, the runs of a batch at the same time. In all 16 the
agent read this dataset. In fourteen runs it used this dataset's rules without a
change. `further10` took those of `46442a0e`, which only lack the orientation.
`further2` took those of `62c24649`, which mirror the grid instead of turning
it. The workbench refused ten calls. Six ran the rules on the test input before
the practice was finished, three were about a pair that had been skipped, and
one stated a wrong volume.

In the three runs that did not match, the last drawing was wrong. `further2` and
`further5` mirrored the copies instead of turning them, `further5` against its
own rules. `further11` drew the two lower copies wrong. Each of these drawings
has the size and the number of cells of its state, so the workbench had no
objection.

The sixteen runs drew 31 synthesized copies, and all of them were wrong at the
first attempt. The workbench rejected 21 by their size or their number of cells.
It validated the other ten, six of which repeat the output of the training pair
from which the copy was made. As with `8d5021e8`, the copies are the only
drawings that no dataset shows, so the runs do not tell whether the model could
draw this figure for a new grid.

## Open items

- **A wrong drawing can pass.** The workbench compares a drawing with the size
  and the volume of its state. Offline, each training pair in turn stood in for
  the test input, and every way to fill the four quarters with a turned or
  mirrored image of the grid was drawn as its output. The workbench noticed none
  of the 8,205 wrong drawings.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, let
    `misdrawn` hold a drawing to what every training drawing of its kind shows.
    The record of `46442a0e` names the two traits that count here: the input's
    cells stay in their place, and the drawing looks the same after a quarter
    turn. Together the two checks find all 8,205 drawings and all 31 copies, the
    ten validated ones among them. They also flag the last drawings of
    `further2`, `further5`, and `further11`. On the training pairs of the
    datasets, one left out at a time, they raised no false alarm in 55 and 37
    cases.
- **Rules that say the wrong thing can pass.** The workbench accepted the
  mirroring rules in `further2`, because it compares only the place, the size,
  and the volume of a state with the training outputs, and a mirrored picture
  has the same ones. The check for the quarter turn would have flagged the
  practice copy of that run.
- **A left-out argument goes unnoticed.** The workbench takes a picture without
  its volume to the end.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `instances` refuse an implementation that leaves out a constructor
    argument. Seventeen earlier records suggest the same change.
- **The training pairs leave the corner open.** Every training picture reaches
  all four edges of its grid, so its own corner and the grid's give the same
  outputs. The rules take the grid's.
- **Every grid here is square.** On a grid that is not, the figure can start
  above it or left of it, where no canvas grows. A full grid of 3 columns and 2
  rows gives a figure at row -1, which the solver refuses as `out_of_range`. The
  same holds for `46442a0e`.
- **Quote-free spellings.** This dataset holds no quote. The other 62 hold 71,
  and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
