# ARC-NUC-ce9e57f2 -- The Lower Half Of Each Bar Recolored

Progress record for ARC training puzzle `ce9e57f2`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/ce9e57f2.json`](../data/training/ce9e57f2.json) |
| Instruction dataset | [`dataset.ce9e57f2.json`](../dataset/dataset.ce9e57f2.json): the puzzle's 3 original training pairs and its test pair, 16 instances, four per pair, one per bar; one rule decides an object's kind from its box and volume; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None |
| Solver changes | None applied; two are suggested, not applied: compare the number of cells a drawing has in a color with the number in its state, and, as in an earlier record, a second practice routine without a turn; see [Open items](#open-items) |
| Solver runs | 11 local runs of `agentic` on 1-Jan-2027 (UTC): the scored run, which differs by 2, and ten further runs, one of them an exact match |
| Updated | 1-Jan-2027 |

## Puzzle

Each training input shows four vertical bars in color 2, one cell wide and three
to eight cells high. All of them stand on the bottom edge of the grid, with one
empty column between them. In the output the lower half of each bar has color 8.
When a bar has an odd number of cells, its middle cell keeps color 2. Everything
else stays as it is.

`/arc-dataset` chose this puzzle by default, among the 266 training puzzles that
were available. Its largest training matrix has the fewest cells, 81, and among
the puzzles of that size its training matrices together have the fewest, 432.

## Gestalt overview

- **Whole grid.** A bar chart in one color becomes the same chart in two colors.
- **Figures.** Each bar is one figure, an upright line of its own length. The
  bars stand side by side on the bottom edge.
- **Relations.** The bars share their ground and differ in length. Each is
  divided by its own length alone, whatever its neighbors are like.
- **Change.** The lower half of every bar takes the second color. Nothing moves,
  grows or vanishes.
- **World model.** Each object is one whole bar. The whole chart as one object
  falls short, because its box and volume do not say how long each bar is, and
  no single row divides the colors of all bars.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class has only the six standard entries:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l8001 if [$Object.width, $Object.height].sort() is [1, $Object.volume] else unknown

if $Object.kind is not l8001 or any part in Object: part.x is $Object.x and part.y is $Object.y + $Object.height:
    throw 'Object {{$Object.id}} must be one whole bar'

if $Object.kind is l8001:
    $Object.lower_height is Math.floor($Object.height / 2)
    $Object.lower_color is 8
```

- **Kind.** `l8001` is a line, one cell wide or one cell high. Its box and its
  volume decide it, as in [`08ed6ac7`](datasets/08ed6ac7.md), another bar chart.
- **Validation.** It asks for one whole bar: each part of a divided one would
  get a lower half of its own. It also refuses two bars described as one.
- **Transformation.** The state names the lower part by its height and its
  color. Half of an odd number is rounded down, so the middle cell keeps its
  color.

The [dataset's page](datasets/ce9e57f2.md) describes it in full. The
[dataset grammar](../arc.ebnf) already fits: all 2,090 programs of the 138
datasets derive from it, and each of its 128 narrowings refuses at least one.

The worker ran 132 descriptions of the training inputs with one thing wrong. The
rules refused 69 and were right for 39. The other 24 went wrong, all without an
`x` or a `y`, which the workbench reports itself for a test object. The rules
also refused all 133 wrong divisions of a grid into objects.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 1-Jan-2027 16:20 | 2 | 2 | 159.0s | 24 | 507,902 and 8,576 | $0.0127 |
| `further1` | 1-Jan-2027 16:23 | 2 | 2 | 135.8s | 24 | 461,119 and 8,423 | $0.0095 |
| `further2` | 1-Jan-2027 16:27 | 1 | 1 | 138.3s | 25 | 672,567 and 9,780 | $0.0104 |
| `further3` | 1-Jan-2027 16:29 | 2 | 2 | 111.3s | 27, 1 refused | 562,390 and 10,513 | $0.0091 |
| `further4` | 1-Jan-2027 16:30 | 2 | 2 | 111.3s | 26, 1 refused | 590,505 and 10,460 | $0.0111 |
| `further5` | 1-Jan-2027 16:31 | 1 | 1 | 140.7s | 29, 4 refused | 688,027 and 17,046 | $0.0129 |
| `further6` | 1-Jan-2027 16:32 | 3 | 3 | 120.2s | 30 | 642,462 and 8,993 | $0.0126 |
| `further7` | 1-Jan-2027 16:32 | 2 | 2 | 120.5s | 25 | 407,898 and 8,501 | $0.0085 |
| `further8` | 1-Jan-2027 16:33 | 0 | 0, an exact match | 123.3s | 23 | 371,649 and 9,696 | $0.0089 |
| `further9` | 1-Jan-2027 16:34 | 1 | 1 | 116.0s | 28 | 681,437 and 9,644 | $0.0110 |
| `further10` | 1-Jan-2027 16:35 | 1 | 1 | 198.0s | 44, 10 refused | 870,366 and 32,338 | $0.0229 |

Each run was
`bun --no-env-file run agentic ce9e57f2 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `978f8448` (`nucleoid 1.0.0`), and no dataset changed
during them.

`run` is the scored run. The number of further runs was fixed before the first
of them, and three ran at a time, because the machine has no memory for more.
`further8` is an exact match. The other ten differ by 1 to 3 cells, all for the
same reason. The rules gave every test bar the right state, but the agent typed
one bar with a lower part of another height than its state names, one to three
cells too short in eight runs and one cell too long in two. The bar as a whole
had the right place and length. When no training bar is equally long, the
workbench compares the outline of a drawing and not its colors, so it accepted
these. The other three bars were right in every run.

## Open items

- **A drawing that contradicts a number in its state.** This ended all ten runs
  that did not pass.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, let
    `misdrawn` count the cells that a drawing has in a color its state names,
    here `lower_color`, and compare them with a number in the state, here
    `lower_height`, wherever the two agree in every training drawing of the
    kind. The [record of `a3df8b1e`](ARC-NUC-a3df8b1e.md#open-items) suggests
    the same for a list.
  - The workbench accepted 44 test drawings in these runs. The count contradicts
    the state in the ten above and agrees with it in the other 34.
  - For the one test bar that is as long as a training bar, the workbench
    compares the cells. It refused four wrong drawings of it, and the agent
    corrected each.
- **Practice that never draws the change.** The only practice routine turns the
  grid by a quarter, so all 44 practice drawings that passed show lying bars,
  which the rules leave as they are. None had a cell in color 8.
  - Suggested, not applied, as in the
    [record of `496994bd`](ARC-NUC-496994bd.md#open-items): in
    `arc/agentic/arc.config.json`, add a second entry to
    `workbench.synthesis.routines`, such as a move without a turn. It would keep
    the bars upright. Whether that helps is not measured.
- **The state gives the height of the lower part, not its rows.** No run changes
  the dataset of its own round, so this stays open: would a list of the
  recolored rows, as in [`a5f85a15`](datasets/a5f85a15.md), help the agent more?
- **A bar that does not stand on the bottom edge.** No training pair shows one.
  The rules divide it like any other.
- **Quote-free spellings.** This dataset has one quote, the message of its
  `throw`. Written bare, it throws `class Object` instead of its text. The 138
  datasets hold 124 quotes in all, and none has a bare spelling with the same
  value. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
