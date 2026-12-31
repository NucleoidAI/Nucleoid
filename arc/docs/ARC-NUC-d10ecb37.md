# ARC-NUC-d10ecb37 -- One Tile of the Turning Mosaic

Progress record for ARC training puzzle `d10ecb37`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/d10ecb37.json`](../data/training/d10ecb37.json) |
| Instruction dataset | [`dataset.d10ecb37.json`](../dataset/dataset.d10ecb37.json): the puzzle's 3 original training pairs and its test pair, 4 instances, one mosaic per pair; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the membership test `in` of [NUC 97](../../docs/nuc-0097.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; two suggestions of earlier records come up again: compare the colors of a drawing with what all training drawings share, and take several training pairs in one call, as in the records of [`a87f7484`](ARC-NUC-a87f7484.md) and [`bbc9ae5d`](ARC-NUC-bbc9ae5d.md) |
| Solver runs | 11 local runs of `agentic` on 31-Dec-2026 (UTC): the scored run and ten further runs, all exact matches |
| Updated | 31-Dec-2026 |

## Puzzle

Each training input is a mosaic. One block of two by two cells fills the whole
grid, again and again, turned by none, one, two, or three quarters. The output
is the block in the upper left corner, as it lies there.

The grids have 6 rows and 6 columns, 8 and 8, and 12 and 6, so they hold 9, 16,
and 18 blocks. In the first pair the block has an empty cell. All outputs are 2
by 2.

`/arc-dataset` chose this puzzle by default, among the 291 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has 72 cells, as few as that of `a65b410d`, but its training
matrices have fewer cells in all, 184 against 368.

## Gestalt overview

- **Whole grid.** The input is a full, colorful mosaic. The output is one small
  tile.
- **Figures.** The mosaic comes first, then the block that it repeats.
- **Relations.** Every block is the corner block, turned.
- **Change.** Everything but the corner block goes. Nothing moves, turns, or
  changes its color.
- **World model.** One object per grid, the whole mosaic, which shrinks to one
  block. Nothing finer was needed, because the block that stays has the same
  place and size in every pair.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries and no others:

```nuc
$Object.kind is l9100 if $Object.width@first % 2 is 0 and $Object.height@first % 2 is 0 and 4 * $Object.volume@first / ($Object.width@first * $Object.height@first) in [3, 4] else unknown

if $Object.kind is not l9100 or Object.length > 1:
    throw 'Object {{$Object.id}} must be the whole mosaic of blocks of two by two cells'

if $Object.kind is l9100:
    $Object.width is 2
    $Object.height is 2
    $Object.volume is 4 * $Object.volume@first / ($Object.width@first * $Object.height@first)
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** `l9100` is a pattern that repeats. Its sides are even, and it has
  three or four cells for each block of two by two. With fewer, empty cells
  could make the box of the kept block smaller than two by two.
- **Check.** Each object must be the whole mosaic, the only one on its canvas.
- **Change.** The mosaic is cut down to its corner block. All blocks have the
  same number of cells, so the block's volume is its share of the mosaic's: 3 in
  the first pair and 4 in the others.
- **Quotes.** One, the message of the check. Its bare spelling is a
  `SyntaxError`.

The [README](../README.md#instruction-datasets) describes the dataset in full.

The [dataset grammar](../arc.ebnf) already fits. All 1,691 programs of the 114
datasets derive from it, and each of its 125 narrowings refuses at least one of
them.

### What the training pairs leave open

Of 3,655 ways to cut a piece out of the input, to gather cells at equal
distances, or to pick a block, five give all three outputs. All five give the
corner block.

- **The size of the block.** It is two by two in every pair, and the rules hold
  it as a number. They refuse most mosaics of larger blocks and cut the others
  wrongly. Rules that find the size would need an entry for it, and the solver
  cannot measure that.
- **A full picture that is no mosaic.** It is cut to its corner as well when its
  sides are even, since the measured numbers do not say that its blocks are
  alike.
- **Blocks that are only repeated or mirrored, or that look the same after a
  turn.** The corner block stays, because no rule reads the turns.
- **A mosaic away from the corner of the grid.** It keeps its own corner block,
  in its place.

### What the worker compared

These models give the training outputs too:

| Objects | Why not |
| --- | --- |
| The whole mosaic | taken |
| The corner block and the rest | whoever describes the grid has already cut out the answer |
| Every block, kept by its place | 43 objects instead of 3, and nothing says that they are alike |
| Every block as a turn of the corner one | needs a list of colors that the solver cannot measure, and the output does not depend on it |
| The whole mosaic, with the number of blocks in its description | works for larger blocks, but the solver cannot measure this number, and a few wrong ones draw a wrong picture |

### What the rules do with other input

Of 556 divisions of the training grids into objects the rules refuse all but the
three whole mosaics. Without the check, 168 of them would draw a wrong picture.
Of 500 descriptions with one thing wrong the rules refuse 364, and 60 still give
the right output. The solver notices the other 76 on any input.

The caller ran the rules on 120 random mosaics of its own. All 60 of blocks with
three or four cells came out right, and all 30 of blocks with fewer were
refused. Of 30 mosaics of blocks of three by three cells, 27 were refused and 3
cut wrongly.

### Checks

The worker fixed every rule before it read the test pair and changed none
afterwards. The caller found nothing to send back. It had worked out the same
reading on its own before the handoff.

The training pairs are the puzzle's, and every pair's masks merge to its input
and to its output. All 4 input states and all 4 output states come out again,
and so do the stored input and output states of all 114 datasets, 1,224 of 1,224
each. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). On its 294 pages no text overlaps another or
leaves its frame. The puzzle joined the **ARC Benchmark** workflow's list, as
its 110th puzzle, and became the default in `arc/agentic/arc.config.json`, in
place of `beb8660c`.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 31-Dec-2026 16:53 | 0 | 0, an exact match | 112.4s | 18, 1 refused | 253,244 and 2,562 | $0.0041 |
| `further1` | 31-Dec-2026 16:57 | 0 | 0, an exact match | 117.0s | 24, 1 refused | 445,235 and 2,908 | $0.0054 |
| `further2` | 31-Dec-2026 16:55 | 0 | 0, an exact match | 108.2s | 17 | 217,145 and 1,811 | $0.0029 |
| `further3` | 31-Dec-2026 17:00 | 0 | 0, an exact match | 115.2s | 17 | 246,738 and 2,373 | $0.0029 |
| `further4` | 31-Dec-2026 17:02 | 0 | 0, an exact match | 88.5s | 18, 1 refused | 268,414 and 2,563 | $0.0056 |
| `further5` | 31-Dec-2026 17:03 | 0 | 0, an exact match | 82.6s | 17 | 242,898 and 1,801 | $0.0037 |
| `further6` | 31-Dec-2026 17:04 | 0 | 0, an exact match | 91.1s | 19, 1 refused | 277,175 and 2,862 | $0.0074 |
| `further7` | 31-Dec-2026 17:06 | 0 | 0, an exact match | 102.7s | 17 | 223,176 and 1,812 | $0.0039 |
| `further8` | 31-Dec-2026 17:07 | 0 | 0, an exact match | 79.3s | 17 | 225,019 and 2,099 | $0.0039 |
| `further9` | 31-Dec-2026 17:08 | 0 | 0, an exact match | 89.0s | 20 | 243,173 and 1,938 | $0.0035 |
| `further10` | 31-Dec-2026 17:09 | 0 | 0, an exact match | 164.7s | 29 | 442,885 and 2,782 | $0.0128 |

Each run was
`bun --no-env-file run agentic d10ecb37 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `57fa3ed4` (`nucleoid 1.0.0`, built at `7afbd175`, since
when `src/` has not changed), and no dataset changed during them. The solver
offers its model every instruction dataset, this one with its annotated test
pair included, as the ARC instructions intend at this stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

**All eleven runs are exact matches**, and all ended with the dataset's rules
unchanged, apart from the name of the kind, which the solver changes in its
examples. The solver refused only 4 of 213 calls.

**Six runs passed the practice pair with a wrong drawing.** The solver turns the
mosaic of a training pair by 90 degrees and asks for the output of the copy.
That is the corner block of the turned mosaic. The scored run, `further2`,
`further4`, `further5`, `further7`, and `further9` drew the training output
instead, as it is. The solver accepted it, since it compares only the place, the
box, and the number of cells, which are the same. The other five runs drew the
right block, two of them only for a second pair.

**`further10` was started over.** It had read the same example five times in a
row. In the new session it read less and went straight on.

The solver samples at temperature 0 with a fixed seed, so these runs are no
independent trials and give no success rate.

## Open items

- **A drawing with wrong colors can pass.** Suggested, not applied, as in the
  record of [`a87f7484`](ARC-NUC-a87f7484.md): in
  `arc/agentic/src/workbench/findings.ts`, let `misdrawn` compare the colors of
  a drawing with what all training drawings of its kind share. Here every drawn
  cell has the color that the input has in its place. This check would refuse
  the six wrong practice drawings, and none of the five right ones or of the
  eleven for the test input.
- **Several training pairs in one call.** Suggested, not applied, as in the
  record of [`bbc9ae5d`](ARC-NUC-bbc9ae5d.md): in
  `arc/agentic/src/workbench/tools/modeling.ts`, let `instances` take them. The
  scored run, `further1`, and `further4` lost a call each to this.
- **The readings above** that the training pairs leave open stay open.
- **Quote-free spellings.** The 114 datasets hold 105 quotes, one of them in
  this dataset, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
