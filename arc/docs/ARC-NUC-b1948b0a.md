# ARC-NUC-b1948b0a -- Mosaic Region Recoloring

Progress record for ARC training puzzle `b1948b0a`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/b1948b0a.json`](../data/training/b1948b0a.json) |
| Instruction dataset | [`dataset.b1948b0a.json`](../dataset/dataset.b1948b0a.json): the puzzle's 3 original training pairs and its test pair, 8 region instances; the first dataset written from the start so that an object's properties decide its kind; committed with this record |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the `is` and `is not` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); the quote-free NUC that the datasets' quotes call for was not started, because the invocation had no strategy policy (`strategy_policy_required`) |
| Solver changes | None applied; two are suggested, not applied: tell the agent that the rules decide the kind, and refuse an implementation that leaves out a constructor argument |
| Solver runs | 6 local runs of `agentic` on 25-Dec-2026, all exact matches: the scored run, which included another session's uncommitted change to the solver's loop, and five further runs of the committed solver |
| Updated | 25-Dec-2026 |

## Puzzle

Every training grid is a small mosaic of two colors, 6 and 7, that fills its
canvas without a zero cell: 3 by 4, 6 by 4, and 3 by 6, rows by columns. The
output is the same mosaic with every color-6 cell turned red, color 2, and
every color-7 cell kept.

`/arc-dataset` chose this puzzle by default, among the 367 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 24. `4c4377d9` ties with it on that
measure, but its training matrices hold 144 cells in all, against 108.

## Gestalt overview

- **Whole grid.** Each input is a mosaic of two colors that fills the canvas,
  and each output is the same mosaic with one of its colors changed.
- **Figures.** Two interlocking color regions, each all the cells of one color,
  whether or not they touch.
- **Relations.** The regions complete each other: together they fill the
  canvas, so neither covers it alone. Neither position nor size tells which
  one changes.
- **Change.** The color-6 region turns red as a whole, and the color-7 region
  stays. No cell moves.
- **World model.** One object per color region, the parts that the mosaic is
  seen to be made of. The whole mosaic as one object falls short: only one of
  its parts changes, and all objects would be of one sort, with no kind to
  decide. The edge-connected pieces give the same outputs but are finer than
  the change needs.

## Dataset

The dataset holds the three original training pairs in source order, followed
at the same level by the puzzle's test pair, which the same rules annotate.
Every object takes the standard entries without `kind`, and its `color`:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, color: int):

$Object.kind is unknown

if $Object.color@first is 6:
    $Object.kind is l3397

if $Object.color@first is 7:
    $Object.kind is l9389

if $Object.kind is not unknown and $Object.volume@first is canvas_width * canvas_height:
    throw 'Region {{$Object.id}} of kind {{$Object.kind}} must leave part of the canvas to the other color'

if $Object.kind is l3397:
    $Object.color is 2

if $Object.kind is unknown:
    $Object.volume is 0
```

The rules follow the user's idea for verifying a description without its
pixels. The model states only an object's properties, the rules decide its
kind from them, validation rules then apply to that kind, and only then does
the kind transform the object:

- **Kind.** The color alone decides it. `l3397` is the region that is
  repainted, and `l9389` is the region that stays. No other property tells them
  apart in every training pair: both have the whole canvas as their box and
  orientation 0, and in the first pair both have 6 cells.
- **Validation.** A region of either kind leaves part of the canvas to the
  other. An object that covers the whole canvas is the mosaic itself, described
  in the color of one of its parts.
- **Transformation.** The repainted region turns red. A region without one of
  the two colors stays `unknown` and is not drawn.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the rules refuse

The worker tried 29 wrong or unusual descriptions on the three training pairs,
besides the two true ones. On the rules alone, each gave the same result on
every pair:

| Result | Count | Descriptions |
| --- | --- | --- |
| Refused | 5 | The whole grid as one object of either color, alone or under the other region; a region that gives its box area as its volume |
| Accepted, output right | 9 | A region's box, place, or volume slightly off; a region described twice or in pieces; an extra cell that the other region keeps |
| Accepted, output wrong | 15 | The whole grid or the color-6 region without a color; colors swapped, equal, or of neither region; a region or a cell left out; a cell in the wrong region; rows as objects |

In `agentic` the validation rule decides nothing. All 31 descriptions ended the
same with and without it in the solver's workbench, run offline without a
model, because the workbench compares the measured entries and a numeric
`color` with the object's cells before any rule runs. Only two descriptions
reached a wrong prediction there, the two without a color.

### Checks

The [dataset grammar](../arc.ebnf) already derived every form that the dataset
uses, so it did not change. A throwaway recognizer derived all 494 programs of
the 38 datasets from it, and at least one of them needs each alternative,
optional part, and repetition of its syntax rules.

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. It also checked the dataset with a script
of its own on the accepted runtime. The training pairs are the puzzle's, every
pair's input and output masks merge to its grids without overlap, and all 8
input states and all 8 output states come out again. So do the stored output
states of all 38 datasets, 368 of 368. No hint was given.

The worker wrote the dataset and its README paragraph and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 34th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `746b3537`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Solver | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `a1`, scored | 25-Dec-2026 12:49 | `agentic`, with an uncommitted change | 0 | 0, an exact match | 35s | 17 | 157,333 and 3,208 | $0.0043 |
| `a2` | 25-Dec-2026 12:57 | `agentic`, `26eedeb4` | 0 | 0, an exact match | 32.0s | 20, 1 refused | 216,264 and 2,597 | $0.0055 |
| `a3` | 25-Dec-2026 12:57 | `agentic`, `26eedeb4` | 0 | 0, an exact match | 47.7s | 33, 4 refused | 366,481 and 4,991 | $0.0088 |
| `a4` | 25-Dec-2026 12:58 | `agentic`, `26eedeb4` | 0 | 0, an exact match | 44.0s | 16, 3 refused | 124,512 and 3,435 | $0.0058 |
| `a5` | 25-Dec-2026 12:59 | `agentic`, `26eedeb4` | 0 | 0, an exact match | 1m 31.4s | 32, 4 refused | 430,899 and 5,070 | $0.0085 |
| `a6` | 25-Dec-2026 13:00 | `agentic`, `26eedeb4` | 0 | 0, an exact match | 1m 2.6s | 15 | 120,836 and 2,030 | $0.0032 |

Each run was `bun --no-env-file run agentic b1948b0a --config <copy>` from
`arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log folder
and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the primary checkout's debug runtime
(`nucleoid 1.0.0`, last runtime change `b6837780`), and no dataset changed
during them. The solver offers its model every instruction dataset, this one
with its annotated test pair included, as the ARC instructions intend at this
stage.

`a1` is the scored run. Seconds before it, another session had written an
uncommitted change to the solver's loop into the same checkout, so `a1` ran
with that change. The five further runs show the dataset on the committed
solver. Their number was fixed before the first of them. They started from the
same checkout, but took the solver's TypeScript, its settings, and the agent's
instructions from `26eedeb4`, without changing a file there.

The six runs did not all use the form of this dataset:

- `a1`, `a2`, `a4`, and `a6` read it and wrote its class and rules. None of
  their 39 descriptions names a kind.
- `a3` and `a5` read other examples only. Both gave the class a `kind` again,
  stated `kind=default` in all 32 descriptions, and wrote one rule without a
  validation. They matched as well, but with about twice the tool calls. Both
  began by describing the whole grid as one object of color 6, which the
  workbench refused for its color.

## Open items

- **The rules decide the kind only when the agent reads this dataset.**
  Thirty-five of the 38 datasets state the kind in every implementation, and
  the agent's instructions, `arc/agentic/agent/agents/solver.md`, do not say who
  decides it. Their step 7 expects a stated kind for every test object.
  - Suggested, not applied: say in step 3 that an implementation states
    properties only, and that the rules decide the kind from them and then
    validate it. That would affect every puzzle, so it needs a comparison of
    scores. Whether the other datasets take this form as well is the user's
    decision.
- **A left-out color goes unnoticed.** Nucleoid gives a missing constructor
  argument the value `null`, so the region stays `unknown` and is not drawn. For
  a test object the workbench then opens no check, and a wrong prediction can be
  submitted. None of the 71 descriptions of the six runs left the color out.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/modeling.ts`,
    let `instances` refuse an implementation that leaves out an argument of the
    class declaration. That covers every dataset.
  - A rule that throws for an `unknown` region would refuse both descriptions
    as well. The dataset does not have it, because an `unknown` object is not
    drawn by the user's convention, not refused.
- **Nothing contradicts a wrong color.** The kind follows from the color alone,
  so a wrong color gives the other kind or `unknown`, and no rule can notice.
  The training pairs offer no second property that separates the two regions.
- **A grid of a single color would be refused.** Its one region covers the
  whole canvas. No pair shows such a grid.
- **Quote-free spellings.** The 38 datasets hold 53 quotes: the class default
  `'default'` of 35 datasets, and the messages of 18 validation rules in 16
  datasets, one of them this dataset's only quote. The accepted runtime needs
  all of them. It rejects a bare default with
  `SyntaxError: Expected a scalar literal parameter default`, and a bare message
  raises an error of its own or throws another value than its text. No
  accepted, Draft, or Rejected NUC writes either kind without quotes. A later
  invocation with `--strategy-policy` can prepare the quote-free NUC.
