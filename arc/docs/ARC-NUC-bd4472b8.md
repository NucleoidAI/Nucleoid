# ARC-NUC-bd4472b8 -- Stripes in the Colors of the Top Row

Progress record for ARC training puzzle `bd4472b8`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/bd4472b8.json`](../data/training/bd4472b8.json) |
| Instruction dataset | [`dataset.bd4472b8.json`](../dataset/dataset.bd4472b8.json): the puzzle's 3 original training pairs and its test pair, 8 instances, two per pair; one rule decides each object's kind from its size and its place; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the integer range of [NUC 148](../../docs/nuc-0148.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), and the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md); this dataset holds no quote, and the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the others, so no quote-free NUC was started |
| Solver changes | None applied; three are suggested, not applied: pass a practice pair only when a copy was drawn, check the kind that the rules give a test object, and stop an agent that reads one example after another |
| Solver runs | 11 local runs of `agentic` on 28-Dec-2026 (UTC), the scored run among them, all exact matches |
| Updated | 28-Dec-2026 |

## Puzzle

Every training input shows a row of different colors at the top of the grid, a
gray line below it, and empty rows down to the end. Both rows stay. Every empty
row becomes a stripe of one color, as wide as the grid. From top to bottom the
stripes take the colors of the top row from left to right, starting over until
the grid ends. The grids have 8 by 3, 10 by 4, and 6 by 2 cells, rows by
columns.

`/arc-dataset` chose this puzzle by default, among the 332 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 40, and it has the fewest cells in total
among the available puzzles with that count, 152.

## Gestalt overview

- **Whole grid.** Each input is a tall, mostly empty grid with a colorful row on
  top, underlined in gray. In the output the empty part is full of horizontal
  stripes.
- **Figures.** The row of different colors, the gray line, and the empty field.
- **Relations.** The row has one color per column of the grid. The line spans
  the grid and parts the row from the field.
- **Change.** Both rows stay. The colors of the row, read from left to right,
  become the stripes of the field, read from top to bottom, over and over. Of
  4,800 ways to repeat the colors, only this one gives all three training
  outputs.
- **World model.** Two objects, the two whole rows, and nothing finer is needed.
  Both rows as one object fall short. Every column of it holds two colors, so
  its state cannot say which of them a stripe takes.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is one of the two rows. It takes the standard entries without `kind`, and
nothing else:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is unknown if $Object.height@first is not 1 or $Object.volume@first is not canvas_width else l9100 if $Object.y is 0 else l3058

if $Object.kind is l9100:
    $Object.source_columns is (0..<canvas_height - 1 - Object.max(row => row.y)).map(stripe => stripe % $Object.width)
    $Object.height is canvas_height
    $Object.orientation is 0
    $Object.volume is $Object.width * (1 + $Object.source_columns.length)

if $Object.kind is unknown:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kinds.** An object is `unknown` unless it is one whole row. The whole row at
  the top edge is `l9100`, which grows into a striped figure. Any other is
  `l3058`, a horizontal line across the grid, as in
  [`6430c8c4`](ARC-NUC-6430c8c4.md).
- **Stripes.** `source_columns` gives each row below the lowest object the
  column of the top row whose color its stripe takes, such as
  `[0, 1, 2, 0, 1, 2]` in the first training pair. So no object lists its
  colors.
- **Volume.** The top row and its stripes, without the row of the line. This
  statement has to follow the one that counts the stripes.
- **The line.** No rule changes it.
- **No validation rule.** The pieces of a cut line leave the top row its right
  state, so a rule that refused them would only restate their kind.
- **No quote.** The kinds are bare words, the class has no default, and nothing
  throws a message.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the training pairs leave open

In all three pairs the field has room for exactly two rounds of the colors. The
stripes could therefore run to the end of the grid or stop after two rounds. The
rules take the end of the grid, because no object shows the number two. The
pairs also allow three starting points: below the lowest object, below the line,
or in the third row. The rules take the lowest object, a relation between the
objects that needs no fixed number. The test pair, read after the rules were
fixed, separates none of these.

### What the worker compared

All of these formulations give the three training outputs:

| Formulation | Why not taken |
| --- | --- |
| Two rows, the field starts below the lowest object | taken |
| The line found by its kind | finds `null` when the line is cut or missing, and would need a check with a quoted message |
| `canvas_height - 2` stripes | a number that no relation explains |
| `canvas_height - Object.length` stripes | counts objects instead of rows |
| Whole rounds of the colors | assumes that the field holds whole rounds |
| Two rounds of the colors | a number that no object shows |
| The top row lists its colors | a list that the solver cannot measure, a check for its length, and a quoted message |
| The cells of the top row as single points | finer than needed, with twice the objects |
| Both rows as one object | its state fits two different drawings |

### What the rules refuse

The rules refuse nothing on purpose. The worker ran them on wrong descriptions
of the training grids:

| Descriptions | Number | Error raised | Output right | Nothing drawn | Output wrong |
| --- | --- | --- | --- | --- | --- |
| One thing wrong with a row | 376 | 0 | 93 | 0 | 283 |
| The grid divided in another way | 4,355 | 0 | 0 | 4,317 | 38 |

The worker also sent the 376 through the solver's workbench offline, as an
unseen input. It refuses 304, lets 66 pass that are drawn right, and lets 6 pass
that are not. Those 6 leave out the width or the volume of the top row. Of the
other divisions the worker tried 78 there, and none was noticed.

### Checks

The dataset uses no form that the [dataset grammar](../arc.ebnf) lacked, so the
grammar stays as it was. A throwaway recognizer derives all 1,028 programs of
the 73 datasets from it, and at least one of them needs each alternative,
optional part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, and every
pair's masks merge to its input and to its output without overlap. All 8 input
states and all 8 output states come out again, and so do the stored input and
output states of all 73 datasets, 753 of 753 each. A second script read the
three training pairs anew and came to the same transformation. No hint was
given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 69th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `99fa7670`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 28-Dec-2026 22:55 | 0 | 0, an exact match | 105.4s | 20 | 304,660 and 3,098 | $0.0043 |
| `further1` | 28-Dec-2026 22:56 | 0 | 0, an exact match | 104.7s | 18 | 247,479 and 3,172 | $0.0046 |
| `further2` | 28-Dec-2026 22:56 | 0 | 0, an exact match | 113.0s | 18 | 229,181 and 3,018 | $0.0045 |
| `further3` | 28-Dec-2026 22:58 | 0 | 0, an exact match | 123.8s | 25, 4 refused | 329,460 and 5,301 | $0.0048 |
| `further4` | 28-Dec-2026 22:58 | 0 | 0, an exact match | 108.7s | 18 | 251,729 and 3,018 | $0.0036 |
| `further5` | 28-Dec-2026 23:00 | 0 | 0, an exact match | 101.6s | 24 | 316,012 and 3,419 | $0.0049 |
| `further6` | 28-Dec-2026 23:00 | 0 | 0, an exact match | 155.0s | 50, 4 refused | 3,091,156 and 7,190 | $0.0196 |
| `further7` | 28-Dec-2026 23:02 | 0 | 0, an exact match | 100.8s | 20 | 252,046 and 3,061 | $0.0046 |
| `further8` | 28-Dec-2026 23:03 | 0 | 0, an exact match | 103.3s | 20 | 299,692 and 3,271 | $0.0047 |
| `further9` | 28-Dec-2026 23:04 | 0 | 0, an exact match | 107.8s | 21 | 311,751 and 3,318 | $0.0041 |
| `further10` | 28-Dec-2026 23:05 | 0 | 0, an exact match | 92.8s | 18 | 239,837 and 3,019 | $0.0046 |

Each run was
`bun --no-env-file run agentic bd4472b8 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `42ac5df9` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

In every run the agent read this dataset first. Nine runs took over its rules
unchanged, apart from the names of the kinds, which the solver renames in its
examples. `further7` gave the line and every other object one common kind.
`further3` wrote shorter rules of its own. They name only the box and the volume
of the striped figure and leave the colors to the drawing. The training pairs
corrected the volume once. All 22 drawings of test objects were right at the
first try. The workbench refused 8 of 252 calls.

`further6` read 27 different datasets, 22 of them in the order of the list,
until it asked for one that does not exist. It then solved the puzzle in the
usual way.

## Open items

- **The practice pairs show nothing here.** The solver turns each object about
  its own box. Both rows become columns, neither spans the grid, and the rules
  call them `unknown`. Nothing is drawn, and the pair passes. In `further3` and
  `further7`, whose rules know no `unknown`, the agent drew both as lines. So no
  run practiced the stripes. In the 78 runs of this command so far, a practice
  pair passed without any drawing in 20, here and with
  [`6430c8c4`](ARC-NUC-6430c8c4.md).
  - Suggested, not applied: in `outcome` of
    `arc/agentic/src/workbench/progress.ts`, let a synthesized pair pass only
    when at least one of its copies was drawn. When no pair can pass, the test
    input opens all the same, so this would stop no run. The effect on the
    results is not measured.
- **An agent can read one example after another.** `further6` is the only one of
  the 78 runs that read more than six different datasets. Its largest prompt
  held 114,869 tokens, and it cost about four times as much as the others.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/study.ts`,
    refuse further examples that the search does not call related once the agent
    has read a set number of them.
- **Nothing checks the kind that the rules give a test object.** This lets the
  78 other divisions above pass.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, let
    `unseen` compare the kind in the output state with the kinds that the
    training objects end with, as the record of
    [`ce4f8723`](ARC-NUC-ce4f8723.md) proposes. It would catch all 78.
- **Rounds of the colors.** Whether a field that ends within a round is filled
  to its end stays open, as said above.
- **Quote-free spellings.** This dataset holds no quote. The 73 datasets hold 75
  in all, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
