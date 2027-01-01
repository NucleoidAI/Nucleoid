# ARC-NUC-a61f2674 -- Longest And Shortest Bar Kept

Progress record for ARC training puzzle `a61f2674`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/a61f2674.json`](../data/training/a61f2674.json) |
| Instruction dataset | [`dataset.a61f2674.json`](../dataset/dataset.a61f2674.json): the puzzle's 2 original training pairs and its test pair, 13 instances, one per bar; one rule decides an object's kind from its box and volume; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None |
| Solver changes | None applied; two are suggested, not applied: refuse a drawing that lacks a color its state names, and let the agent name an object's input cells instead of typing them; see [Open items](#open-items) |
| Solver runs | 11 local runs of `agentic` on 1-Jan-2027 (UTC): the scored run, an exact match, and ten further runs, six of them exact matches |
| Updated | 1-Jan-2027 |

## Puzzle

Each training input is a 9 by 9 grid with four or five gray bars. They are one
cell wide, two to nine cells long, and stand on the bottom row with a gap of one
column between them. No two bars of a grid have the same length. In the output
only the longest bar, now in color 1, and the shortest, now in color 2, are
left.

`/arc-dataset` chose this puzzle by default, among the 275 training puzzles that
were available. Its largest training matrix has the fewest cells, 81. All its
training matrices together have 324, as many as those of several other puzzles,
and its ID comes first.

## Gestalt overview

- **Whole grid.** A bar chart in gray, and in the output only its two extremes.
- **Figures.** Upright bars of different lengths on one base line.
- **Relations.** What matters is where a bar stands in the order of lengths: at
  the top, at the bottom, or in between.
- **Change.** The two extremes stay in place and take a color each. Every bar in
  between vanishes.
- **World model.** One object per bar. The whole chart as one object was tried
  first and falls short, because its box and its volume do not say how long each
  bar is.

## Dataset

The dataset holds the two original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. The
class takes the six standard entries and the color:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, color: int):

$Object.kind is l8001 if [$Object.width, $Object.height].sort() is [1, $Object.volume@first] else unknown

if $Object.kind is not l8001:
    throw 'Object {{$Object.id}} must be one whole bar, one cell thick'

if $Object.kind is l8001:
    $Object.color is 1 if none bar in Object: bar.volume@first > $Object.volume@first else 2 if none bar in Object: bar.volume@first < $Object.volume@first else 0
    $Object.volume is 0 if $Object.color is 0 else $Object.volume@first
```

- **Kind.** `l8001` is a straight bar. The box and the volume decide it, in
  either direction.
- **Validation.** Each object must be one whole bar, because every bar is
  compared with all objects. Two bars described as one could take the longest
  bar's rank.
- **Transformation.** One statement gives a bar color 1 if none is longer, color
  2 if none is shorter, and otherwise color 0. A bar of color 0 loses its
  volume, so it is not drawn.

The [dataset's page](datasets/a61f2674.md) describes it in full. The
[dataset grammar](../arc.ebnf) already fits: all 1,936 programs of the 129
datasets derive from it, and each of its 125 narrowings refuses at least one.

The worker also tried one `if` block each for the longest bar, the shortest and
the others. Those rules gave the same states in only 7 of 42 orders of rules and
objects, against 42 of 42 for the single statement. Of 104 descriptions of the
training inputs with one thing wrong, the rules refuse 41, and 50 still give the
right picture. 13 give a wrong one: 7 leave out the place of a bar that is
drawn, and 6 cut a bar in two.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 1-Jan-2027 08:26 | 0 | 0, an exact match | 171.5s | 23 | 480,598 and 7,486 | $0.0067 |
| `further1` | 1-Jan-2027 08:29 | 0 | 0, an exact match | 398.6s | 47, 9 refused | 1,179,140 and 22,395 | $0.0168 |
| `further2` | 1-Jan-2027 08:37 | 1 | unknown | 471.0s | 73, 29 refused | 2,173,387 and 60,322 | $0.0366 |
| `further3` | 1-Jan-2027 08:32 | 0 | 0, an exact match | 160.9s | 23 | 480,880 and 7,534 | $0.0066 |
| `further4` | 1-Jan-2027 08:41 | 1 | 1 | 115.0s | 20 | 507,368 and 7,354 | $0.0065 |
| `further5` | 1-Jan-2027 08:43 | 1 | 1 | 327.2s | 52, 14 refused | 1,637,307 and 35,175 | $0.0265 |
| `further6` | 1-Jan-2027 08:49 | 0 | 0, an exact match | 140.6s | 19, 1 refused | 500,694 and 9,158 | $0.0073 |
| `further7` | 1-Jan-2027 08:50 | 0 | 0, an exact match | 143.6s | 27, 4 refused | 773,488 and 16,077 | $0.0110 |
| `further8` | 1-Jan-2027 08:53 | 0 | 0, an exact match | 115.9s | 20, 2 refused | 464,825 and 8,228 | $0.0066 |
| `further9` | 1-Jan-2027 08:53 | 0 | 0, an exact match | 142.2s | 17 | 396,373 and 8,803 | $0.0068 |
| `further10` | 1-Jan-2027 08:55 | 1 | 1 | 367.7s | 28, 4 refused | 791,486 and 12,350 | $0.0178 |

Each run was
`bun --no-env-file run agentic a61f2674 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `4a04b70c` (`nucleoid 1.0.0`), and no dataset changed
during them.

`run` is the scored run. The number of further runs was fixed before the first
of them, and three ran at a time, because the machine has no memory for more.
Seven of the eleven are exact matches. In the ten runs that got as far as the
test input's rules, every bar got the right state. The other four ended like
this:

- `further4`, `further5` and `further10` each drew the shortest bar of the test
  input in a wrong color, although its state names color 2. The workbench
  compares colors only with an equal training figure, so these drawings passed.
  Each run differs by 1.
- `further2` gave up after its third turn without a prediction. In each turn it
  kept sending a description that the workbench had refused because of a typed
  matrix, twice of the test input and then of the first training pair.

`further1` and `further5` lost their first turn to such a matrix too.

## Open items

- **A drawing in a wrong color passes.** This ended three further runs.
  - Suggested, not applied, as in the
    [record of `d406998b`](ARC-NUC-d406998b.md#open-items): in
    `arc/agentic/src/workbench/findings.ts`, let `misdrawn` refuse a drawing
    that lacks a color which its state names. It would have refused the three
    drawings.
- **Typing matrices fails again and again.** This ended `further2`.
  - Suggested, not applied, as in the
    [record of `cf98881b`](ARC-NUC-cf98881b.md#open-items): in
    `arc/agentic/src/workbench/tools/modeling.ts`, let `instances` take an
    object's input cells by name, as all cells of its color inside its box, and
    build the matrix in the workbench. Of the 63 calls that the solver refused
    in all runs, 50 were descriptions.
- **Ties.** No training pair shows two longest or two shortest bars. The rules
  give both the same color.
- **Rank or length.** Fixed lengths would fit the training pairs too: 8 cells or
  more for color 1, 3 or fewer for color 2. The rules take the rank, because
  each output keeps exactly one bar of each color.
- **A bar cut in two.** The rules take its parts for two bars. A training output
  shows the mistake, a test input does not.
- **Quote-free spellings.** The one quote of this dataset is the message of its
  `throw`, and its bare spelling is a `SyntaxError`. The 129 datasets hold 116
  quotes in all, and none has a bare spelling with the same value. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
