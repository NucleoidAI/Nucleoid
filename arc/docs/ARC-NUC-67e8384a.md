# ARC-NUC-67e8384a -- Mirror the Full Grid Right and Down

Progress record for ARC training puzzle `67e8384a`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/67e8384a.json`](../data/training/67e8384a.json) |
| Instruction dataset | [`dataset.67e8384a.json`](../dataset/dataset.67e8384a.json): the puzzle's 4 original training pairs and its test pair, 5 instances, one per pair; one rule decides the picture's kind from its place and its box; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the item words of [NUC 95](../../docs/nuc-0095.md), the comparison `is` of [NUC 86](../../docs/nuc-0086.md), and the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md); this dataset holds no quote, and the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the others, so no quote-free NUC was started |
| Solver changes | None applied; two are suggested, not applied: hold a drawing to the mirror images that all training drawings show, and refuse an implementation that leaves out a constructor argument |
| Solver runs | 11 local runs of `agentic` on 28-Dec-2026 (UTC), all exact matches, the scored run among them |
| Updated | 28-Dec-2026 |

## Puzzle

Every training input is a grid of 3 rows and 3 columns in which every cell is
colored, in three or four colors. The output is twice as wide and twice as high.
It shows the input grid four times: as it is in the top left, and in every other
quarter as the mirror image of its neighbors over the edge between them. This is
the transformation of [`62c24649`](ARC-NUC-62c24649.md), whose pictures leave
some cells of their grids blank.

`/arc-dataset` chose this puzzle by default, among the 338 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 36. Of the available puzzles with that
count, this one has the fewest cells in total, 180.

## Gestalt overview

- **Whole grid.** Each input shows one small picture that covers its whole grid.
  Each output shows a picture of twice the width and height that looks the same
  in a left-right and in an up-down mirror.
- **Figures.** One picture per input, with all 9 cells of its grid.
- **Relations.** Copies that stand side by side mirror each other from left to
  right, and copies that stand one above the other from top to bottom. The
  original is the top left one.
- **Change.** The grid is mirrored over its right edge, and the two then over
  their bottom edge. Of the 4,096 ways to fill the four quarters with a turned
  or mirrored image of the grid, only this one gives the output, in each of the
  four training pairs by itself.
- **World model.** One object per grid, the whole picture with all its colors.
  It is mirrored as one, so nothing finer is needed.

## Dataset

The dataset holds the four original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is the whole picture, every cell of its grid in all its colors. It takes
the standard entries without `kind`:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l9100 if canvas_width >= $Object.x + $Object.width@first and canvas_height >= $Object.y + $Object.height@first else unknown

if $Object.kind is l9100:
    $Object.mirror_directions is [right, down]
    $Object.width is 2 * (canvas_width - $Object.x)
    $Object.height is 2 * (canvas_height - $Object.y)
    $Object.volume is 4 * $Object.volume@first
else:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object. The class and the rules are those of `62c24649`, word
for word, because the transformation is the same. The worker chose them again
from this puzzle's own training pairs.

- **Kinds.** An object that ends on its canvas is `l9100`, a single shape, and
  any other object is `unknown`.
- **Why the place decides.** An object that ends on its canvas lies on one side
  of both mirror lines, so its copies share no cell. Every training picture here
  also fills its grid, but the mirror images do not need that. A rule that asked
  for it would leave the solver's practice copies undrawn, because the solver
  moves each one a cell right and down on a grid that grows with it.
- **Transformation.** The output state is that of the figure which the four
  copies form. `mirror_directions` names the sides on which mirror images join
  the original. Without it, mirrored, repeated, and turned copies would have the
  same state. The original stays in the top left, so its place needs no rule.
- **What was left out.** A rule for the orientation, because every picture has
  orientation 0 already. The factor 4 stays a number: `2 **` the count of
  directions gives the same states here but does not hold in general, since
  `8d5021e8` has three directions and six copies.
- **Validation.** There is no such rule, because an object that is measured
  correctly breaks no assumption of the others.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the worker compared

All of these rule sets give the four training outputs when an object is the
whole picture. They differ when it is only a part. The first number counts the
511 possible parts of a 3 by 3 grid, with the grid's edges as the mirror lines.
The second counts all ways to divide the four training pictures into objects.

| Rules | Parts right, of 511 | Divisions right, of 84,588 | The solver's practice copy |
| --- | --- | --- | --- |
| As they are | 511 | 84,588 | right |
| Mirror lines on the object's own edges | 400 | 1,228 | right |
| Kind asks for a filled box | 36 | 1,288 | right |
| Kind asks for a filled grid | 1 | 4 | not drawn |
| Kind asks for the grid's width and height | 322 | 368 | not drawn |
| Kind asks to reach the right and the bottom edge | 400 | 1,228 | right |

### What the rules refuse

No rule of this dataset throws an error. The worker ran the rules on wrong
descriptions of the four pictures, and on every division of a picture into
objects that are described by their own cells.

| Descriptions | Number | Output right | Nothing drawn | Output wrong |
| --- | --- | --- | --- | --- |
| One thing wrong | 148 | 60 | 40 | 48 |
| Every division of the four pictures | 84,588 | 84,588 | 0 | 0 |

A division does no harm, because the rules mirror every part over the same
edges. The 48 wrong outputs have only a wrong volume, or none, which changes no
drawing. The solver's workbench refuses 44 of them by measuring the picture. The
other 4 leave out the volume.

### Checks

The [dataset grammar](../arc.ebnf) already has every form of this dataset, so it
stays as it is. A throwaway recognizer derives all 939 programs of the 67
datasets from it, and at least one of them needs each alternative, optional
part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input and output masks merge to its grids without overlap, and all 5
input states and all 5 output states come out again. So do the stored input and
output states of all 67 datasets, 685 of 685 each. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 63rd puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `1e0a9b12`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 28-Dec-2026 15:43 | 0 | 0, an exact match | 144.6s | 19 | 170,044 and 2,410 | $0.0038 |
| `further1` | 28-Dec-2026 15:47 | 0 | 0, an exact match | 160.7s | 16 | 206,630 and 2,214 | $0.0045 |
| `further2` | 28-Dec-2026 15:47 | 0 | 0, an exact match | 163.1s | 18 | 198,449 and 1,936 | $0.0045 |
| `further3` | 28-Dec-2026 15:49 | 0 | 0, an exact match | 150.6s | 17 | 164,160 and 1,870 | $0.0039 |
| `further4` | 28-Dec-2026 15:49 | 0 | 0, an exact match | 148.3s | 20 | 169,696 and 2,012 | $0.0028 |
| `further5` | 28-Dec-2026 15:52 | 0 | 0, an exact match | 187.5s | 17 | 168,204 and 2,286 | $0.0037 |
| `further6` | 28-Dec-2026 15:52 | 0 | 0, an exact match | 187.7s | 20 | 187,000 and 2,090 | $0.0042 |
| `further7` | 28-Dec-2026 15:55 | 0 | 0, an exact match | 209.4s | 21 | 187,101 and 2,143 | $0.0030 |
| `further8` | 28-Dec-2026 15:55 | 0 | 0, an exact match | 163.4s | 20 | 171,567 and 2,089 | $0.0032 |
| `further9` | 28-Dec-2026 15:58 | 0 | 0, an exact match | 111.4s | 20 | 171,528 and 2,089 | $0.0033 |
| `further10` | 28-Dec-2026 15:59 | 0 | 0, an exact match | 131.1s | 19 | 190,665 and 2,908 | $0.0032 |

Each run was
`bun --no-env-file run agentic 67e8384a --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `8cf7129b` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage. The host has two throttled processors, which other builds shared, so the
runs took longer than those of earlier records.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, for as many runs as `62c24649` has, whose rules are the same. They
ran two at a time. In all eleven the agent read this dataset, and in ten also
that of `62c24649`. In every run it used this dataset's rules without a change,
and the workbench refused no call.

Each run drew one practice copy of the first training pair, turned by a quarter
and moved a cell right and down. Ten drawings were right and one was wrong. In
`further2`, the middle row of the lower half repeats the top row of the picture,
where the mirror image has its middle row. The drawing has the size and the
number of cells of its state, so the workbench validated it. The scored run of
`62c24649` missed because its test drawing had a wrong lower half too.

## Open items

- **A wrong drawing can pass.** The workbench compares a drawing with the size
  and the volume of its state. Offline, each training pair in turn stood in for
  the test input, and every way to fill the four quarters with a turned or
  mirrored image of the grid was drawn as its output. The workbench noticed none
  of the 16,380 wrong drawings. In the runs it validated the one wrong practice
  copy, in `further2`.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, let
    `misdrawn` hold a drawing to what every training drawing of its kind shows,
    as the records of `46442a0e`, `8d5021e8`, and `62c24649` suggest. Here every
    training output looks the same in a left-right and in an up-down mirror.
    Checks for these two find 16,352 of the 16,380 drawings, and a check that
    the input's cells stay in place finds the other 28.
  - The mirrors need three training pairs that show them. On the training pairs
    of the datasets, one left out at a time, two such pairs raised 8 false
    alarms in 77 cases, and three or more raised none in 108. The check for the
    place raised none in 74.
- **A left-out argument goes unnoticed.** The workbench takes a picture without
  its volume to the end.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `instances` refuse an implementation that leaves out a constructor
    argument. Twenty-one earlier records suggest the same change.
- **The training pairs leave the mirror lines open.** Every training picture
  fills its grid, so its own edges and the grid's give the same outputs. The
  rules take the grid's.
- **Quote-free spellings.** This dataset holds no quote. The other 66 hold 73,
  and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
