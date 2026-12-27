# ARC-NUC-7b7f7511 -- Keep One of Two Equal Tiles

Progress record for ARC training puzzle `7b7f7511`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/7b7f7511.json`](../data/training/7b7f7511.json) |
| Instruction dataset | [`dataset.7b7f7511.json`](../dataset/dataset.7b7f7511.json): the puzzle's 3 original training pairs and its test pair, 8 instances, two per pair; one rule compares each tile with the other and decides its kind; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the counting quantifiers of [NUC 176](../../docs/nuc-0176.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; one is suggested, not applied: check the colors of a drawing also when a rule decides the object's kind |
| Solver runs | 6 local runs of `agentic` on 27-Dec-2026 (UTC), all exact matches: the scored run and five further runs |
| Updated | 27-Dec-2026 |

## Puzzle

Every training input shows one tile of three colors twice, without a gap: side
by side in the first two pairs, and one above the other in the third. The output
is that tile, once.

`/arc-dataset` chose this puzzle by default, among the 352 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 32. Of the available puzzles with that
count, its training matrices have the fewest in total, 93.

## Gestalt overview

- **Whole grid.** Each input is one filled picture that shows the same thing
  twice along its longer side. Each output is half of it.
- **Figures.** The whole picture comes first, then the two equal tiles that it
  is made of. They are 4 by 4, 3 by 3, and 3 by 2 cells large, rows by columns.
- **Relations.** The second tile repeats the first cell by cell and follows it
  without a gap, to the right or below.
- **Change.** One tile stays and the other disappears. The one nearer the
  top-left corner stays, because it already lies where the output begins.
- **World model.** One object per tile. The whole picture as one object fell
  short. A rule that halves its longer side fits the training pairs, but no
  measured number says that a picture shows something twice, so the same rule
  would halve any other picture. Nothing finer than the tiles is needed, because
  each stays or goes as a whole.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is one tile. It takes the standard entries without `kind`, and `parts`,
the colors of its cells in reading order:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, parts: list):

$Object.kind is l9389 if exactly 1 twin in Object: twin.parts is $Object.parts and twin.x + twin.y > $Object.x + $Object.y else l4098 if exactly 1 twin in Object: twin.parts is $Object.parts and twin.x + twin.y < $Object.x + $Object.y else unknown

if $Object.kind is not l9389 and $Object.kind is not l4098 and Object.sum(tile => tile.volume@first) is canvas_width * canvas_height:
    throw 'Object {{$Object.id}} must look like exactly one other object on its canvas'

$Object.volume is $Object.volume@first if $Object.kind is l9389 else 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, a validation rule
checks what the kinds assume, and only then does the kind transform the object.

- **Kinds.** Two objects are twins when their `parts` are the same. An object
  with exactly one twin farther from the top-left corner is `l9389`, the region
  that stays, as in `b1948b0a`. One with exactly one twin nearer to it is
  `l4098`, a repeated figure, as in `88a62173`. An object without exactly one
  twin is `unknown`.
- **Validation.** Once the objects fill the canvas, each must be of one of the
  two kinds. The rule refuses the whole picture as one object, two halves that
  differ, and a grid cut into single cells. If any number of twins were enough,
  the single cells would pass and give a wrong picture.
- **Transformation.** The tile that stays keeps its cells. Every other object
  gives up its own and is not drawn.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the rules refuse

The worker ran the rules on wrong descriptions of the training grids, and on
random divisions of each grid into objects that are described by their own
cells.

| Descriptions | Number | Refused | Output right | Nothing drawn | Output wrong |
| --- | --- | --- | --- | --- | --- |
| Wrong `parts` | 457 | 342 | 115 | 0 | 0 |
| The grid cut in another way | 38 | 24 | 14 | 0 | 0 |
| Something else wrong | 312 | 33 | 191 | 12 | 76 |
| Random divisions, 500 per grid | 1,500 | 1,500 | 0 | 0 | 0 |

The two tiles check each other: the rules refuse every description in which
their `parts` differ. The same mistake in both tiles goes unnoticed and does no
harm, because an object is drawn from its cells and not from `parts`. Without
the validation rule, 867 of the random divisions would give a wrong output.

Of the 88 descriptions in the third row that draw nothing or a wrong output, the
solver's workbench notices 79 on a training pair. The other 9 leave out the
width, the height or the volume of the tile that stays.

### Checks

The [dataset grammar](../arc.ebnf) already has every form of this dataset, so it
stays as it is. A throwaway recognizer derives all 744 programs of the 53
datasets from it, and at least one of them needs each alternative, optional
part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script of
its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input and output masks merge to its grids without overlap, and all 8
input states and all 8 output states come out again. So do the stored output
states of all 53 datasets, 546 of 546. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 49th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `67385a82`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 27-Dec-2026 12:55 | 0 | 0, an exact match | 37.6s | 16 | 224,034 and 3,215 | $0.0045 |
| `further1` | 27-Dec-2026 12:56 | 0 | 0, an exact match | 49.0s | 18 | 315,970 and 2,588 | $0.0055 |
| `further2` | 27-Dec-2026 12:56 | 0 | 0, an exact match | 42.6s | 18 | 274,474 and 2,587 | $0.0036 |
| `further3` | 27-Dec-2026 12:56 | 0 | 0, an exact match | 46.9s | 18 | 294,094 and 2,587 | $0.0044 |
| `further4` | 27-Dec-2026 12:56 | 0 | 0, an exact match | 47.6s | 16 | 225,270 and 2,830 | $0.0045 |
| `further5` | 27-Dec-2026 12:56 | 0 | 0, an exact match | 42.7s | 18 | 315,928 and 2,588 | $0.0044 |

Each run was
`bun --no-env-file run agentic 7b7f7511 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `6cb57bba` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them, and they ran at the same time. In all six the agent read this dataset.
In all six it used this dataset's rules without a change, and the workbench
refused no call. In each run the agent drew one synthesized tile, and every cell
of it was right.

## Open items

- **The workbench does not check a drawing's colors when a rule decides the
  kind.** It holds a drawing against the object's own cells only when the rules
  change nothing in the object's state but its place and its orientation. A kind
  that only the output state has counts as a change, and then only the outline
  is compared. Offline, the workbench took a drawing of a tile in a wrong color
  without a finding. With the kind named in the implementation it refused the
  same drawing.
  - The caller measured this offline on the training pairs of the 49 datasets
    that belong to a training puzzle. Each pair in turn took the place of the
    new input, and in each right drawing one color was replaced. In the 31
    datasets whose class takes a kind, the workbench notices 112 of 254 such
    drawings, and in the 18 whose rules decide the kind 26 of 159.
  - In the 90 runs of this command's first 15 rounds, one of 84 drawings of
    copies that the rules leave as they are passed in wrong colors, in
    `further1` of `662c240a`. That run was an exact match all the same.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, let
    `holds` and `misdrawn` leave out the properties that only the output state
    has when they ask whether an object keeps its cells. With this change, made
    in memory only, the workbench notices 71 of the 159 and refuses no right
    drawing that it takes today. The effect on the solver's results is not
    measured.
- **A tile shown three times.** The training pairs show each tile exactly twice,
  so they leave open what becomes of a third one. The rules refuse such a grid.
- **`parts` lists every cell of a filled tile.** That is close to a copy of the
  tile. Fewer facts do not suffice: the upper and the lower half of the first
  training grid have the same size and the same number of cells of each color,
  and only the arrangement tells them apart. The README describes such lists.
- **Quote-free spellings.** The message of the validation rule is this dataset's
  only quote. The 53 datasets hold 66 in all, and none has an accepted bare
  spelling. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
