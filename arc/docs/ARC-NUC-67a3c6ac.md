# ARC-NUC-67a3c6ac -- Mirror the Mosaic Left to Right

Progress record for ARC training puzzle `67a3c6ac`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/67a3c6ac.json`](../data/training/67a3c6ac.json) |
| Instruction dataset | [`dataset.67a3c6ac.json`](../dataset/dataset.67a3c6ac.json): the puzzle's 3 original training pairs and its test pair, 4 pattern instances, one per pair; the rules mirror the whole grid over its upright middle line; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` comparisons of [NUC 86](../../docs/nuc-0086.md), and the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md); the dataset holds no quote, and no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the other datasets' quotes |
| Solver changes | None applied; one is suggested, not applied, as in the record of [`68b16354`](ARC-NUC-68b16354.md): where all training drawings turn or mirror their figure in one way, require that of every drawing |
| Solver runs | 11 local runs of `agentic` on 30-Dec-2026 (UTC): the scored run and all ten further runs are exact matches |
| Updated | 30-Dec-2026 |

## Puzzle

Each training input is a square grid, 4 by 4, 7 by 7, or 6 by 6, and every cell
of it has a color. The output is its left-right mirror image: the first column
becomes the last, the second the last but one, and so on. Within a column
nothing changes.

`/arc-dataset` chose this puzzle by default, among the 316 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 49, like that of others, and among those
its training matrices have the fewest cells in all, 202.

## Gestalt overview

- **Whole grid.** Every input and output is a full mosaic in four colors. No
  cell is empty.
- **Figures.** Nothing stands out from a ground. The figure seen first is the
  whole pattern.
- **Relations.** The pattern fills its grid, so both have the same upright
  middle line.
- **Change.** The pattern is mirrored as a whole, in place, over that line.
- **World model.** One object per grid, the whole pattern. This big-picture
  model was the start, and it was enough. Nothing finer is needed.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries and nothing else:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l9100 if canvas_width >= $Object.x@first + $Object.width else unknown

if $Object.kind is l9100:
    $Object.mirror_axis is {start: {x: (canvas_width - 1) / 2, y: 0}, end: {x: (canvas_width - 1) / 2, y: canvas_height - 1}}
    $Object.x is canvas_width - $Object.x@first - $Object.width
else:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object. They are the rules of
[`dataset.68b16354.json`](../dataset/dataset.68b16354.json), whose puzzle
mirrors a mosaic top to bottom, with columns in the place of rows.

- **Kind.** An object that does not reach past the last column is mirrored,
  `l9100`.
- **Change.** `mirror_axis` is the line over which the pattern is mirrored. With
  an odd number of columns it is the middle one, which stays. With an even
  number it runs between the two middle ones, and every column moves. The
  training pairs show both.
- **Validation.** None, because the rules assume nothing that a correctly
  measured object can break.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the training pairs leave open

Nothing about the change. Of all orders of its columns, each training pair
allows only the full reversal, and no order of its rows fits. No other turn or
mirror image fits either, not even with a shift or with other colors.

One thing stays open, because every pattern fills its grid: the line could also
be the middle of the pattern's own box. The rules take the grid's, which is also
right when the same grid is divided into smaller objects.

### What the worker compared

| Formulation | Result |
| --- | --- |
| The grid's middle line, and the new place | taken |
| The middle line of the object's own box | one rule shorter, but right for only 112 of 545 divisions of the patterns into smaller objects |
| The grid's middle line without a rule for `x` | also right for only 112 of them |
| The line as its column alone, or as the word `vertical` | says as much, but gives a name of other datasets a second form |
| A list that names the source column of each output column | needs a new name and is as long as the grid is wide |
| `mirror_direction is left` | in other datasets it names the side on which a mirror image is added |
| Only the rule for `x` | wrong on all three pairs: the state does not change, so the pattern is drawn as it was |

In the form taken, one reflection over the line from `start` to `end` draws the
outputs of all three datasets that have a `mirror_axis`.

### What the rules do with other input

The worker divided the training patterns in 545 ways, into 2 to 49 objects each,
such as rows, columns, single cells, one object per color, and 500 divisions at
random. The rules give the right output for all of them.

Each of the 329 descriptions has one thing wrong, and the rules refuse none.
138 of them still give the right output. 135 leave out cells and give a wrong
output, which the solver would notice each time. The other 56 draw nothing or
leave an object without a place. The solver would notice 50 of these. The last
six leave out the column or the width.

The solver's practice copy turns the pattern by a quarter and moves it by one
row and one column on a larger grid. The rules mirror that grid, so the copy is
mirrored left to right too, and it moves one column to the left.

As in the dataset of `68b16354`, the rules do not change `orientation`, which is
right only for a figure that points nowhere.

### Checks

The worker fixed every rule before it read the test pair and changed none
afterwards. The caller found nothing to send back. It had worked out the same
reading on its own before the handoff. The worker tried the rules and the
objects in different orders in 108 runs, and all give the same states.

The caller ran the worker's checks and its own on the final file. The training
pairs are the puzzle's, and every pair's masks merge to its input and to its
output. All 4 input states and all 4 output states come out again, and so do the
stored input and output states of all 89 datasets, 922 of 922 each. No hint was
given.

The [dataset grammar](../arc.ebnf) already covers the dataset and did not
change. All 1,262 programs of the 89 datasets derive from it.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 85th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `d90796e8`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 30-Dec-2026 04:58 | 0 | 0, an exact match | 185.4s | 17 | 256,767 and 2,625 | $0.0064 |
| `further1` | 30-Dec-2026 05:06 | 0 | 0, an exact match | 116.2s | 17 | 224,303 and 1,779 | $0.0066 |
| `further2` | 30-Dec-2026 05:03 | 0 | 0, an exact match | 112.4s | 17 | 224,399 and 1,803 | $0.0060 |
| `further3` | 30-Dec-2026 05:22 | 0 | 0, an exact match | 138.9s | 15 | 181,082 and 2,213 | $0.0038 |
| `further4` | 30-Dec-2026 05:24 | 0 | 0, an exact match | 122.6s | 17 | 224,355 and 1,780 | $0.0040 |
| `further5` | 30-Dec-2026 05:25 | 0 | 0, an exact match | 101.8s | 25, 2 refused | 376,398 and 3,370 | $0.0059 |
| `further6` | 30-Dec-2026 05:48 | 0 | 0, an exact match | 141.3s | 16 | 181,860 and 1,762 | $0.0063 |
| `further7` | 30-Dec-2026 05:50 | 0 | 0, an exact match | 118.4s | 17 | 224,441 and 1,803 | $0.0081 |
| `further8` | 30-Dec-2026 05:55 | 0 | 0, an exact match | 113.8s | 18, 1 refused | 229,513 and 2,620 | $0.0094 |
| `further9` | 30-Dec-2026 05:58 | 0 | 0, an exact match | 80.2s | 16 | 183,728 and 2,175 | $0.0071 |
| `further10` | 30-Dec-2026 05:59 | 0 | 0, an exact match | 92.8s | 15 | 208,500 and 2,082 | $0.0068 |

Each run was
`bun --no-env-file run agentic 67a3c6ac --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `90c86e37` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

**All eleven drew the test pattern right.** They took over this dataset's rules
unchanged, apart from the name of the kind, which the solver renames in its
examples. Nine of them also read the dataset of `68b16354`.

**Practice went wrong all the same, and the solver did not notice.** Ten runs
passed the first practice pair, but only two of their drawings are right. Five
show the pattern unmirrored, and three have the right mirror image but for one
row, which is shifted by a cell. Here the solver compares only the outline and
the number of cells of a drawing, and these fit in all ten.

`further5` sent an empty drawing for each of the three practice pairs, so the
solver skipped all three. The workbench refused 3 of 190 calls. Two descriptions
of a training pair did not say which pair, and one call came before its turn.
In the runs of `68b16354` too, the two refused calls lacked the pair. Its record
wrongly says that they lacked their instances.

The solver samples at temperature 0 with a fixed seed, so these runs are no
independent trials and give no success rate.

## Open items

- **Wrong practice drawings pass.** The record of
  [`68b16354`](ARC-NUC-68b16354.md) suggests a check for this: where every
  training drawing of a kind is the same turn or mirror image of its figure,
  colors included, a drawing of that kind must be that image too.
  - Here the check refuses all eight wrong drawings that passed and accepts the
    two right ones. Over the runs of both puzzles it refuses 12 of 12 and
    accepts 9 of 9.
  - It refuses no training drawing of the 89 datasets, each judged by the other
    training pairs of its puzzle.
- **The middle line** of the grid or of the pattern, which the pairs do not
  tell apart.
- **Orientation.** The rules leave it as it is, which is right only for a figure
  that points nowhere.
- **Quote-free spellings.** This dataset holds no quote. The 89 datasets hold 85
  in all, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
