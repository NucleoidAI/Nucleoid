# ARC-NUC-a87f7484 -- The Figure with a Shape of Its Own

Progress record for ARC training puzzle `a87f7484`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/a87f7484.json`](../data/training/a87f7484.json) |
| Instruction dataset | [`dataset.a87f7484.json`](../dataset/dataset.a87f7484.json): the puzzle's 4 original training pairs and its test pair, 21 figure instances; one rule tells the odd figure from the repeated ones; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the counting quantifiers of [NUC 176](../../docs/nuc-0176.md), the distinct values of [NUC 71](../../docs/nuc-0071.md), the prefix operators `max of` and `min of` of [NUC 75](../../docs/nuc-0075.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated messages of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; four are suggested, not applied: compare lists of places with the cells they stand for, compare the colors of a drawing with what all training drawings of its kind share, compare runs with `instances_first` turned off, and make the time that OpenCode has to reach the workbench a setting |
| Solver runs | 13 local runs of `agentic` on 29-Dec-2026 (UTC): 11 exact matches, the scored run among them, and two that never reached the model |
| Updated | 29-Dec-2026 |

## Puzzle

Each training input is a strip of three to five square panels, across or down.
Every panel is 3 by 3 and holds one figure in a color of its own. All figures of
a strip but one have the same shape. The output is the panel with that odd
figure, unchanged.

`/arc-dataset` chose this puzzle by default, among the 325 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 45.

## Gestalt overview

- **Whole grid.** An input is a row or a column of equal square panels. The
  output is one panel.
- **Figures.** One figure in each panel, in one color, reaching all four edges
  of its panel.
- **Relations.** All figures of a strip but one are alike, cell for cell. Each
  has a color of its own, so color says nothing about which one is odd.
- **Change.** The repeated figures vanish. The odd one keeps its shape and its
  color and fills the output.
- **World model.** One object per figure. The figures are what the eye sees
  first, so nothing finer is needed. The whole strip as one object falls short,
  because the change depends on how its figures compare.

## Dataset

The dataset holds the four original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is one whole figure. It takes the standard entries without `kind`, and
the list of its cells:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, points: list):

$Object.kind is l5747 if exactly 1 figure in Object: figure.points is $Object.points else l4098

if max of [$Object.width, $Object.height] > min of [canvas_width, canvas_height]:
    throw 'Figure {{$Object.id}} must fit in one panel of the strip'

if $Object.points.length is not $Object.volume@first:
    throw 'Figure {{$Object.id}} must have one point per input cell'

if Object.distinct(figure => figure.points).length > 2:
    throw 'Figure {{$Object.id}} must belong to a strip in which all figures but one are alike'

$Object.x is 0 if $Object.kind is l5747 else $Object.x@first
$Object.y is 0 if $Object.kind is l5747 else $Object.y@first
$Object.volume is $Object.volume@first if $Object.kind is l5747 else 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Points.** `points` lists a figure's cells by their place in its own box. So
  two figures of the same shape have equal lists, wherever they lie.
- **Kind.** The statement counts the figures with this figure's list, itself
  included. If there is only one, it is the odd one, `l5747`. The puzzle
  [`88a62173`](ARC-NUC-88a62173.md) also asks for an odd figure, and its rules
  compare volume and orientation. That is not enough here, because three of the
  eight training shapes have four cells and point nowhere.
- **One panel.** The shorter side of a strip is the side of one panel. A longer
  object spans two of them, and the rules refuse it.
- **One point per cell.** The solver measures an object's volume but cannot
  measure this list, so a rule does.
- **Two shapes at most.** With a third shape, a second figure would count as odd
  and be drawn over the first.
- **Move.** Three conditional values take the odd figure to the origin and leave
  the others no cell. With `if` cases, one figure of the fourth pair ends in the
  wrong place: it counts as odd until its first double is added, and an `if`
  keeps that effect.
- **Quotes.** The messages of the three rules that throw are the only ones.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the training pairs leave open

The pairs do not settle what makes a figure the odd one. Four other readings fit
every training pair too: it has the most cells, or its number of cells, its
number of connected pieces, or its symmetry is unlike that of the others.

The dataset compares shapes, because that leaves the least to chance. Take
shapes drawn evenly from the 322 that reach all four edges of a panel:

- If the shape decides, the odd figure still has the most cells in all four
  pairs once in 44 times.
- If the most cells decide, the other figures are all alike in all four pairs
  less than once in 10^18 times.

The caller computed both numbers anew from the training pairs. The worker also
invented 400 strips with one odd shape each. The rules are right on all of them,
the number of cells on 311, and the most cells on 146.

### What the worker compared

| Formulation | Why not taken |
| --- | --- |
| Whole figures, compared by their lists of points | taken |
| Compared by volume and orientation, as in `88a62173` | three training shapes agree in both |
| The figure with the most cells | leaves to chance that all others are alike |
| `if` cases for the move | one figure of the fourth pair ends in the wrong place |
| A rule that asks for exactly one odd figure, as in `88a62173` | refuses the third pair in 24 of the 120 orders of its figures |

### What the rules refuse

The worker ran the rules on 1,463 descriptions of the training figures, each
with one thing wrong. They refuse 787. Another 662 still give the right output,
12 draw nothing, and 2 draw a wrong picture. The solver notices ten of these
last 14 by itself, because it measures the cells. The other four describe the
odd figure twice.

The worker also divided the training grids in 541 ways. The rules refuse 533.
The four divisions into whole figures are right, and the four into single cells
draw nothing. Without the three rules that throw, 517 divisions would give a
wrong picture.

### Checks

The caller sent the first version back for one rule, the one that asks for one
point per cell. The worker had measured it on the training pairs but overlooked
the result. That study was complete before the worker read the test pair, but
the rule itself was added afterwards. It changes no state. All other rules were
fixed before the test pair was read.

The [dataset grammar](../arc.ebnf) already covers this dataset, so it stays as
it was. A throwaway recognizer derives all 1,144 programs of the 80 datasets
from it, and at least one of them needs each alternative, optional part, and
repetition of its syntax rules.

The caller ran the worker's checks and its own on the final file. The training
pairs are the puzzle's, and every pair's masks merge to its input and to its
output. All 21 input states and all 21 output states come out again, and so do
the stored input and output states of all 80 datasets, 839 of 839 each. The
rules give the same states in all 174 orders of the training figures. A second
script read the four training pairs anew and came to the same transformation. No
hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 76th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `ba26e723`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 29-Dec-2026 15:45 | 0 | 0, an exact match | 160.6s | 36, 10 refused | 797,844 and 13,924 | $0.0158 |
| `further1` | 29-Dec-2026 15:48 | 1 | unknown | 120.3s | 0 | 0 and 0 | $0.0000 |
| `further2` | 29-Dec-2026 15:48 | 1 | unknown | 118.6s | 0 | 0 and 0 | $0.0000 |
| `further3` | 29-Dec-2026 15:50 | 0 | 0, an exact match | 145.5s | 22, 2 refused | 573,294 and 6,566 | $0.0094 |
| `further4` | 29-Dec-2026 15:50 | 0 | 0, an exact match | 151.0s | 30, 2 refused | 594,212 and 6,991 | $0.0122 |
| `further5` | 29-Dec-2026 16:06 | 0 | 0, an exact match | 80.7s | 17 | 329,182 and 6,079 | $0.0074 |
| `further6` | 29-Dec-2026 16:05 | 0 | 0, an exact match | 112.3s | 18 | 360,701 and 5,703 | $0.0096 |
| `further7` | 29-Dec-2026 16:09 | 0 | 0, an exact match | 96.9s | 26 | 384,852 and 6,256 | $0.0100 |
| `further8` | 29-Dec-2026 16:11 | 0 | 0, an exact match | 73.3s | 19 | 433,489 and 5,920 | $0.0082 |
| `further9` | 29-Dec-2026 16:12 | 0 | 0, an exact match | 73.7s | 18 | 356,659 and 5,854 | $0.0121 |
| `further10` | 29-Dec-2026 16:13 | 0 | 0, an exact match | 94.4s | 19 | 364,291 and 5,869 | $0.0126 |
| `further11` | 29-Dec-2026 16:19 | 0 | 0, an exact match | 94.4s | 26 | 407,831 and 6,259 | $0.0103 |
| `further12` | 29-Dec-2026 16:24 | 0 | 0, an exact match | 96.5s | 20 | 393,885 and 5,967 | $0.0133 |

Each run was
`bun --no-env-file run agentic a87f7484 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `3264009b` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run, and it is an exact match. The number of further runs
was fixed before the first of them: ten, two at a time. `further1` and
`further2` never reached the model. The machine was short of processor time, and
OpenCode missed the 30 seconds that it has to reach the workbench. They cost
nothing. `further11` and `further12` stand in for them. All ten further runs
that reached the model are exact matches too.

**Further runs mostly repeat the scored one.** The solver samples at temperature
0 with a fixed seed, so these are not ten independent trials.

**The scored run took a detour.** It had read this dataset first, but it told
the figures apart by an odd or even number of cells. That fails in two training
pairs. Its second set of rules asked for exactly one figure with the same list,
in an `if`. That kept a repeated figure in every pair, because an `if` keeps its
effect. The dataset uses conditional values for this very reason. A third set of
rules took the cells of these figures away again. `further6` wrote the relation
with an `if` and an `else`. The other nine runs took over the dataset's rules
unchanged, apart from the names.

**The test input held no difficulty.** In all eleven runs every state follows
the rules, and every drawing is true to its state.

**The practice copies were often described wrongly.** A practice copy is a
training figure that is moved and turned, so no example describes it. In
`further3` one list had a point too few, and in `further4` two lists had one too
many. The rule on the number of points refused them, and the next pair went
right. In the other nine runs, two or all three copies of the pair that passed
have a wrong list of the right length. The solver did not notice. The drawing
was right all the same, because the odd figure still had a list of its own.

## Open items

- **Wrong lists of places go unnoticed.** The solver measures the numbers in a
  description but not its lists. The runs of [`99b1bc43`](ARC-NUC-99b1bc43.md),
  [`ce4f8723`](ARC-NUC-ce4f8723.md), and this puzzle use such lists, 29 runs in
  all. The lists of all 109 test objects are right, but the datasets that the
  agent reads already hold them. No example describes a practice copy, and 49 of
  the 95 kept in the logs have a wrong list.
  - Suggested, not applied, as in the record of `99b1bc43`: in
    `arc/agentic/src/workbench/findings.ts`, let `misdescribed` compare a list
    of `[column, row]` places with the object's cells, wherever the two agree
    for every training object. With each training pair held out, this applies to
    43 lists of four datasets and raises no false alarm. It notices all 152
    lists in which one place was moved.
  - As the solver stands, a refused description skips its practice pair. The
    agent would have to be allowed to correct the list. Whether that helps it is
    not measured.
- **A drawing with wrong colors can pass.** The solver compares the colors of a
  drawing in only 7 of the 45 datasets whose rules select the kind.
  - Suggested, not applied: in the same file, let `misdrawn` compare the colors
    with what all training drawings of the kind share. The cells keep their own
    colors, or take one that the state names, or take it only in the columns,
    rows, or places that the state lists. With each training pair held out, this
    covers 473 of 490 drawings in 72 datasets without a false alarm. In the runs
    of this loop so far, 35 wrong practice drawings are known to have passed. It
    refuses 20 of them, and no right one.
  - This one check can replace the color checks that the records of
    [`99fa7670`](ARC-NUC-99fa7670.md), [`239be575`](ARC-NUC-239be575.md),
    [`d406998b`](ARC-NUC-d406998b.md), and [`ba26e723`](ARC-NUC-ba26e723.md)
    suggest.
  - The worker suggested a smaller change, to ignore `kind` when the two states
    of an object are compared. Colors are then compared in 18 of the 45
    datasets, but no further drawing of the 154 runs so far would be refused.
- **The loop refuses new rules while tries are left.** That made up all ten
  refused calls of the scored run, and both refused sets of rules were accepted
  later, unchanged. In the 154 runs so far, 21 sets of rules were refused this
  way. 17 of them came back unchanged, and only once did a changed description
  make the pair pass instead.
  - Suggested, not applied, as in the record of `ce4f8723`: compare runs with
    the present setting and with `"instances_first": false` in
    `arc/agentic/arc.config.json`.
- **OpenCode has 30 seconds to reach the workbench.** Two runs missed that here
  and one at [`6430c8c4`](ARC-NUC-6430c8c4.md).
  - Suggested, not applied, as in that record: in
    `arc/agentic/src/conductor/opencode-worker.ts`, let the conductor's options
    set `connectLimit`.
- **Another dataset needs a repair.** In
  [`dataset.017c7c7b.json`](../dataset/dataset.017c7c7b.json) the rules leave
  `volume` as it was, although the pattern grows. In the first pair the state
  says 9, and the output has 13 cells. All four pairs have this error, and no
  other dataset has it. The solver's own check refuses the right drawing because
  of it. This round did not change that dataset.
- **What makes a figure odd** stays open for strips in which the five readings
  differ.
- **Quote-free spellings.** The three messages are this dataset's only quotes.
  The 80 datasets hold 79 in all, and none has an accepted bare spelling. The
  Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
