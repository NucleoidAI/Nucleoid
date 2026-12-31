# ARC-NUC-bda2d7a6 -- Nested Rings Trading Colors

Progress record for ARC training puzzle `bda2d7a6`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/bda2d7a6.json`](../data/training/bda2d7a6.json) |
| Instruction dataset | [`dataset.bda2d7a6.json`](../dataset/dataset.bda2d7a6.json): the puzzle's 3 original training pairs and its 2 test pairs, 5 picture instances, one per pair, each with the color of every ring as a list; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the plural description of [NUC 228](../../docs/nuc-0228.md), the integer ranges of [NUC 148](../../docs/nuc-0148.md), the sums of [NUC 68](../../docs/nuc-0068.md), the distinct values of [NUC 71](../../docs/nuc-0071.md), the leading runs of [NUC 209](../../docs/nuc-0209.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; one suggestion of an earlier record comes up again, describing several training pairs in one call, as in the record of [`bbc9ae5d`](ARC-NUC-bbc9ae5d.md) |
| Solver runs | 11 local runs of `agentic` on 31-Dec-2026 (UTC): the scored run and ten further runs, all exact matches |
| Updated | 31-Dec-2026 |

## Puzzle

Each training input is a square grid, 6 by 6 twice and 8 by 8 once. Square rings
fill it, one inside the other, around a center of 2 by 2 cells. Every ring is
one cell wide and has one color, and every grid has three colors, one of which
is 0. In the output the rings stay in place and their colors trade. In the order
in which the colors first appear from the edge inward, each becomes the one
before it, and the first becomes the last.

Color 0 trades like the others. It is the center in the first pair, the
outermost ring in the second, and the second ring in the third. In the third
pair the outermost ring and the center share a color, and both change alike.

`/arc-dataset` chose this puzzle by default, among the 296 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Several of
them share the smallest largest training matrix, 64 cells. Of these, this puzzle
has the fewest training cells in all, 272.

## Gestalt overview

- **Whole grid.** One picture of nested square rings in three colors, from the
  edge of the grid to its center. The output shows the same rings in other
  colors.
- **Figures.** The nested picture as a whole, then its rings. A ring of color 0
  looks like a gap or an empty margin.
- **Relations.** All rings share one center, and each lies one cell further in
  than the one around it. The colors follow each other in the same turn.
- **Change.** The shape stays and the colors trade. Since 0 trades too, the
  picture that one sees shrinks in the first pair and grows in the second,
  always around its center.
- **World model.** One object, the whole picture, with the color of each ring.
  The big picture did not fall short. One object for each color would, because
  color 0 trades too and has no cell to describe.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's two test pairs, which the same rules annotate.
Besides the six standard entries the class takes `ring_colors`, the color of
each ring from the edge of the grid to its center, with 0 for an empty one:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, ring_colors: list):

$Object.kind is l9100 if $Object.volume@first is (those ring in 1..=$Object.ring_colors@first.length: $Object.ring_colors@first[-ring] > 0).sum(ring => 8 * ring - 4) else unknown

if $Object.kind is not l9100 or Object.length > 1 or $Object.x@first + $Object.width@first / 2 + $Object.ring_colors@first.length < canvas_width:
    throw 'Object {{$Object.id}} must be the whole picture, with the color of each square ring from the edge of the grid to its center of 2 by 2 cells'

if $Object.kind is l9100:
    $Object.ring_colors is $Object.ring_colors@first.map(color => $Object.ring_colors@first.distinct()[$Object.ring_colors@first.distinct().indexOf(color) - 1])
    $Object.width is 2 * $Object.ring_colors.dropWhile(color => color is 0).length
    $Object.height is $Object.width
    $Object.x is $Object.x@first + ($Object.width@first - $Object.width) / 2
    $Object.y is $Object.y@first + ($Object.height@first - $Object.height) / 2
    $Object.volume is (those ring in 1..=$Object.ring_colors.length: $Object.ring_colors[-ring] > 0).sum(ring => 8 * ring - 4)
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** `l9100`, the kind that other datasets use for a whole picture, is a
  picture whose colored rings add up to its volume. Counted from the center, the
  first ring has 4 cells and each next one 8 more.
- **Validation.** The picture is alone on its canvas, and its list starts at the
  edge of the grid. Otherwise the second pair could be described without its
  empty outermost ring, as `[7, 6]`, and would draw a wrong picture.
- **Colors.** Each ring takes the color that comes before its own in the list of
  different colors. The index -1 names the last item, so the first color takes
  the last one.
- **Box and volume.** They measure what the picture shows. Empty rings at the
  edge lie outside the box, which keeps its center.
- **Quotes.** One, the message of the check. Its bare spelling is a
  `SyntaxError`.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the training pairs leave open

Of 416 ways to find a ring's new color, 24 give all three outputs. They agree
wherever three colors follow each other in the same turn from ring to ring, as
in every pair. Elsewhere they differ. For example, each ring could also take the
color of the ring around it.

The rules trade the colors, because rings of one color then still share one
afterwards, as the outermost ring and the center of the third pair do. The pairs
do not show:

- **Two colors, or more than three.** They trade by their order from the edge.
- **A wider ring or a larger center.** They count as neighboring rings of equal
  color.
- **A grid that is not square or has an odd side.** The rules refuse nearly all
  of them. The others get a place between two columns, which the solver reports.

### What the worker compared

| Rule set | Why not |
| --- | --- |
| The whole picture with the color of each ring | taken |
| The same for any rectangle, by the distance to the nearest edge | as many statements but much longer, and its stricter kind rules refuse fewer wrong descriptions |
| The kind from the box instead of the volume | refuses 183 instead of 319 of 500 wrong descriptions |
| The order of the colors as a property of its own | only restates the list |
| Every ring takes the color of the ring around it | rings of one color do not stay alike |
| A list of three colors that repeat | cannot state a wide ring |
| One object for each color | color 0 has no cell to describe |

### What the rules do with other input

The rules refuse all 524 divisions of the training grids into several objects.
Of 500 descriptions with one thing wrong they refuse 319, and 39 still give the
right output. The solver notices 98 of the others. The last 44 give a ring a
wrong color or exchange two rings, which nothing measures.

The caller ran the rules on 110 random pictures of its own, with two to seven
rings in three colors that follow each other in the same turn. All output states
are right, and each settles every cell of the output.

### Checks

The worker fixed every rule before it read the test pairs and changed none
afterwards. The caller found nothing to send back. It had worked out the same
reading on its own before the handoff.

The training pairs are the puzzle's, and every pair's masks merge to its input
and to its output. All 5 input states and all 5 output states come out again,
and so do the stored input and output states of all 109 datasets, 1,120 of 1,120
each. No hint was given.

This dataset is the first to count from the end of a list with a name, as in
`[-ring]`. So the round added a negated name to `subscript` in the
[dataset grammar](../arc.ebnf). With it all 1,555 programs of the 109 datasets
derive from the grammar, and each of its 119 narrowings refuses at least one of
them.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). On its 273 pages no text overlaps another or
leaves its frame. The puzzle joined the **ARC Benchmark** workflow's list, as
its 105th puzzle, and became the default in `arc/agentic/arc.config.json`, in
place of `10fcaaa3`.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 31-Dec-2026 08:34 | 0 | 0, an exact match | 170.9s | 19 | 315,480 and 3,865 | $0.0079 |
| `further1` | 31-Dec-2026 08:37 | 0 | 0, an exact match | 132.4s | 16 | 249,847 and 4,891 | $0.0081 |
| `further2` | 31-Dec-2026 08:38 | 0 | 0, an exact match | 131.4s | 20, 2 refused | 335,061 and 4,492 | $0.0092 |
| `further3` | 31-Dec-2026 08:39 | 0 | 0, an exact match | 108.4s | 20, 1 refused | 295,386 and 2,856 | $0.0114 |
| `further4` | 31-Dec-2026 08:42 | 0 | 0, an exact match | 103.4s | 20 | 306,480 and 2,801 | $0.0103 |
| `further5` | 31-Dec-2026 08:44 | 0 | 0, an exact match | 101.4s | 20, 1 refused | 321,765 and 3,767 | $0.0126 |
| `further6` | 31-Dec-2026 08:45 | 0 | 0, an exact match | 103.6s | 21 | 357,308 and 2,837 | $0.0125 |
| `further7` | 31-Dec-2026 08:46 | 0 | 0, an exact match | 99.2s | 21, 1 refused | 362,223 and 3,811 | $0.0114 |
| `further8` | 31-Dec-2026 08:46 | 0 | 0, an exact match | 96.2s | 21, 1 refused | 327,568 and 3,469 | $0.0127 |
| `further9` | 31-Dec-2026 08:47 | 0 | 0, an exact match | 101.0s | 19 | 302,592 and 2,666 | $0.0096 |
| `further10` | 31-Dec-2026 08:48 | 0 | 0, an exact match | 101.4s | 19 | 273,128 and 2,702 | $0.0100 |

Each run was
`bun --no-env-file run agentic bda2d7a6 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `8ac4ed0d` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pairs included, as the ARC instructions intend at this
stage. It solves the first of the two test pairs.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

**All eleven runs are exact matches.** Each needed one turn and took over the
dataset's rules unchanged, apart from the name of the kind, which the solver
changes in its examples.

**The first practice drawing failed in ten runs.** It shows a copy of the first
pair, whose picture shrinks to 4 by 4 cells. The agent drew only a part of its
left half. Each copy gets one attempt, so the solver skipped the pair. The copy
of the second pair, whose picture grows, was then right in all ten runs.
`further1` alone got the first one right.

**Six calls were refused in all.** Three runs sent the objects of all training
pairs in one call, which takes one pair at a time. `further2` and `further8`
sent the first copy once more, and one of these two drawings was right.
`further3` asked for the second copy without its description.

The solver samples at temperature 0 with a fixed seed, so these runs are no
independent trials and give no success rate.

## Open items

- **Several training pairs in one call.** Suggested, not applied, as in the
  record of [`bbc9ae5d`](ARC-NUC-bbc9ae5d.md): in
  `arc/agentic/src/workbench/tools/modeling.ts`, let `instances` take the
  objects of several training pairs at once. `further2`, `further5`, and
  `further7` each lost one call to the refusal.
- **A list of colors that nothing measures.** The check holds `ring_colors`
  against the volume, but no check compares its colors with the picture. Of the
  500 wrong descriptions, 44 pass for that reason. No run made such a mistake.
- **The readings above** that the training pairs leave open stay open.
- **Quote-free spellings.** The 109 datasets hold 100 quotes, one of them in
  this dataset, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
