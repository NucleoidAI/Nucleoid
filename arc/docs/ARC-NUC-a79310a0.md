# ARC-NUC-a79310a0 -- One Row Down in Another Color

Progress record for ARC training puzzle `a79310a0`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/a79310a0.json`](../data/training/a79310a0.json) |
| Instruction dataset | [`dataset.a79310a0.json`](../dataset/dataset.a79310a0.json): the puzzle's 3 original training pairs and its test pair, 4 figure instances, one per pair; one rule decides each object's kind from its color; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), and the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md); this dataset holds no quote, and the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the others, so no quote-free NUC was started |
| Solver changes | None applied; two are suggested, not applied: refuse an implementation that leaves out a constructor argument, and refuse an empty drawing of an object that has cells |
| Solver runs | 6 local runs of `agentic` on 27-Dec-2026 (UTC), all exact matches: the scored run and five further runs |
| Updated | 27-Dec-2026 |

## Puzzle

Every training input shows one figure of color 8 on an empty square grid, 3 by 3
or 5 by 5: a square, a single cell, or a bar. The output shows the same figure
one row lower in color 2.

`/arc-dataset` chose this puzzle by default, among the 361 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 25. Among the puzzles that tie with it on
that measure, its training matrices also have the fewest cells in all, 118, as
do those of `d23f8c26` and `f76d97a5`, and it has the lowest ID of the three.

## Gestalt overview

- **Whole grid.** Each input shows one figure on an empty grid, and so does each
  output.
- **Figures.** The one figure, whatever its outline.
- **Relations.** Only the figure's place on the canvas matters.
- **Change.** The figure moves down one row and changes its color, both as a
  whole.
- **World model.** One object per figure, the level that the grid is seen at
  first. Nothing finer was needed.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. Every
object takes the standard entries without `kind`, and its `color`:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, color: int):

$Object.kind is l9100 if $Object.color@first is 8 else unknown

if $Object.kind is l9100:
    $Object.y is $Object.y@first + 1
    $Object.color is 2

if $Object.kind is not l9100:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** `l9100` is a figure of color 8. The training figures also fill their
  boxes, but neither the step nor the new color needs that. Of the 511 figures
  that a 3 by 3 area can hold, a rule that asked for it would draw 36.
- **Transformation.** The figure moves down one row and takes color 2.
- **No validation rule.** The rules assume nothing that a correctly measured
  figure can break. A check for a free row below the figure would refuse one of
  the solver's own copies, whose turned bar reaches the bottom row.
- **Any other object** has no cell in the output, so it is not drawn. That rule
  asks for `is not l9100`, since a left-out color gives the kind `null` and not
  `unknown`.

The training pairs also fit a few other readings, such as moving the figure to
the middle rows of its canvas. The rules take the plain step of one row, which
assumes the least. The [README](../README.md#kinds) names the others, and the
[dataset's page](datasets/a79310a0.md) describes it in full.

### What the rules refuse

The worker ran the rules on 191 descriptions of the three training figures, each
with one thing wrong. The rules throw for none of them:

| Result | Number | Descriptions |
| --- | --- | --- |
| Nothing drawn | 30 | Every wrong or left-out color |
| Accepted, output right | 39 | A wrong or left-out orientation; a kind named in the implementation, which the rule overwrites; a figure described twice |
| Accepted, output wrong | 122 | A wrong or left-out place, 27; a wrong or left-out width, height, or volume, 92; the figure left out, 3 |

The solver's workbench measures the objects itself. A second check ran it on
the same descriptions, without a model. It refused every wrong number and color,
131 descriptions, and its training checks noticed the left-out colors and
figures. The 15 descriptions without an `x`, `y`, `width`, `height`, or `volume`
passed unnoticed.

### Checks

[`arc/arc.ebnf`](../arc.ebnf) already derived every form that the dataset uses,
so it did not change. A throwaway recognizer derives all 597 programs of the 44
datasets from it, and at least one of them needs each alternative, optional
part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script
of its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input and output masks merge to its grids without overlap, and all 4
input states and all 4 output states come out again. So do the stored output
states of all 44 datasets, 441 of 441. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 40th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `9dfd6313`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 27-Dec-2026 06:36 | 0 | 0, an exact match | 54.5s | 16 | 156,363 and 1,681 | $0.0029 |
| `further1` | 27-Dec-2026 06:37 | 0 | 0, an exact match | 57.5s | 19, 1 refused | 196,256 and 2,043 | $0.0038 |
| `further2` | 27-Dec-2026 06:37 | 0 | 0, an exact match | 58.5s | 20, 1 refused | 221,178 and 2,133 | $0.0043 |
| `further3` | 27-Dec-2026 06:37 | 0 | 0, an exact match | 54.4s | 15 | 138,865 and 1,668 | $0.0034 |
| `further4` | 27-Dec-2026 06:37 | 0 | 0, an exact match | 56.4s | 19 | 193,995 and 1,743 | $0.0040 |
| `further5` | 27-Dec-2026 06:37 | 0 | 0, an exact match | 55.6s | 21 | 267,029 and 1,806 | $0.0039 |

Each run was
`bun --no-env-file run agentic a79310a0 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `bfa7d17e` (`nucleoid 1.0.0`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`run` is the scored run. The number of further runs was fixed before the first
of them, and they ran at the same time. In all six the agent read this dataset.

## Open items

- **A left-out argument goes unnoticed.** The workbench compares only numbers,
  so a property that is `null` is never compared.
  - Suggested, not applied: in
    `arc/agentic/src/workbench/tools/modeling.ts`, let `instances` refuse an
    implementation that leaves out a constructor argument. Four earlier records
    suggest the same change.
- **An empty drawing costs the agent a synthesized copy.** In four of the six
  runs the agent's first drawing of the first copy had no cell, although the
  object's state had four. The workbench skipped the copy, and the agent passed
  with the next one.
  - Suggested, not applied: in `renderCopy` of
    `arc/agentic/src/workbench/tools/composition.ts`, refuse a drawing without a
    cell when the object's volume is above 0, so that the agent draws it again.
- **Quote-free spellings.** This dataset holds no quote. The other 43 hold 58,
  for which the Rejected [NUC 279](../../docs/nuc-0279.md) proposed bare
  spellings.
