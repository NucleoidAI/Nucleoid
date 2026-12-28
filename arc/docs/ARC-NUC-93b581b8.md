# ARC-NUC-93b581b8 -- Corner Blocks in the Opposite Colors

Progress record for ARC training puzzle `93b581b8`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/93b581b8.json`](../data/training/93b581b8.json) |
| Instruction dataset | [`dataset.93b581b8.json`](../dataset/dataset.93b581b8.json): the puzzle's 3 original training pairs and its test pair, 4 instances, one per pair; one rule decides the object's kind from its box and its volume; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the prefix operators `max of` and `min of` from [NUC 75](../../docs/nuc-0075.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the comparison `is` of [NUC 86](../../docs/nuc-0086.md), and the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md); this dataset holds no quote, and the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the others, so no quote-free NUC was started |
| Solver changes | None applied; two are suggested, not applied: refuse an empty drawing of an object that has cells, and check the kind that the rules give a test object |
| Solver runs | 11 local runs of `agentic` on 28-Dec-2026 (UTC), the scored run among them, all exact matches |
| Updated | 28-Dec-2026 |

## Puzzle

Every training input shows one tile of 2 by 2 cells in four colors on an empty
grid of 6 rows and 6 columns. The output keeps the tile and sets a block at each
of its corners. Every block is as large as the tile and has the color of the
cell on the opposite side of the tile. The edges of the grid cut the blocks off
where they reach too far, as in the second training pair.

`/arc-dataset` chose this puzzle by default, among the 334 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 36, and it has the fewest cells in total
among the available puzzles with that count, 216.

## Gestalt overview

- **Whole grid.** Each input is an empty square grid with one small colorful
  tile near its middle. Each output is a large checkered figure that reaches
  across most of the grid.
- **Figures.** The tile, a single square of 2 by 2 cells. In the output it is
  the same tile, with four solid blocks around it.
- **Relations.** Each block touches the tile at one corner, is as large as the
  tile, and takes its color from the cell diagonally across. Together the four
  blocks are the tile after half a turn, enlarged.
- **Change.** The tile stays where it is and grows into a figure three tiles
  wide and three high, with only its middle and its corners filled. There are
  82,944 ways to give the four corners one block size, one distance from the
  tile, and the color of a cell each. Only this one gives all three training
  outputs.
- **World model.** One object per grid, the whole tile. The big picture was
  enough, so nothing finer is needed, and no object lists its colors.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
object is the tile. It takes the standard entries without `kind`, and nothing
else:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l9100 if $Object.width@first is 2 and $Object.height@first is 2 and $Object.volume@first is 4 else unknown

if $Object.kind is l9100:
    $Object.corner_colors is opposite
    $Object.x is max of [0, $Object.x@first - $Object.width@first]
    $Object.y is max of [0, $Object.y@first - $Object.height@first]
    $Object.width is min of [canvas_width, $Object.x@first + 2 * $Object.width@first] - $Object.x
    $Object.height is min of [canvas_height, $Object.y@first + 2 * $Object.height@first] - $Object.y
    $Object.volume is $Object.volume@first + ($Object.width - $Object.width@first) * ($Object.height - $Object.height@first)
else:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** `l9100` is a solid block, as in [`4c4377d9`](ARC-NUC-4c4377d9.md).
  Here it has to be the tile of 2 by 2 cells, because each corner takes the
  color of exactly one of its cells. A part of a tile stays `unknown`.
- **Colors.** `corner_colors is opposite` says in one word where every corner
  takes its color. In [`a9f96cdd`](ARC-NUC-a9f96cdd.md) the same property lists
  four fixed colors. Here they are the tile's own, so no list is needed.
- **Place and size.** The figure reaches one tile beyond the tile on each side,
  as far as the grid goes.
- **Volume.** The blocks fill every cell of that box outside the tile's own
  columns and rows, so the volume grows by the added width times the added
  height.
- **No validation rule.** One that refused a part of a tile would only restate
  the kind.
- **No quote.** The kinds and `opposite` are bare words, the class has no
  default, and nothing throws a message.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the worker compared

All of these formulations give the three training outputs:

| Formulation | Why not taken |
| --- | --- |
| The whole tile, one word for its corners | taken |
| The tile lists its colors, and a rule reverses the list | the list repeats what the mask shows, and the solver cannot measure it |
| Any filled box, which must be the only object | needs a validation rule and a quote, and still draws 24 wrong outputs when cells are left out |
| Any filled box, without a validation rule | draws a wrong output for almost every part of a tile |
| The distances 2 and 4 as numbers | shorter, but does not say that the blocks are as large as the tile |
| Lists of the columns and the rows that fit, as in `a9f96cdd` | longer, and stores two helper lists |
| Four single cells that look for one another | pixel level, which nothing in the training pairs calls for |

### What the rules refuse

The rules refuse nothing on purpose. The worker ran them on wrong descriptions
of the three training tiles:

| Descriptions | Number | Error raised | Output right | Nothing drawn | Output wrong |
| --- | --- | --- | --- | --- | --- |
| One thing wrong | 199 | 0 | 39 | 127 | 33 |
| The tile divided in another way | 42 | 0 | 0 | 42 | 0 |
| Cells left out | 108 | 0 | 0 | 108 | 0 |

The 33 wrong outputs all come from a wrong place, which the solver's measuring
refuses.

### Checks

The dataset uses no form that the [dataset grammar](../arc.ebnf) lacked, so the
grammar stays as it was. A throwaway recognizer derives all 1,002 programs of
the 71 datasets from it, and at least one of them needs each alternative,
optional part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, and every
pair's masks merge to its input and to its output without overlap. All 4 input
states and all 4 output states come out again, and so do the stored input and
output states of all 71 datasets, 734 of 734 each. Two more scripts confirmed
the transformation on the three training pairs and that only one of the 82,944
readings gives their outputs. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 67th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `ce4f8723`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 28-Dec-2026 21:09 | 0 | 0, an exact match | 72.3s | 25, 1 refused | 342,323 and 2,798 | $0.0057 |
| `further1` | 28-Dec-2026 21:11 | 0 | 0, an exact match | 115.2s | 22, 2 refused | 309,844 and 2,809 | $0.0044 |
| `further2` | 28-Dec-2026 21:11 | 0 | 0, an exact match | 112.9s | 25 | 363,140 and 2,716 | $0.0046 |
| `further3` | 28-Dec-2026 21:13 | 0 | 0, an exact match | 118.9s | 25 | 376,947 and 2,933 | $0.0060 |
| `further4` | 28-Dec-2026 21:13 | 0 | 0, an exact match | 117.3s | 24 | 355,203 and 2,839 | $0.0069 |
| `further5` | 28-Dec-2026 21:15 | 0 | 0, an exact match | 108.6s | 25, 1 refused | 369,217 and 2,914 | $0.0068 |
| `further6` | 28-Dec-2026 21:15 | 0 | 0, an exact match | 98.2s | 22, 1 refused | 290,946 and 2,636 | $0.0053 |
| `further7` | 28-Dec-2026 21:16 | 0 | 0, an exact match | 117.0s | 24 | 346,302 and 2,825 | $0.0057 |
| `further8` | 28-Dec-2026 21:16 | 0 | 0, an exact match | 119.4s | 21, 1 refused | 281,638 and 3,189 | $0.0043 |
| `further9` | 28-Dec-2026 21:18 | 0 | 0, an exact match | 104.5s | 24 | 360,617 and 2,773 | $0.0048 |
| `further10` | 28-Dec-2026 21:18 | 0 | 0, an exact match | 104.7s | 24, 1 refused | 325,843 and 2,906 | $0.0051 |

Each run was
`bun --no-env-file run agentic 93b581b8 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `95859652` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

In every run the agent read this dataset first and took over its rules
unchanged, apart from the kind's name, which the solver renames in its examples.
Its drawing of the test object was right at the first try in ten runs and at the
second in one. The workbench refused 7 of 261 calls.

**The practice drawings were all wrong.** Before the test input, the agent
draws moved and turned copies of the training tiles, which no dataset shows. Of
30 such drawings, 18 were empty and 9 had missing or misplaced cells. The
workbench validated the other 3, whose 20 cells are all in place, but 8, 8, and
16 of the 16 corner cells have a wrong color. In eight runs all three practice
pairs were skipped, and the test input opened all the same, as the solver
documents. The exact matches therefore do not show that the agent can draw this
change for a tile it has not seen. Runs at this stage are not held-out tests.

## Open items

- **An empty drawing uses up a practice pair.** Each pair gets one attempt, and
  a drawing without a cell counts as one, although the object's state asks for
  13 or 20 cells. This ended 18 of the 30 practice pairs here. In the 45 runs of
  the four puzzles before, 5 of 58 practice drawings were empty.
  - Suggested, not applied: in `renderCopy` of
    `arc/agentic/src/workbench/tools/composition.ts`, refuse a drawing without a
    cell when the object's volume is above 0, so that the agent draws it again.
    The record of [`a79310a0`](ARC-NUC-a79310a0.md) suggests the same.
- **Wrong colors pass in a practice drawing.** The workbench compares a
  drawing's cells one by one only with those of a training object of the same
  figure and state, or with a figure that keeps its shape. A tile that grows has
  neither, and `opposite` is a word that it cannot measure. So it checked only
  the place, the size, and the number of cells, and took three drawings in wrong
  colors. No change is suggested yet.
- **Nothing checks the kind that the rules give a test object.** Offline, each
  training pair in turn stood in for the test input, with its tile described in
  one of the 14 other ways to divide it. In all 42 cases every object ended as
  `unknown`, and the workbench accepted an empty prediction without an open
  check.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, let
    `unseen` compare the kind in the output state with the kinds that the
    training objects end with, as the record of
    [`ce4f8723`](ARC-NUC-ce4f8723.md) proposes.
- **A left-out `x` or `y` goes unnoticed in a training pair,** because the
  workbench compares only numbers. On the test input it refused the one that the
  worker tried. Several earlier records suggest that `instances` refuse an
  implementation that leaves out a constructor argument.
- **The size of the blocks is partly an assumption.** No training tile has more
  than two rows above it or two columns to its left. Only the bottom right block
  is therefore settled on its own. The others follow from giving all four the
  same size, and the test pair agrees with it.
- **A grid exactly as wide or as high as the tile.** The rules would draw the
  right picture but state too large a box. No pair shows such a grid.
- **Quote-free spellings.** This dataset holds no quote. The 71 datasets hold 75
  in all, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
