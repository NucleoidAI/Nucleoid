# ARC-NUC-995c5fa3 -- Tile Forms Listed as Colored Rows

Progress record for ARC training puzzle `995c5fa3`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/995c5fa3.json`](../data/training/995c5fa3.json) |
| Instruction dataset | [`dataset.995c5fa3.json`](../dataset/dataset.995c5fa3.json): the puzzle's 4 original training pairs and its test pair, 15 tile instances, three per pair; each tile becomes one row in the color of its form; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the item words of [NUC 95](../../docs/nuc-0095.md), the count description of [NUC 235](../../docs/nuc-0235.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; one suggested, a check of the entries that the solver does not measure |
| Solver runs | 11 local runs of `agentic` on 30-Dec-2026 (UTC), the scored run and ten further runs: the scored run and eight further runs are exact matches, `further1` and `further3` each differ by 3 |
| Updated | 30-Dec-2026 |

## Puzzle

Each training input shows three tiles of color 5 side by side, four by four
cells each. A tile is full, or it has a gap of four cells: in its middle, half
on its left and half on its right side, or at its lower edge. The output is
three by three cells. Each tile, from left to right, becomes one row there, from
top to bottom, in the color of its form: 2 for a full tile, 8 for a gap in the
middle, 3 for gaps on both sides, and 4 for a gap at the lower edge.

`/arc-dataset` chose this puzzle by default, among the 306 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 56, and its training matrices have 260
cells in all.

## Gestalt overview

- **Whole grid.** An input is a strip of three equal gray tiles. The output is a
  small square of three colored rows. The picture becomes a list.
- **Figures.** The tiles, whole, in four forms. A gap matters only as what makes
  a form.
- **Relations.** Only the order of the tiles counts: left to right becomes top
  to bottom. No tile is compared with another.
- **Change.** A row of three cells replaces each tile, and the tile's form
  becomes the row's color. Nothing of its shape is left.
- **World model.** One object for each whole tile. This big-picture model was
  the start, and it was enough.

## Dataset

The dataset holds the four original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries and one more count, `center_volume`, the
tile's cells that lie on no edge of its box:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, center_volume: int):

$Object.kind is {16: l9100, 12: {0: l2228, 2: l4322, 4: l4196}[$Object.center_volume]}[$Object.volume@first]

if $Object.kind is null or $Object.width@first is not 4:
    throw 'Object {{$Object.id}} must be one whole tile in one of the four known forms'

$Object.fill_color is {l9100: 2, l2228: 8, l4322: 4, l4196: 3}[$Object.kind]

$Object.x is 0

$Object.y is count tile in Object: tile.x@first < $Object.x@first

$Object.width is 3

$Object.height is 1

$Object.orientation is 90

$Object.volume is $Object.width
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** A table instead of a condition, the first in the datasets. `l9100`
  is a full tile, as in
  [`dataset.93b581b8.json`](../dataset/dataset.93b581b8.json), `l2228` one with
  a gap in the middle, `l4322` one with a gap at an edge, and `l4196` one with
  gaps on two opposite sides. Any other object has the kind `null`.
- **Why one more count.** The six standard entries are equal for tiles that
  become different rows. Of 20 plain parts of a tile, the middle is the smallest
  whose number of cells differs in each form with a gap.
- **Color and row.** The kind decides only the color. The row is the number of
  tiles further left. All else is the same for every tile.
- **Validation.** Each object must be one whole tile, because the rules count
  the tiles.
- **Quotes.** One, the message of the validation rule. Its bare spelling is a
  `SyntaxError`.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the training pairs leave open

Of 78,732 ways to give each tile a line of the output and each form a color,
only one gives all four outputs. So the pairs settle the four forms and their
order. They do not show:

- **A gap at another edge.** The rules read it like the one at the lower edge,
  and gaps at the upper and lower edge like those on both sides.
- **More or fewer tiles.** Each gets its row, and every row stays three cells
  long. It could also be as long as the number of tiles.

### What the worker compared

All of these give the four training outputs.

| Formulation | Result |
| --- | --- |
| Two tables, one for the kind and one for its color | taken |
| The same without the validation rule | of 520 ways to divide the training grids into objects, 4 give a wrong output and 512 nothing that can be drawn |
| The validation rule asks for the kind alone | 4 of the 520 pass with a wrong output |
| A chain of conditions that ends in `unknown` | longer, and the validation rule refuses an `unknown` anyway |
| A list of holes instead of the count | a wrong picture in all four turned copies |
| The row from the tile's place, `x / (width + 1)` | no whole number in the solver's moved copies |

### What the rules do with other input

Of 500 descriptions of the training tiles with something wrong, the rules refuse
178, and 208 still give the right output. The solver would notice 106 of the
other 114. The last eight give a tile with a gap the `center_volume` of another
form, and nothing measured contradicts them. Of the 520 ways to divide the
training grids into objects, the rules refuse all but the four into whole tiles.

**The validation rule has a gap.** It reads the kind and the width, not the
height. So it takes a full tile without its upper or lower row for `l4322`, and
also four columns across two tiles. Of 2,569 rectangles cut out of the training
grids that are no whole tile, 16 pass, ten of the first sort and six of the
second. None can slip through in a grid that is described completely: the rules
refuse the rest of the grid, or the solver finds it uncovered. The worker found
this after it had read the test pair, so the rules stayed as they were.

The solver's practice copies turn each tile in its place. That changes neither
count, so every copy ends in the output of its training pair.

### Checks

The worker fixed every rule before it read the test pair and changed none
afterwards. The caller had worked out the same reading on its own before the
handoff. All orders tried of the rules and the objects give the same states, 840
of 840 on the training pairs.

The caller ran the worker's checks and its own on the final file. The training
pairs are the puzzle's, and every pair's masks merge to its input and to its
output. All 15 input states and all 15 output states come out again, and so do
the stored input and output states of all 99 datasets, 1,008 of 1,008 each. No
hint was given.

The [dataset grammar](../arc.ebnf) already fits. All 1,394 programs of the 99
datasets derive from it, and each of its 112 narrowings refuses at least one of
them.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 95th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `db3e9e38`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 30-Dec-2026 17:04 | 0 | 0, an exact match | 114.7s | 23 | 378,012 and 4,931 | $0.0055 |
| `further1` | 30-Dec-2026 17:07 | 3 | 3 | 107.0s | 21 | 283,849 and 4,796 | $0.0055 |
| `further2` | 30-Dec-2026 17:10 | 0 | 0, an exact match | 166.5s | 23 | 362,304 and 7,497 | $0.0057 |
| `further3` | 30-Dec-2026 17:12 | 3 | 3 | 122.0s | 20 | 261,097 and 5,821 | $0.0056 |
| `further4` | 30-Dec-2026 17:13 | 0 | 0, an exact match | 99.0s | 22 | 307,362 and 4,924 | $0.0048 |
| `further5` | 30-Dec-2026 17:14 | 0 | 0, an exact match | 102.2s | 22 | 307,063 and 4,925 | $0.0045 |
| `further6` | 30-Dec-2026 17:15 | 0 | 0, an exact match | 112.3s | 23 | 317,151 and 6,659 | $0.0073 |
| `further7` | 30-Dec-2026 17:17 | 0 | 0, an exact match | 122.9s | 22 | 312,912 and 5,096 | $0.0062 |
| `further8` | 30-Dec-2026 17:20 | 0 | 0, an exact match | 119.7s | 21 | 289,622 and 5,061 | $0.0060 |
| `further9` | 30-Dec-2026 17:23 | 0 | 0, an exact match | 109.0s | 22 | 307,537 and 4,929 | $0.0047 |
| `further10` | 30-Dec-2026 17:26 | 0 | 0, an exact match | 202.8s | 42 | 677,261 and 7,460 | $0.0086 |

Each run was
`bun --no-env-file run agentic 995c5fa3 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `fb345cbc` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

**Nine of eleven runs drew the test output right.** All took over this dataset's
rules unchanged on the first try, apart from the names of the kinds, which the
solver changes in its examples. The workbench refused none of 261 calls.

**The two others miscounted one tile.** In `further1` and in `further3` the
agent gave one test tile with a gap the `center_volume` of another form. The
rules then chose that form's color, and the agent drew the row in it. Drawing
and state agreed, so the workbench noticed nothing. The worker had named this
beforehand as the likeliest way to go wrong.

**Practice did not catch it.** All runs passed it at the first copy. In
`further3` the agent made the same mistake there already, and the workbench
validated the wrong row. The other 32 of the 33 rows are right.

**One run started over.** In `further10` the agent separated the test input into
its parts 13 times, at the end six times in a row with the same call. The
workbench then opened a new session, and that one went through.

The solver samples at temperature 0 with a fixed seed, so these runs are no
independent trials and give no success rate.

## Open items

- **A number that the solver does not measure stays unchecked.** This is what
  went wrong in both runs. Suggested, not applied: in
  `arc/agentic/src/workbench/findings.ts`, beside `misdrawn`, report an object
  that has the same cells as a training object, in any place, but another value
  of an entry that the workbench does not measure.
  - It would have reported both wrong test tiles before the submission, and the
    wrong practice copy as well. All 33 test tiles of these runs have such a
    twin.
  - In the 363 runs of this command so far that reached the model, it can judge
    278 entries. It reports nine, and all nine are wrong: these three, and six
    lists of cells in practice copies of
    [`a87f7484`](ARC-NUC-a87f7484.md).
  - It raises no false alarm on the training pairs of the datasets. Each pair
    was held out in turn, and all 63 entries that have a twin agree with it.
  - Whether the agent then corrects the number is not measured. An object
    without a twin stays unchecked.
- **The gap in the validation rule** stays open. A later rework of the dataset
  could close its first sort by asking for the height as well. That would leave
  all 15 stored states as they are.
- **The readings above** that the training pairs leave open stay open.
- **Quote-free spellings.** The dataset's one quote waits for them. The 99
  datasets hold 92 in all, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
