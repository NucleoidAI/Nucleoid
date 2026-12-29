# ARC-NUC-2dee498d -- The Tile a Strip Begins and Ends With

Progress record for ARC training puzzle `2dee498d`: its instruction dataset, the
solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/2dee498d.json`](../data/training/2dee498d.json) |
| Instruction dataset | [`dataset.2dee498d.json`](../dataset/dataset.2dee498d.json): the puzzle's 3 original training pairs and its test pair, 12 tile instances, three per pair; one rule tells the tile that stays from the repeated ones; committed with this record |
| Output canvas | `FIT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the quantifier `any` of [NUC 62](../../docs/nuc-0062.md), the `is` assignments of [NUC 93](../../docs/nuc-0093.md), the conditional words of [NUC 94](../../docs/nuc-0094.md), the `is` comparisons of [NUC 86](../../docs/nuc-0086.md), the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md), and the interpolated message of [NUC 187](../../docs/nuc-0187.md); no quote-free NUC was started, because the Rejected [NUC 279](../../docs/nuc-0279.md) already proposes the bare spellings of the datasets' quotes |
| Solver changes | None applied; five are suggested, not applied: read the closest example last, start over instead of submitting rules that fail on a training pair, compare runs with `instances_first` turned off, let a practice pair pass only with a drawing, and compare the colors of a drawing |
| Solver runs | 11 local runs of `agentic` on 29-Dec-2026 (UTC): six exact matches, the scored run among them, four with a difference of 25, and one that ended without a prediction |
| Updated | 29-Dec-2026 |

## Puzzle

Each training input is a strip of three square tiles side by side, without a gap
between them. The first and the last tile are the same picture. The middle one
is that picture again, in the first pair mirrored. The output is the first tile.

`/arc-dataset` chose this puzzle by default, among the 324 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset. Its largest
training matrix has the fewest cells, 48, and of the two puzzles with that size
it has fewer cells in all, 116.

## Gestalt overview

- **Whole grid.** An input is one long picture, three times as wide as high. The
  output is a square picture.
- **Figures.** Three square tiles side by side. They are seen as units because
  the picture repeats.
- **Relations.** The first and the last tile are alike in every pair. The middle
  one is the same again or its mirror image.
- **Change.** One tile stays where it is, at the grid's origin. The other two
  vanish.
- **World model.** One object per tile. The whole strip as one object could keep
  a third of its width, which gives all three training outputs. It falls short
  all the same: no measured number of a strip says that the picture repeats, and
  in the first pair, where one tile is unlike the others, the rule could not say
  which one the output shows.

## Dataset

The dataset holds the three original training pairs in source order, followed at
the same level by the puzzle's test pair, which the same rules annotate. An
object is one whole tile. It takes the standard entries without `kind`, and the
colors of its cells in reading order:

```nuc
class Object(x: int, y: int, width: int, height: int, orientation: int, volume: int, parts: list):

$Object.kind is l4098 if $Object.x >= canvas_width / 3 else l9389 if any twin in Object: twin.parts is $Object.parts and twin.x >= 2 * canvas_width / 3 else unknown

if $Object.kind is unknown and Object.sum(tile => tile.width) >= canvas_width:
    throw 'Tile {{$Object.id}} must be shown again at the end of its strip'

$Object.volume is $Object.volume@first if $Object.kind is l9389 else 0
```

The rules follow the user's order for a world model: the model states only an
object's properties, the rules decide its kind from them, and only then does the
kind transform the object.

- **Kind.** A tile beyond the first third of the strip is a repeated figure,
  `l4098`. The tile in the first third is the one that stays, `l9389`, if the
  last third shows the same colors again. The class and both kinds are those of
  [`dataset.7b7f7511.json`](../dataset/dataset.7b7f7511.json), which keeps one
  of two equal tiles.
- **Validation.** A first tile that does not come back at the end is refused.
  The rule waits until the tiles are as wide together as the strip, because the
  first tile has no twin until the last one is there.
- **Volume.** The tile that stays keeps its cells and its place. The others
  leave no cell.
- **Quotes.** The message of the validation rule is the only one.

The [README](../README.md#instruction-datasets) describes the dataset in full.

### What the training pairs leave open

Ten of the 35 readings that the worker tried fit all three training pairs. Among
them are the first tile, the last tile, the most common tile, the tile that
begins and ends the strip, and the majority color of each cell. They differ only
on strips whose first and last tile differ, and no training pair shows one.

The dataset takes the tile that begins and ends the strip. This reading picks a
tile only where all ten agree. On any other strip the validation rule refuses
instead of guessing. The caller's own reading of the training pairs, made before
the handoff, found the same ambiguity.

### What the worker compared

| Formulation | Why not taken |
| --- | --- |
| Three tiles, the first one kept if the last one repeats it | taken |
| The whole strip, which keeps a third of its width and volume | also cuts a picture that repeats nothing; its practice copies draw nothing |
| Tiles by place alone, without their colors | does not say that the picture repeats |
| A twin two tile widths farther right | gives an empty picture for 86 of 548 divisions |
| The strip with one label per panel, such as `[1, 2, 1]` | the describer would do the comparing, not the rules |

### What the rules refuse

The worker ran the rules on 946 descriptions of the training tiles, each with
one thing wrong. They refuse 381. Another 522 still give the right output, 39
draw nothing, and 4 draw a wrong picture. The solver notices all 43 of these
last two groups by itself. It does not measure `parts`, but none of the 484
mistakes in that list gives a wrong or an empty picture, because the first and
the last tile check each other.

The worker also divided the training grids in 1,048 ways. The rules refuse 1,024
of them, and the other 24 give the right output.

One gap is known. `parts` leaves empty cells out, so two tiles that differ only
in where these lie count as alike.

### Checks

The caller checked the handoff against the declarative, gestalt, and quote
requirements and sent nothing back. The worker fixed every rule before it read
the test pair and changed none afterwards.

The [dataset grammar](../arc.ebnf) already covers this dataset, so it stays as
it was. A throwaway recognizer derives all 1,160 programs of the 81 datasets
from it, and at least one of them needs each alternative, optional part, and
repetition of its syntax rules.

The caller ran the worker's checks and its own on the final file. The training
pairs are the puzzle's, and every pair's masks merge to its input and to its
output. All 12 input states and all 12 output states come out again, and so do
the stored input and output states of all 81 datasets, 851 of 851 each. The
rules give the same states in all 216 orders of the training pairs' tiles and
rules. On strips made up by the caller, `A B A` keeps its first tile, and
`A A B`, `A B B`, and `A B C` are refused. No hint was given.

The worker wrote the dataset and its README paragraphs and regenerated
[`dataset.pdf`](../dataset.pdf). The puzzle joined the **ARC Benchmark**
workflow's list, as its 77th puzzle, and became the default in
`arc/agentic/arc.config.json`, in place of `a87f7484`. No workflow was
dispatched.

## Runs

| Run | Start, UTC | Exit status | Difference | Elapsed | Tool calls | Prompt and completion tokens | Cost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `run`, scored | 29-Dec-2026 17:47 | 0 | 0, an exact match | 244.6s | 70, 1 refused | 2,933,625 and 17,514 | $0.0375 |
| `further1` | 29-Dec-2026 18:10 | 0 | 0, an exact match | 251.0s | 75, 29 refused | 1,529,916 and 23,609 | $0.0409 |
| `further2` | 29-Dec-2026 18:06 | 1 | unknown | 237.4s | 69, 36 refused | 1,462,873 and 16,170 | $0.0303 |
| `further3` | 29-Dec-2026 18:11 | 25 | 25 | 104.4s | 31, 12 refused | 763,548 and 7,998 | $0.0171 |
| `further4` | 29-Dec-2026 18:15 | 25 | 25 | 97.4s | 31, 10 refused | 724,766 and 7,906 | $0.0167 |
| `further5` | 29-Dec-2026 18:19 | 0 | 0, an exact match | 97.6s | 23, 4 refused | 489,143 and 6,295 | $0.0102 |
| `further6` | 29-Dec-2026 18:21 | 25 | 25 | 83.5s | 26, 8 refused | 461,096 and 6,795 | $0.0101 |
| `further7` | 29-Dec-2026 18:23 | 25 | 25 | 101.0s | 31, 11 refused | 573,685 and 8,779 | $0.0100 |
| `further8` | 29-Dec-2026 18:30 | 0 | 0, an exact match | 80.6s | 18, 1 refused | 304,358 and 4,172 | $0.0090 |
| `further9` | 29-Dec-2026 18:50 | 0 | 0, an exact match | 253.8s | 48, 17 refused | 918,512 and 13,138 | $0.0199 |
| `further10` | 29-Dec-2026 18:56 | 0 | 0, an exact match | 104.4s | 15 | 228,177 and 4,165 | $0.0081 |

Each run was
`bun --no-env-file run agentic 2dee498d --conductor opencode --config <copy>`
from `arc/`, with a 30-minute limit, `NUCLEOID_EXECUTABLE` unset, and a log
folder and an agent home of its own. OpenCode ran the agent with the model
`openrouter/qwen/qwen4-35b-a3b`. All used the solver and the debug runtime of
the primary checkout at `5aef551f` (`nucleoid 1.0.0`), and no dataset changed
during them. During `further8` another session's pull moved the checkout to
`856cf9f7`, an empty commit with the same files. The solver offers its model
every instruction dataset, this one with its annotated test pair included, as
the ARC instructions intend at this stage.

`run` is the scored run, and it is an exact match. The number of further runs
was fixed before the first of them: ten, two at a time. Five of them match too.
`further3`, `further4`, `further6`, and `further7` submitted a wrong prediction.
`further2` submitted none. Its agent sent refused rules again and again until
its last session was over, which gives exit status 1 and no difference.

**The rules decided each run.** In all ten predictions the drawings are true to
the states that the rules gave. The six exact matches ended with rules that give
every training pair. The other four kept two tiles instead of one, which
contradicts the training pairs. The solver had noticed that, but its agent
submitted over the open checks.

**The agent seems to have mixed two examples.** This dataset names the kind of
the vanishing tile first and keeps the cells of the second kind.
[`dataset.7b7f7511.json`](../dataset/dataset.7b7f7511.json) has the same class
and the same two kinds, but names the kind that stays first. Eight runs began
with this dataset's conditions, some slightly changed, and kept the cells of the
first kind. That fails in the training pairs.

The order of reading seems to matter. An agent that goes round in circles starts
over, so the eleven runs had 16 sessions. Two of them read this dataset last,
and both took over its rules with the right roles. The other 14 read another
example after it. Twelve of these swapped the two kinds, and two wrote a rule of
their own, which gave every training pair.

**The scored run took a detour.** Its first rules kept the tile in column 0.
That gives every training pair, but it keeps nothing of the practice copy, which
lies one cell farther right. The agent defined 21 more sets of rules, and none
of them changed that. The practice pair passed all the same, with nothing drawn.

**The runs give no success rate.** The solver samples at temperature 0 with a
fixed seed, so these are not ten independent trials. Here they differ more than
in earlier rounds.

## Open items

- **A look-alike that is read last leads the agent astray.** In the 165 runs so
  far that reached the model, a session's first rules gave every training pair
  in 26 of 27 cases when it had read the puzzle's own dataset last. When it had
  read another one after it, they did so in 120 of 144. In this puzzle and in
  [`ce4f8723`](ARC-NUC-ce4f8723.md), the two whose first rules often fail, that
  is 4 of 4 against 2 of 24. The sessions are not independent, and the closest
  example was always the puzzle's own dataset, so this is an indication, not
  proof.
  - Suggested, not applied: in `arc/agentic/agent/agents/solver.md` and
    `solver-without-loop.md`, tell the agent to read the closest example's world
    model last, right before it defines its rules. This is simpler than the test
    on one training pair that the record of `ce4f8723` suggests.
- **Rules that fail on the training pairs get submitted.** Four runs here and
  the scored run of `ce4f8723` submitted over an open check on a training pair.
  All five had used only one of their three turns. In five other runs a session
  started over while its rules failed on a training pair, and four of these runs
  ended with rules that give every training pair.
  - Suggested, not applied: in `arc/agentic/src/workbench/tools/composition.ts`,
    let `submit` accept no override of a check on a training pair while a turn
    is left. In `arc/agentic/src/workbench/workbench.ts`, let `stuck` then
    report that the agent has to start over.
- **The loop refuses new rules while tries are left.** In the 165 runs it held
  back 27 new sets of rules. 22 of them came back unchanged, and 11 of these
  gave every training pair. A new description took their place only twice.
  - Suggested, not applied, as in the records of `ce4f8723` and
    [`a87f7484`](ARC-NUC-a87f7484.md): compare runs with the present setting and
    with `"instances_first": false` in `arc/agentic/arc.config.json`.
  - A correction to the record of `a87f7484`, which counts 21 refused sets in
    the first 154 runs, 17 of them unchanged later. Four of the 21 were repeats
    of rules that had already failed. Of the 17 new ones, 15 came back
    unchanged, and new descriptions took the place of two.
- **A practice pair can pass with nothing drawn.** The scored run shows it. It
  happened in 27 of the 165 runs, with 33 of the 131 practice pairs that passed.
  - Suggested, not applied, as in the record of
    [`bd4472b8`](ARC-NUC-bd4472b8.md): in
    `arc/agentic/src/workbench/progress.ts`, let a practice pair pass only when
    at least one copy was drawn.
- **A drawing with wrong colors can pass.** The worker walked through the
  solver's workbench offline, without a model. It accepted the mirrored middle
  tile of the first pair in place of the first tile.
  - Suggested, not applied, as in the record of `a87f7484`: the color check for
    `misdrawn` in `arc/agentic/src/workbench/findings.ts`. It covers this
    dataset's training drawings without a false alarm and would refuse that one.
- **Which tile counts** stays open for strips whose first and last tile differ.
  Tiles that differ only in where their empty cells lie count as alike.
- **Quote-free spellings.** The message of the validation rule is this dataset's
  only quote. The 81 datasets hold 80 in all, and none has an accepted bare
  spelling. The Rejected [NUC 279](../../docs/nuc-0279.md) proposed them.
