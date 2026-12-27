# ARC-NUC-d511f180 -- Two Colors Trade Places

Progress record for ARC training puzzle `d511f180`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/d511f180.json`](../data/training/d511f180.json) |
| Instruction dataset | [`dataset.d511f180.json`](../dataset/dataset.d511f180.json): the puzzle's 3 original training pairs and its test pair, 30 region instances; one rule decides each object's kind from its color; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), and the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md); this dataset holds no quote, and the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the others, so no quote-free NUC was started |
| Solver changes | None applied; one is suggested, not applied: compare the color that the rules give an object with the cells that it is drawn in |
| Solver runs | 6 local runs of `agentic` on 27-Dec-2026 (UTC), all exact matches: the scored run and five further runs |
| Updated | 26-Dec-2026 |

## Puzzle

Every training input is a mosaic of six to nine colors that fills its canvas, 5
by 5 or 3 by 3, without a zero cell. In the output two of the colors trade
places: every color-5 cell turns to color 8 and every color-8 cell to color 5.
All other cells keep their color.

`/arc-dataset` chose this puzzle by default, among the 364 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 25. Other puzzles tie with it on that
measure, but none of them has as few cells in all its training matrices, 86.

## Gestalt overview

- **Whole grid.** Each input is a mosaic of many colors, and each output is the
  same mosaic with two of its colors traded.
- **Figures.** The color regions, each all the cells of one color, whether or
  not they touch.
- **Relations.** The regions fill the canvas together. Two of them, those of the
  colors 5 and 8, belong together as the pair that trades. Neither size nor
  position tells which ones trade.
- **Change.** The two regions take each other's color as wholes. No cell moves,
  and the other regions stay.
- **World model.** One object per color region, the parts that the mosaic is
  made of. The whole mosaic as one object fell short: it does not change as one,
  and nothing that the solver measures would change, so the trade would only be
  a note for whoever draws it.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. Every
object takes the standard entries without `kind`, and its `color`:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, color: int):

$Object.kind is l3397 if [5, 8].includes($Object.color@first) else l9389 if $Object.color@first > 0 else unknown

if $Object.kind is l3397:
    $Object.color is [5, 8].find(partner => partner is not $Object.color@first)

if $Object.kind is not l3397 and $Object.kind is not l9389:
    $Object.volume is 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** The color alone decides it. `l3397` is a region that is repainted
  and `l9389` one that stays, as in `dataset.b1948b0a.json`. Size cannot decide
  it, since the color-8 region of the second training pair is a single cell like
  four regions that stay. Neither can position, since the boxes of the colors 5
  and 6 start at the same cell in the first and third pairs. The training pairs
  show all nine colors, each in at least two of them.
- **One statement.** The conditions are tried from left to right. As a fallback
  with one selection per kind, the rules gave the right states in only 3 of 120
  orders. This form is right in every order.
- **Transformation.** A repainted region takes the other color of the pair.
- **No validation rule.** The trade assumes nothing that a correctly measured
  region can break: a piece of a region, a single cell, and a region that fills
  its canvas all get the right color.
- **Any other object** has no cell in the output, so it is not drawn. The last
  rule names both kinds, since a left-out color gives the kind `null` and not
  `unknown`.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the rules refuse

The worker tried wrong descriptions of the 22 training regions on the rules
alone. The rules throw for none of them:

| Result | Descriptions |
| --- | --- |
| Nothing drawn | Color 0; a left-out color, a word, or a list in its place; the whole mosaic without a single color; 12 of the 44 wrong volumes |
| Accepted, output right | A wrong `x`, `y`, `width`, or `height`; the other 32 wrong volumes; another orientation; a kind named in the implementation, which the rule overwrites; a region described twice, in touching pieces, or cell by cell |
| Accepted, output wrong | Another color from 1 to 9, all 176; the whole mosaic in one of its colors, all 22; two regions as one object, all 144; a region left out, all 22 |

The solver's workbench measures the objects itself, their colors included. It
refused every description of the last row before any rule ran.

### Checks

The dataset brought one new form to the [dataset grammar](../arc.ebnf): a
conditional whose `else` branch is another conditional. `expression` now reads
`'else' expression` where it read `'else' logicalOr`. A throwaway recognizer
derives all 548 programs of the 41 datasets from it, and at least one of them
needs each alternative, optional part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script
of its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input and output masks merge to its grids without overlap, and all 30
input states and all 30 output states come out again. So do the stored output
states of all 41 datasets, 407 of 407. No hint was given.

The worker wrote the dataset and its README paragraph and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 37th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `49d1d64f`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 27-Dec-2026 04:45 | 0 | 0, an exact match | 51.3s | 33, 1 refused | 389,551 and 7,085 | $0.0065 |
| `further1` | 27-Dec-2026 04:46 | 0 | 0, an exact match | 66.4s | 31, 1 refused | 320,636 and 7,719 | $0.0091 |
| `further2` | 27-Dec-2026 04:46 | 0 | 0, an exact match | 63.5s | 42 | 306,422 and 6,524 | $0.0082 |
| `further3` | 27-Dec-2026 04:46 | 0 | 0, an exact match | 65.9s | 33 | 352,996 and 6,761 | $0.0072 |
| `further4` | 27-Dec-2026 04:46 | 0 | 0, an exact match | 64.0s | 30 | 319,338 and 7,385 | $0.0100 |
| `further5` | 27-Dec-2026 04:46 | 0 | 0, an exact match | 70.4s | 32 | 383,818 and 8,089 | $0.0083 |

Each run was
`bun --no-env-file run agentic d511f180 --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `768b477a` (`nucleoid 1.0.0`), and no dataset changed
during them. The dataset grammar still had its earlier form then. The solver
offers its model every instruction dataset, this one with its annotated test
pair included, as the ARC instructions intend at this stage.

`run` is the scored run. The number of further runs was fixed before the first
of them, and they ran at the same time. In all six the agent read this dataset.

## Open items

- **No check compares the color that the rules give an object.** Offline, rules
  that traded the colors 5 and 3 instead passed the workbench's replay of the
  training pairs.
  - Suggested, not applied: in `arc/agentic/src/workbench/findings.ts`, let
    `replay` and `misdrawn` compare a numeric color that the rules changed with
    the drawn cells. All 55 such states in the 41 datasets match their cells, so
    the check would refuse none of them.
- **The rules cannot notice a wrong color,** since every color from 1 to 9 has
  one of the two kinds. The workbench does.
- **Quote-free spellings.** This dataset holds no quote. The other 40 hold 55,
  for which the Rejected [NUC 279](../../docs/nuc-0279.md) proposed bare
  spellings.
