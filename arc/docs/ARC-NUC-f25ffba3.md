# ARC-NUC-f25ffba3 -- Picture and Its Mirror Image Above

Progress record for ARC training puzzle `f25ffba3`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/f25ffba3.json`](../data/training/f25ffba3.json) |
| Instruction dataset | [`dataset.f25ffba3.json`](../dataset/dataset.f25ffba3.json): the puzzle's 2 original training pairs and its test pair, 3 instances, one per pair; one rule decides the object's kind from its place; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` comparisons of [NUC 86](../../docs/nuc-0086.md), and the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md); this dataset holds no quote, and the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the others, so no quote-free NUC was started |
| Solver changes | None applied; three are suggested, not applied: hold a drawing to its object's own cells where every training drawing keeps them, refuse an empty practice drawing of an object that has cells, and refuse an implementation that leaves out a constructor argument |
| Solver runs | 11 local runs of `agentic` on 28-Dec-2026 (UTC), the scored run among them, all exact matches |
| Updated | 28-Dec-2026 |

## Puzzle

Every training input is a grid of 10 rows and 4 columns with one picture of
three or four colors in its lower half. The upper half is empty. In the output
the picture stays, and the upper half shows its mirror image, upside down. The
grid then reads the same from the bottom up as from the top down.

`/arc-dataset` chose this puzzle by default, among the 331 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 40, and it has the fewest cells in total
among the available puzzles with that count, 160.

## Gestalt overview

- **Whole grid.** Each input is a tall grid, empty above, with a colorful
  picture below. The output is full from top to bottom.
- **Figures.** One picture, like uneven bars standing on the bottom edge. Its
  colors differ, but it is seen as one.
- **Relations.** The picture reaches all four edges of the lower half, so the
  middle of the grid is its upper border.
- **Change.** The picture stays, and its mirror image appears above it. Of
  100,000 ways to fill the rows of the upper half with rows of the picture, only
  this one gives both training outputs.
- **World model.** One object, the whole picture. It is mirrored as one, so
  nothing finer is needed.

## Dataset

The dataset holds the two original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is the whole picture. It takes the standard entries without `kind`, and
nothing else:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int):

$Object.kind is l9100 if $Object.y@first >= canvas_height / 2 else unknown

if $Object.kind is l9100:
    $Object.mirror_direction is up
    $Object.y is canvas_height - $Object.y@first - $Object.height@first
    $Object.height is canvas_height - 2 * $Object.y
    $Object.orientation is 0
    $Object.volume is 2 * $Object.volume@first

if $Object.kind is unknown:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** An object in the lower half of the grid is `l9100`, a single shape,
  as in [`46442a0e`](ARC-NUC-46442a0e.md). An object that reaches across the
  middle or lies above it is `unknown` and leaves no cell.
- **Place and size.** The picture and its mirror image become one figure. It
  starts where the image of the picture's last row lies, and leaves as many rows
  free below as above. The height follows from the new `y`, so that statement
  comes second.
- **Direction.** `mirror_direction` tells a mirror image from a second copy,
  which would have the same box and volume.
- **Orientation.** It is 0 in both states of every pair. It is stated because a
  picture with empty cells can be a line or a corner that points somewhere,
  which none does together with its mirror image.
- **No validation rule.** The condition of the kind holds exactly where the
  arithmetic does, so a rule would only restate it.
- **No quote.** The kinds are bare words, the class has no default, and nothing
  throws a message.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the training pairs leave open

Both pictures start exactly in the middle of the grid. The mirror line could
therefore be the middle of the grid or the upper edge of the picture. The rules
take the middle, because it mirrors every part of a picture to its place: all
498 other divisions of the pictures into objects that the worker tried come out
right, and over each object's own upper edge none does. The test pair, read
after the rules were fixed, does not separate the two either.

### What the worker compared

| Formulation | Why not taken |
| --- | --- |
| Mirrored across the middle of the grid, with a last case for `unknown` | taken |
| `else` for the last case | a picture described without `y` would pass and draw nothing |
| No statement for the orientation | the same states here, but wrong for 113 of 500 random pictures |
| No direction | the state no longer tells a mirror image from a second copy |
| Mirrored over the picture's own upper edge | right only for the undivided picture |
| `y is 0` and `height is canvas_height` | needs a second condition, and gives 85 of the 500 divisions right |

### What the rules refuse

The rules refuse nothing on purpose. The worker ran them on wrong descriptions
of the training grids:

| Descriptions | Number | Error raised | Output right | Nothing drawn | Output wrong |
| --- | --- | --- | --- | --- | --- |
| One thing wrong with the picture | 150 | 0 | 88 | 26 | 36 |
| The picture divided into 1 to 12 objects | 500 | 0 | 500 | 0 | 0 |

The worker also sent the 150 through the solver's workbench offline, as an
unseen input. It refuses 126 and lets 24 pass, all of them drawn right. Six of
the 24 leave out a number.

### Checks

The dataset uses no form that the [dataset grammar](../arc.ebnf) lacked, so the
grammar stays as it was. A throwaway recognizer derives all 1,035 programs of
the 74 datasets from it, and at least one of them needs each alternative,
optional part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, and every
pair's masks merge to its input and to its output without overlap. All 3 input
states and all 3 output states come out again, and so do the stored input and
output states of all 74 datasets, 756 of 756 each. A second script read the two
training pairs anew, came to the same transformation, and counted the 100,000
ways again. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). While it recounted the README, one of its
searches printed three lines of another puzzle's progress record. They hold
dataset counts and nothing about a run, and the rules were already fixed. The
puzzle joined the **ARC Benchmark** workflow's list, as its 70th puzzle, and
became the default in `arc/agentic/arc.config.json`, in place of `bd4472b8`. No
workflow was dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 28-Dec-2026 23:33 | 0 | 0, an exact match | 77.5s | 20 | 259,968 and 2,220 | $0.0029 |
| `further1` | 28-Dec-2026 23:34 | 0 | 0, an exact match | 116.8s | 21, 1 refused | 277,512 and 2,301 | $0.0042 |
| `further2` | 28-Dec-2026 23:34 | 0 | 0, an exact match | 113.8s | 20 | 261,616 and 2,274 | $0.0041 |
| `further3` | 28-Dec-2026 23:36 | 0 | 0, an exact match | 106.8s | 20 | 280,071 and 2,223 | $0.0040 |
| `further4` | 28-Dec-2026 23:36 | 0 | 0, an exact match | 103.8s | 20, 1 refused | 270,505 and 2,434 | $0.0037 |
| `further5` | 28-Dec-2026 23:38 | 0 | 0, an exact match | 86.6s | 20 | 252,908 and 2,274 | $0.0029 |
| `further6` | 28-Dec-2026 23:38 | 0 | 0, an exact match | 95.2s | 19 | 259,357 and 2,456 | $0.0030 |
| `further7` | 28-Dec-2026 23:39 | 0 | 0, an exact match | 92.5s | 16 | 201,851 and 1,831 | $0.0032 |
| `further8` | 28-Dec-2026 23:39 | 0 | 0, an exact match | 93.0s | 20 | 283,283 and 2,191 | $0.0030 |
| `further9` | 28-Dec-2026 23:41 | 0 | 0, an exact match | 105.5s | 18, 1 refused | 236,032 and 3,881 | $0.0036 |
| `further10` | 28-Dec-2026 23:41 | 0 | 0, an exact match | 94.9s | 20 | 252,878 and 2,273 | $0.0039 |

Each run was
`bun --no-env-file run agentic f25ffba3 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `f8e8fddf` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them: ten, two at a time.

In every run the agent read this dataset first and took over its rules
unchanged, apart from the name of the kind, which the solver renames in its
examples. All 11 drawings of the test object were right at the first try. The
workbench refused 3 of 214 calls.

The practice copies went badly all the same. The solver turns a picture by 90
degrees and moves it down one row, so it stands in row 6 of a grid with 11 rows,
and one empty row belongs between it and its mirror image. Of 21 practice
drawings only one was right, in `further9`. Six were empty, three showed the
picture alone, and ten had one or two rows too many. One, in `further7`, had the
picture and its mirror image swapped, and it passed. Nine runs skipped both
practice pairs.

## Open items

- **A drawing can change the picture itself and pass.** `further7`'s practice
  drawing has the right box and volume, and for a figure that grows the
  workbench compares nothing else.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, let
    `misdrawn` report a drawing that changes its object's own cells, where every
    training drawing of that kind keeps them. Offline, with each training pair
    held out in turn, this applies to 135 objects of 26 datasets and raises no
    false alarm. Among the practice drawings of this command it would refuse
    this one and the miscolored one of [`99fa7670`](ARC-NUC-99fa7670.md), and
    none of the 18 known to be right.
- **A second copy or a half turn instead of the mirror image** also has the
  right box and volume, and keeps the picture's cells. A comparison with the
  symmetries that all training drawings share would notice both, but offline it
  raised 8 false alarms on 100 held-out training objects. It is therefore not
  suggested.
- **Empty practice drawings use up the one attempt.** In the 89 runs of this
  command so far, 29 of 132 practice drawings were empty although the rules gave
  the copy cells. The agent says nothing about why.
  - Suggested, not applied: in `renderCopy` of
    `arc/agentic/src/workbench/tools/composition.ts`, refuse an empty drawing
    when the volume of the output state is above 0, as the record of
    [`93b581b8`](ARC-NUC-93b581b8.md) proposes. The effect on the results is not
    measured.
- **Numbers that are left out go unreported.**
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `instances` refuse an implementation that leaves out a constructor
    argument, as the record of [`67e8384a`](ARC-NUC-67e8384a.md) proposes.
- **The mirror line.** Whether a picture that starts below the middle is
  mirrored across the middle or right above itself stays open, as said above.
- **Quote-free spellings.** This dataset holds no quote. The 74 datasets hold 75
  in all, and none has an accepted bare spelling. The Rejected
  [NUC 279](../../docs/nuc-0279.md) proposed them.
