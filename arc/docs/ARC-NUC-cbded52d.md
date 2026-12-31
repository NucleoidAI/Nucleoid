# ARC-NUC-cbded52d -- Shared Marks on the Tile Between

Progress record for ARC training puzzle `cbded52d`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/cbded52d.json`](../data/training/cbded52d.json) |
| Instruction dataset | [`dataset.cbded52d.json`](../dataset/dataset.cbded52d.json): the puzzle's 3 original training pairs and its test pair, 36 tile instances, nine per pair, each with its marks as a list; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the plural description of [NUC 228](../../docs/nuc-0228.md), the quantifiers of [NUC 62](../../docs/nuc-0062.md), [NUC 204](../../docs/nuc-0204.md), and [NUC 250](../../docs/nuc-0250.md), the membership tests of [NUC 97](../../docs/nuc-0097.md), the distinct values of [NUC 71](../../docs/nuc-0071.md), the slices of [NUC 61](../../docs/nuc-0061.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; two suggestions of earlier records come up again, comparing a drawing with the list in its state, as in the record of [`a3df8b1e`](ARC-NUC-a3df8b1e.md), and comparing the list in a description with the object's cells, as in the record of [`99b1bc43`](ARC-NUC-99b1bc43.md) |
| Solver runs | 11 local runs of `agentic` on 31-Dec-2026 (UTC): the scored run is an exact match; of the ten further runs seven are exact, and three differ by 4, 2, and 1 |
| Updated | 31-Dec-2026 |

## Puzzle

Each training input is an 8 by 8 grid with nine tiles in three rows and three
columns, with one empty row or column between neighbors. A tile has 2 by 2 cells
of color 1. Some tiles carry one or two marks, single cells in another color.

When the two outer tiles of a row or a column carry the same mark, the tile
between them gets it as well. The same mark means the same color at the same
place in the tile. Everything else stays. The training pairs show this seven
times: in four rows and three columns. Twice they show the same mark in two
opposite corner tiles, and there the middle tile gets nothing.

`/arc-dataset` chose this puzzle by default, among the 295 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Two of them
share the smallest largest training matrix, 64 cells. This one has fewer
training cells in all, 384.

## Gestalt overview

- **Whole grid.** A board of nine equal tiles, three by three. The output is the
  same board with a few more marks.
- **Figures.** The tiles, some of them with one or two marks.
- **Relations.** Tiles stand in rows and columns of three. Two tiles are alike
  in a mark, and a third lies midway between them.
- **Change.** No tile moves, grows, or disappears. A mark that both ends of a
  row or a column share also appears in the middle.
- **World model.** One object for each tile, the figure seen first, so nothing
  finer was needed. The whole picture as one object gives the training outputs
  too, but its rule has to speak of single cells six columns or rows apart.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. Besides
the six standard entries the class takes `marks`, the cells of the tile in
another color, as `[column, row, color]` from the tile's own corner:

```nuc
$Object.kind is l9100 if $Object.volume is $Object.width * $Object.height and all mark in $Object.marks@first: mark[0] < $Object.width and mark[1] < $Object.height else unknown

if $Object.kind is not l9100 or not (all distinct mark in $Object.marks: mark[:2]) or not all equal tile in Object: [tile.width, tile.height]:
    throw 'Object {{$Object.id}} must be a full tile of the same size as every other, with its marks counted from its own corner, one at most for each cell'

if $Object.kind is l9100:
    $Object.marks is (those start in Object, mark in start.marks@first, end in Object: mark in end.marks@first and start.x + end.x is 2 * $Object.x and start.y + end.y is 2 * $Object.y and (start.x is end.x or start.y is end.y)).map(shared => shared.mark).distinct()
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** `l9100` is a full tile whose marks lie inside it.
- **Change.** A tile has the marks that two tiles share when it lies midway
  between them in one row or column. It also lies midway between itself and
  itself, so the same statement keeps its own marks.
- **Check.** All tiles must have one size, since the rule compares their
  corners. Each cell may have one mark at most. So the rules also refuse a board
  on which a row and a column bring two colors to one cell.
- **Places.** The marks count from the tile's corner and not from the grid's,
  because the rules compare the marks of different tiles.
- **Quotes.** One, the message of the check. Its bare spelling is a
  `SyntaxError`.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the training pairs leave open

Of 474 ways to spread the marks, 48 give all three outputs. They differ only in
cases that no pair shows. In most of these the rules add nothing:

- **Different marks at the two ends**, in color or in place.
- **Equal marks in neighboring tiles.**
- **A new mark that would complete another pair.** Only the marks of the input
  count.

A row of more than three tiles is open too. There the rules give the mark only
to the tile exactly midway. When a new mark falls on a mark of another color,
they refuse the board.

### What the worker compared

| Rule set | Why not |
| --- | --- |
| One object for each tile, one statement for old and new marks | taken |
| Two colors allowed on one cell | the state no longer settles that cell |
| No condition on the sizes of the tiles | 6 of 15 divisions with one cut tile give a wrong output |
| No condition on the places of the marks | refuses none of 60 descriptions with a wrong corner, instead of 29 |
| No check | all of the above |
| The new marks in a list of their own | the reader has to put two lists together |
| Places counted from the grid | has to compute every place back into its tile |
| The whole picture as one object | on 60 boards with tiles of other sizes and gaps it draws 5 right, the tiles all 60 |

### What the rules do with other input

The rules refuse 547 of 559 divisions of the training grids into objects. The
other 12 are the tiles themselves, or all tiles cut alike, and give the right
output. Of 500 descriptions with one thing wrong the rules refuse 216, and 99
still give the right output. The solver notices 116 of the others. The last 69
misstate a mark, which nothing measures.

The caller ran the rules on 140 random boards of its own, 56 of them with tiles
of another size or gap. The rules gave every tile the marks that the caller's
own reading expects, on 137 boards. They refused the other three, and only on
these would one cell have had two colors.

### Checks

The worker fixed every rule before it read the test pair and changed none
afterwards. The caller found nothing to send back. It had worked out the same
reading on its own before the handoff.

The training pairs are the puzzle's, and every pair's masks merge to its input
and to its output. All 36 input states and all 36 output states come out again,
and so do the stored input and output states of all 110 datasets, 1,156 of 1,156
each. No hint was given.

This dataset is the first to use `all distinct` and `all equal`, and the first
whose plural description draws from three lists. So the round added both
quantifiers after `not`, and a repeated list source, to the
[dataset grammar](../arc.ebnf). With them all 1,595 programs of the 110 datasets
derive from the grammar, and each of its 124 narrowings refuses at least one of
them.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). On its 278 pages no text overlaps another or
leaves its frame. The puzzle joined the **ARC Benchmark** workflow's list, as
its 106th puzzle, and became the default in `arc/agentic/arc.config.json`, in
place of `bda2d7a6`.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 31-Dec-2026 10:21 | 0 | 0, an exact match | 216.8s | 32 | 507,074 and 16,510 | $0.0237 |
| `further1` | 31-Dec-2026 10:26 | 0 | 0, an exact match | 247.5s | 33 | 571,242 and 16,553 | $0.0214 |
| `further2` | 31-Dec-2026 10:25 | 0 | 0, an exact match | 203.7s | 32 | 518,148 and 17,899 | $0.0208 |
| `further3` | 31-Dec-2026 10:28 | 0 | 0, an exact match | 209.3s | 32 | 531,689 and 16,511 | $0.0168 |
| `further4` | 31-Dec-2026 10:31 | 0 | 0, an exact match | 250.3s | 33, 1 refused | 668,304 and 18,403 | $0.0172 |
| `further5` | 31-Dec-2026 10:33 | 4 | 4 | 238.7s | 32 | 578,826 and 18,105 | $0.0166 |
| `further6` | 31-Dec-2026 10:36 | 0 | 0, an exact match | 233.8s | 34 | 568,427 and 16,611 | $0.0157 |
| `further7` | 31-Dec-2026 10:40 | 0 | 0, an exact match | 204.1s | 33 | 588,484 and 18,964 | $0.0195 |
| `further8` | 31-Dec-2026 10:41 | 2 | 2 | 198.5s | 32 | 541,613 and 18,854 | $0.0120 |
| `further9` | 31-Dec-2026 10:43 | 1 | 1 | 200.2s | 35 | 555,146 and 16,626 | $0.0193 |
| `further10` | 31-Dec-2026 10:46 | 0 | 0, an exact match | 178.3s | 32 | 531,773 and 16,511 | $0.0138 |

Each run was
`bun --no-env-file run agentic cbded52d --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `41539e96` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

**The scored run and seven of the ten further runs are exact matches.** Each run
needed one turn and took over the dataset's rules unchanged, apart from the name
of the kind, which the solver changes in its examples.

**The other three misplaced or forgot a new mark.** `further5` and `further8`
drew new marks on another cell of the tile, in two tiles and in one, and
`further9` left one out. The states of these tiles were right, so each drawing
contradicts the list in its own state. The solver does not compare the two and
reported nothing.

**The practice copies showed the same weakness.** Each copy turns a tile by 90
degrees, and its marks move to other cells. In six runs, the scored one among
them, the agent described turned tiles with their marks from before the turn. In
every run at least one practice drawing had a mark missing or on a wrong cell,
31 of 99 in all. The solver accepted all 99, because it measures neither the
lists nor the colors.

One call was refused in all: `further4` asked for the states of the test tiles
before it had finished its practice.

The solver samples at temperature 0 with a fixed seed, so these runs are no
independent trials and give no success rate.

## Open items

- **A drawing that contradicts the list in its state.** Suggested, not applied,
  as in the record of [`a3df8b1e`](ARC-NUC-a3df8b1e.md): in
  `arc/agentic/src/workbench/findings.ts`, let `misdrawn` compare the two
  wherever the training drawings show what the list names. Here `marks` names
  the cells in another color, with that color. The comparison refuses the four
  wrong test drawings of these runs and none of the 95 right ones.
- **A list that does not fit the object's cells.** Suggested, not applied, as in
  the record of [`99b1bc43`](ARC-NUC-99b1bc43.md): in the same file, let
  `misdescribed` compare the list in a description with the cells. Of the 55
  turned tiles with marks, 28 had a wrong list. The agent must then be able to
  correct a practice copy.
- **The readings above** that the training pairs leave open stay open.
- **Quote-free spellings.** The 110 datasets hold 101 quotes, one of them in
  this dataset, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
