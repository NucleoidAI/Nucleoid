# ARC-NUC-ce4f8723 -- One Figure Laid Over the Other

Progress record for ARC training puzzle `ce4f8723`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/ce4f8723.json`](../data/training/ce4f8723.json) |
| Instruction dataset | [`dataset.ce4f8723.json`](../dataset/dataset.ce4f8723.json): the puzzle's 4 original training pairs and its test pair, 15 instances, three per pair; one rule decides each object's kind from its place and its height; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the integer range of [NUC 148](../../docs/nuc-0148.md), the membership test of [NUC 97](../../docs/nuc-0097.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the comparison `is` of [NUC 86](../../docs/nuc-0086.md), and the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; four are suggested, not applied: refuse an object whose name the rules use as a word, check the kind that the rules give a test object, let the agent change wrong rules sooner, and have it test the relation of a dataset before it takes over the rules |
| Solver runs | 11 local runs of `agentic` on 28-Dec-2026 (UTC), the scored run among them, all exact matches |
| Updated | 28-Dec-2026 |

## Puzzle

Every training input shows two panels of 4 rows and 4 columns, one above and one
below a wall, with a figure of one color in each. The output is one panel. It is
filled, in another color, wherever at least one of the two figures covers its
panel. The grids are laid out like those of [`99b1bc43`](ARC-NUC-99b1bc43.md)
and [`6430c8c4`](ARC-NUC-6430c8c4.md), and the change is that of
[`dae9d2b5`](../README.md#instruction-datasets), whose panels stand side by side
without a wall.

`/arc-dataset` chose this puzzle by default, among the 335 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 36, and it has the fewest cells in total
among the available puzzles with that count, 208.

## Gestalt overview

- **Whole grid.** Each input shows two equal panels, one above the other, with a
  wall between them. Each output shows a single panel in one color.
- **Figures.** One figure in each panel, with all its cells whether they touch
  or not, and the wall.
- **Relations.** The two panels have one size, so every place in one has a
  counterpart in the other, five rows away. The wall only separates them.
- **Change.** The lower panel slides up over the upper one, and the two figures
  melt into one, in another color. The wall vanishes. There are 1,024 ways to
  turn or mirror each panel and to choose which cells to fill by the figures
  that cover them. Only this one gives all four training outputs. One other
  gives three.
- **World model.** Three objects, the two figures and the wall. The big picture
  was enough, so nothing finer is needed. Whole masks laid over each other show
  every cell that either figure covers, and that is the whole change. The
  outputs of `99b1bc43` and `6430c8c4` ask for other relations, so the figures
  there also list cells.

## Dataset

The dataset holds the four original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is one of the two figures, with all its cells, or the wall. It takes the
standard entries without `kind`, and nothing else:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l9100 if (canvas_height - 1) / 2 not in $Object.y@first..<$Object.y@first + $Object.height else l3058 if $Object.height is 1 else unknown

if $Object.kind is l9100:
    $Object.y is $Object.y@first % ((canvas_height + 1) / 2)
    $Object.fill_color is 3
else:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kinds.** The rule is that of [`99b1bc43`](ARC-NUC-99b1bc43.md), since the
  grids are laid out alike. An object clear of the grid's middle row is a
  figure, `l9100`, a single shape. One that lies in that row alone is the wall,
  `l3058`, a horizontal line. One that reaches across it is `unknown`.
- **Transformation.** Every figure counts its rows from the top of its own
  panel. The upper one stays, and the lower one moves up by a panel and the
  wall, without a condition that says which is which. Both take the output's
  color. The wall gives up its cells.
- **What each figure draws.** All of its own cells. Where both figures lie, both
  draw the cell in the same color, so the order does not matter. The two share
  2 to 6 cells per pair.
- **No validation rule.** An object that reaches across the wall is `unknown`
  and is not drawn. A rule that refused it would only restate its kind, and on a
  grid of 11 rows it would refuse the wall's own practice copy.
- **No quote.** The kinds are bare words, the class has no default, and nothing
  throws a message.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the worker compared

All of these formulations give the four training outputs:

| Formulation | Why not taken |
| --- | --- |
| Both figures slide and merge, the kind by place | taken |
| Only the figure below the wall moves, in a case of its own, as in `dae9d2b5` | says with a condition what the remainder says for both at once |
| The slide counted from the wall object | reads another object for a number that the canvas gives |
| The kind by the wall's box alone | takes a figure that fills one row for the wall, and a cell of the wall for a figure |
| The kind by the wall's row alone | takes any other object for a figure, both figures joined included |
| Each figure lists its cells, as in `99b1bc43` | the list adds nothing that the masks do not show |
| The whole grid as one object | names neither figure |
| Single cells as objects | 20 to 23 objects per pair, which nothing in the training pairs calls for |

The two rules by the wall's box and by its row are shorter. On the divisions of
the grids below they give 475 and 272 wrong outputs, and the rules taken 134.

### What the rules refuse

The rules refuse nothing on purpose. The worker ran them on wrong descriptions
of the training grids. In the first row one thing is wrong with a grid's
description, every one there is of 24 sorts. In the others each grid is divided
into objects in another way, each object described by its own cells:

| Descriptions | Number | Error raised | Output right | Nothing drawn | Output wrong |
| --- | --- | --- | --- | --- | --- |
| One thing wrong | 809 | 12 | 595 | 4 | 198 |
| Divisions, no object across the wall | 276 | 0 | 276 | 0 | 0 |
| Divisions, an object across the wall | 272 | 0 | 0 | 138 | 134 |

A figure may be cut in any way, because merged masks do not depend on it. The 12
errors come from a left-out `y`. Of the 198 wrong outputs, the solver's
measuring refuses 166, and on a training pair the checks of its workbench notice
24 more. The last 8 leave out the `x` of a figure, which the workbench refuses
on the test input.

### Checks

The dataset uses no form that the [dataset grammar](../arc.ebnf) lacked, so the
grammar stays as it was. A throwaway recognizer derives all 995 programs of the
70 datasets from it, and at least one of them needs each alternative, optional
part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input masks merge to its input without overlap, and its output masks
merge to its output and agree on every cell they share. All 15 input states and
all 15 output states come out again, and so do the stored input and output
states of all 70 datasets, 730 of 730 each. A second script read the four
training pairs anew: in each, the output is what either figure covers, and each
figure draws all of its own cells in the output's panel. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 66th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `99b1bc43`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 28-Dec-2026 20:15 | 0 | 0, an exact match | 196.4s | 51, 20 refused | 1,455,049 and 20,086 | $0.0240 |
| `further1` | 28-Dec-2026 20:18 | 0 | 0, an exact match | 310.3s | 71, 19 refused | 2,202,981 and 28,295 | $0.0280 |
| `further2` | 28-Dec-2026 20:18 | 0 | 0, an exact match | 164.6s | 41, 13 refused | 1,204,804 and 11,478 | $0.0169 |
| `further3` | 28-Dec-2026 20:21 | 0 | 0, an exact match | 201.0s | 35, 6 refused | 984,042 and 15,160 | $0.0119 |
| `further4` | 28-Dec-2026 20:23 | 0 | 0, an exact match | 164.3s | 35, 10 refused | 821,711 and 12,785 | $0.0130 |
| `further5` | 28-Dec-2026 20:24 | 0 | 0, an exact match | 101.1s | 23 | 426,413 and 5,171 | $0.0073 |
| `further6` | 28-Dec-2026 20:26 | 0 | 0, an exact match | 197.6s | 34, 10 refused | 704,298 and 12,878 | $0.0126 |
| `further7` | 28-Dec-2026 20:26 | 0 | 0, an exact match | 151.5s | 37, 10 refused | 822,955 and 12,624 | $0.0168 |
| `further8` | 28-Dec-2026 20:29 | 0 | 0, an exact match | 234.2s | 60, 21 refused | 1,301,636 and 19,428 | $0.0219 |
| `further9` | 28-Dec-2026 20:29 | 0 | 0, an exact match | 151.0s | 28, 1 refused | 632,928 and 16,002 | $0.0126 |
| `further10` | 28-Dec-2026 20:32 | 0 | 0, an exact match | 100.2s | 35, 4 refused | 340,795 and 7,249 | $0.0080 |

Each run was
`bun --no-env-file run agentic ce4f8723 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `10644a93` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

All runs matched, but most took a detour:

- **The wrong relation first.** In every run the agent read this dataset first.
  In `run`, `further1`, `further2`, `further4`, `further6` and `further7` it
  nevertheless began with the rules of `99b1bc43`, which it had read last, and
  kept only the cells that one figure covers. The training pairs contradicted
  that, and all six turned to whole figures. `further3` took over the lists of
  points from there, but not the relation.
- **An object named like a kind.** In `further1` and `further8` the agent called
  a kind `wall`, and an object as well. A bare word reads as its own text only
  while nothing has that name, so the rules made the object its own kind.
  Nucleoid could not write such a state:
  `TypeError: Converting circular structure to JSON`. In the two
  runs the agent sent failed declarations again 21 times, until the workbench
  let it start over.
- **This dataset's rules.** `further8` and `further9` began with them under
  other names for the kinds, and `further5` with a variant that sets `y` to 0.
  Only `further10` kept them to the end. In eight runs the last rules list
  points that the change does not need.

The scored run did not end cleanly. For training pairs 3 and 4 the agent drew
the whole output as the upper figure's own cells, ran out of tries there, and
submitted over the two open checks. Its prediction was right all the same.

The workbench validated 20 drawings of practice copies in these runs, and all of
them are right.

## Open items

- **An object can have the name of a kind.** The rules then store the object in
  place of the word. On the runtime, this dataset's rules with the kinds renamed
  to `panel` and `wall` fail as soon as an object is called `wall`, and give the
  right states when it is called `w1`. The kinds of the datasets, such as
  `l3058`, cannot clash like this. It happened in two of the 45 runs of this
  puzzle and the three before it, and both lost a turn.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `define` and `instances` refuse an object whose name the rules use as a
    word, and name the clash in the refusal. The records of
    [`3618c87e`](ARC-NUC-3618c87e.md) and [`8e5a5113`](ARC-NUC-8e5a5113.md)
    suggest the same for a kind and an object that a rule binds.
- **A look-alike dataset leads the agent astray at first.** `6430c8c4`,
  `99b1bc43` and this puzzle have the same layout and the same output color, and
  differ only in which cells they fill. Six of the eleven runs began with the
  relation of `99b1bc43`. In the runs of `67e8384a`, `6430c8c4` and `99b1bc43`,
  every run that reached the model began with its own dataset, whatever it read
  last. A puzzle without a dataset of its own would have only look-alikes to go
  by.
  - Suggested, not applied: in `arc/agentic/agent/agents/solver.md` and
    `solver-without-loop.md`, tell the agent to test the relation of a dataset
    on one training pair before it takes over the rules. The effect is not
    measured.
- **Wrong rules take many refused calls to change.** By the loop's order, a
  failed pair first takes up to three other sets of instances, and only then may
  the declaration change. In these runs `define` was refused 14 times because
  tries were left, and the agent sent failed instances again 51 times. In
  44 of these sets the objects drew whole figures, as they should.
  Together that is 65 of the 114 refused calls, among 450 calls in all.
  - Suggested, not applied: compare runs with the present setting and with
    `"instances_first": false` in `arc/agentic/arc.config.json`, which lets the
    agent change the declaration while tries are left.
- **Nothing checks the kind that the rules give a test object.** `unseen_kind`
  reads the kind of an input state, and the 35 datasets whose rules select the
  kind have none there. Offline, a training pair stood in for the test input
  with a wrong description: both figures as one object, a figure joined with the
  wall, or a figure without its height. The object ended without a usable kind
  and was not drawn. No check opened, and the wrong output was accepted.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, let
    `unseen` compare the kind in the output state with the kinds that the
    training objects end with, a missing kind and `unknown` included. This would
    raise no false alarm in those 35 datasets: none of the 94 objects in their
    puzzles' test pairs ends with a kind that no training object ends with. The
    record of [`27a28665`](ARC-NUC-27a28665.md) suggests reading the kind from
    the executed state as well.
- **Practice copies lose the lower figure.** The copies of all four training
  pairs stand on ten rows, which have no middle one. The lower figure then lands
  between two rows and is left out, as in [`99b1bc43`](ARC-NUC-99b1bc43.md). The
  other two objects pass, and one is enough.
- **Quote-free spellings.** This dataset holds no quote. The 70 datasets hold 75
  in all, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
