# ARC-NUC-6fa7a44f -- Block Over Its Mirror Image

Progress record for ARC training puzzle `6fa7a44f`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/6fa7a44f.json`](../data/training/6fa7a44f.json) |
| Instruction dataset | [`dataset.6fa7a44f.json`](../dataset/dataset.6fa7a44f.json): the puzzle's 4 original training pairs and its test pair, 5 block instances, 1 in each pair; added in `f7ec134` with SHA-256 letters; colors relettered by count on 8-Nov-2026 in `af795b3`; respelled on 8-Nov-2026 with the `is` assignments of NUC 93 and bare words, every snapshot unchanged; colors written as numbers instead of letters on 8-Nov-2026; `volume` added as the sixth standard entry on 17-Nov-2026; since 27-Nov-2026 every rule is guarded by kind; since 27-Nov-2026 no rule changes `kind`, so every output keeps its input kind; one synthesized use case of kind `unknown` followed the last pair from 27-Nov-2026 until the user removed it on 28-Nov-2026 |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the height rule uses the class-level `@first` anchor of [NUC 55](../../docs/nuc-0055.md), built on the state versions of [NUC 53](../../docs/nuc-0053.md) |
| Solver changes | None applied or suggested; the JSON-only message question carried over from earlier records stays open; since 8-Nov-2026 every respelled dataset needs `is` assignments, which `src/lib/nucleoid.ts` enabled with `--is-assignment` until `d945213` made them the default; since 17-Nov-2026 `Matrix.locate` measures each object's `volume`, which `object.implementation` receives as `input_volume` |
| Solver runs | 1 local run on 8-Nov-2026 of the first, SHA-256 letter version: exit 0, difference 0; none of the current count-ranked version; none of the 8-Nov-2026 `is` version |
| Updated | 22-Dec-2026 |

## Puzzle

Each training input is a 3 by 3 canvas with no zero cell. The whole canvas
is one block of three or four colors: 9, 1, 4, and 2; 4, 8, 7, and 6; 7, 9,
5, and 1; and 2, 6, and 9 in the four training pairs. Each output is a 6 by 3
canvas, twice as tall, that stacks the block over its top-bottom mirror
image. The input reappears unchanged in the top three rows, and its row r
reappears as row 5 - r, so every output reads the same from the bottom up as
from the top down. The block fills its canvas, so its own bottom edge is the
canvas's bottom edge and the line it is mirrored across. The output keeps
the input's 3 columns and its origin and grows only downward, so the dataset
is `EXACT`.

`/arc-purposal` chose this puzzle by default. Among the 373 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset, its
largest training matrix has the fewest cells, 18, with 108 cells in all its
training matrices. The next two, `dae9d2b5` and `fafffa47`, each have 18 and
135. The puzzle is the top-bottom counterpart of
[ARC-NUC-6d0aefbc](ARC-NUC-6d0aefbc.md), which sets its block beside its
left-right mirror image and tied with this puzzle when it was chosen. It
makes the change of [ARC-NUC-8be77c9e](ARC-NUC-8be77c9e.md), which stacks a
one-color pattern over its mirror image, on a canvas the block fills.

## Gestalt overview

- **Whole grid.** A small 3 by 3 canvas filled edge to edge with three or
  four colors. The output is the same grid on top and its reflection below,
  a 6 by 3 canvas that is symmetric about its horizontal center line.
- **Figures.** The whole block is the figure seen first, one per grid: no
  cell is zero, so the block is the canvas.
- **Relations.** The block fills its canvas, so its bottom edge is the
  canvas's bottom edge, the line it is mirrored across. Each grid holds one
  block, so no relation between objects arises.
- **Change.** The canvas doubles downward, and the block is joined by its
  reflection across its bottom edge, keeping its colors, its columns, and
  its place.
- **World model.** One object per grid, the whole block, the figure seen
  first. Its box doubles in height to hold the block and its reflection, so
  nothing finer was needed. Before it read the test pair, the worker set
  aside four alternatives:
  - a plain copy placed below, which reproduces no training output, because
    no training block is top-bottom symmetric;
  - a half turn placed below, which reproduces only the second training pair,
    whose rows each read the same from right to left;
  - a left-right mirror image placed below;
  - a mirror image placed above.

  Rows or color regions would be finer than the training pairs need.

## Dataset

The single dataset holds the four original training pairs in source order,
followed at the same level by the puzzle's test pair, which the same rules
annotate. Each object is one whole block: an instance of
`Obj(x, y, width, height, orientation)` with only the standard entries, whose
initial tag `l9100` is the single shape. Its declaration is that of
`dataset.6d0aefbc.json`. The class takes no descriptive property: the block's
cells and colors travel in its masks, so there is no color, parts list,
canvas size, or matrix of cells. Two unconditional class-level rules turn
every block into the figure it forms with its mirror image:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int):
$Obj.tag = 'l7511'
$Obj.height = $Obj.height@first * 2
```

`l7511`, the tag of `dataset.8be77c9e.json`, is a shape over its top-bottom
mirror image, symmetric about the horizontal center line of its box. `height`
doubles from the block's input height, read with `@first`, so the figure is
6 rows tall and its center line is the block's bottom edge. `x`, `y`,
`width`, and `orientation` stay as they were. The figure keeps the block's
top-left corner and columns, and the reflection is part of the figure that
`l7511` names, not a turn. So orientation is 0 in both states, as for any
block. The rules create no property and state no mirror axis, because the
tag and the doubled height already determine it. The tag is not redundant:
doubling the height alone does not tell a mirror image from a copy or a half
turn. Each grid holds a single block and shows no relation between objects,
so no population operation appears. Like every dataset since `ac49bb3`, the
declarations and implementations carry no `#` comments, and each instance
has the six keys the datasets have shared since `d0e3eed`. The
[README](../README.md#instruction-datasets) describes the dataset in full.

The training pairs cannot tell doubling the block's own height from the
canvas-edge rule of `dataset.8be77c9e.json`,
`$Obj.height = 2 * (canvas_height - $Obj.y@first)`. Every block fills its
canvas, so both give 6 rows in every pair. The worker took the doubling
rule, which reads only the block, as `dataset.6d0aefbc.json` doubles its
block's width.

The dataset writes its colors as letters ranked by count across all its pair
grids, training and test pairs together: `A` for the most used color, then
`B`, and so on, with a tie going to the color read first. That gives 2 as
`A`, 9 as `B`, 7 as `C`, 1 as `D`, 8 as `E`, 4 as `F`, 5 as `G`, and 6 as
`H`. Mapping the letters back reproduces the puzzle's pairs cell for cell.
The dataset was first committed with letters from a SHA-256 shuffle; see
[Letters ranked by count](#letters-ranked-by-count) below.

For the first version, the caller passed the arc-dataset worker these
requirements:

- the declarative, higher-order, gestalt, and letter requirements;
- the orientation convention and the standard entries;
- the six instance keys and the comment-free format, which the arc-dataset
  profile does not reflect yet.

It checked the handoff against those requirements and found that it met
them, so it sent nothing back. It then recomputed the SHA-256 shuffle then
in force from the dataset's key and ran its own offline check on the accepted
runtime, printing
only each check's name and result. The letter checks covered the whole file;
every other check read the training pairs alone. All 24 checks passed:

- the file parses, with the datasets' top-level, pair, and instance keys in
  their order, LF line endings, no byte-order mark, and no `#` comment;
- every grid and mask cell is `0` or a letter, the letters are the first
  letters of the shuffle, and the training colors take them in increasing
  order;
- the 4 training pairs keep their original grids, in order, once the letters
  are mapped back;
- every mask keeps its full canvas, 3 by 3 for inputs and 6 by 3 for
  outputs, holds only its grid's cells, and matches its implementation's and
  snapshot's box, and the masks merge back into each grid;
- every input and output snapshot reruns exactly, also with the rules
  reversed and declared after the instance;
- the instance names are unique across all 31 JSON datasets.

The worker's own offline checks, which also cover the test pair, all passed.
The rules reproduce every output. `document()` includes the dataset as the
14th of the 31 JSON instruction datasets, in filename order, and with
`--only-puzzle-dataset` it loads the four genesis datasets and this one.

The worker wrote three things:

- the dataset;
- its README paragraph, between the `dataset.6e02f1e3.json` and
  `dataset.74dd1130.json` paragraphs;
- the puzzle's entry at the end of the **ARC Benchmark** workflow's list, its
  28th puzzle.

The caller made the puzzle the solver's default in `src/app.ts`, in place of
`d631b094`, before the run.

While the worker wrote the dataset, another session left uncommitted changes
in the primary checkout: a revision of `dataset.74dd1130.json`, its progress
record, and its README paragraph. Asked before the run, the user chose to run
with that revision in the few-shot context. By the time the run started, the
dataset and its record were back at their committed versions. So the run's
few-shot context held the 30 committed datasets and this one, and every
dataset's hash was the same before and after the run. That session's
uncommitted README paragraph is not sent to the model, and this record's
commit leaves it out.

### Letters ranked by count

Later on 8-Nov-2026 the user reverted the SHA-256 letter rule (`cea73a4` and
`cfc11db`) to letters ranked by count, the rule every other dataset uses
again, and asked for this dataset to be reworked to match. The revert also
restored `Matrix.silhouette` in `src/lib/Matrix.ts` to accept only `0` to `9`
and `A` to `I`. The orientation calls of `analyzer.value` and
`visualizer.value` pass every dataset's crops through it. So the first
version's letters, such as `M`, `J`, `Y`, and `Q`, made those calls throw in
every solver run, whatever its puzzle.

A fresh arc-dataset worker, explicitly authorized to overwrite this dataset,
relettered it from the puzzle's original colors, not from the old letters:

| Color | SHA-256 letter | Ranked letter |
| --- | --- | --- |
| 2 | `B` | `A` |
| 9 | `H` | `B` |
| 7 | `E` | `C` |
| 1 | `M` | `D` |
| 8 | `J` | `E` |
| 4 | `C` | `F` |
| 5 | `Y` | `G` |
| 6 | `Q` | `H` |

Three ties went to the color read first: 9 before 7, 1 before 8, and 4
before 5. Only the letters of the pair grids and both instance masks
changed, 270 cells in all. The declarations, output canvas, instance names,
and implementations are unchanged. Every regenerated snapshot equals its
committed one byte for byte, because the class and rules hold no color.

The worker's checks all passed:

- the letters map back to the original grids;
- the recount gives the ranked letters;
- every crop passes `Matrix.silhouette`, where all ten of the first
  version's crops throw;
- `document()` loads all 31 datasets;
- the instance names are unique.

It also changed the README paragraph's last sentence to the ranked form.

The user committed the worker's output as `af795b3`, "Rank ARC dataset
6fa7a44f colors by frequency", while the caller was still reviewing it. The
caller then reran its own check, adapted to the ranked rule, on the committed
file, and all 24 checks passed. As before, the letter checks covered the
whole file and every other check read the training pairs alone. The gestalt
overview and the world model are unchanged. At the user's choice, no solver
run has measured this version.

### Is assignments

On 8-Nov-2026 the user asked to apply [NUC 93](../../docs/nuc-0093.md) and
[NUC 86](../../docs/nuc-0086.md) to every dataset in `src/dataset`. Every
assignment in the declarations and implementations now uses `is`, the opt-in
assignment of NUC 93, and a quoted word that was a whole value, or the whole
right operand of an `is` comparison, lost its quotes:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int):
    this.x is x
    this.y is y
    this.width is width
    this.height is height
    this.orientation is orientation
    this.tag is l9100

$Obj.tag is l7511

$Obj.height is $Obj.height@first * 2
```

`target is value` builds exactly the syntax tree of `target = value`. A bare
word reads the name of its spelling when one exists and otherwise stores its
own text: in the constructor, `this.x is x` reads the parameter `x`, and no
program of this dataset defines any of `l9100` and `l7511`, so those words
read as their own text. Implementations construct their instances with `is` as
well, as in
`obj54b166493c46 is Obj(x=0, y=0, width=3, height=3, orientation=0)`. Only the
spelling changed: the class, the rules' structure, the grids, masks,
positions, instance names, and snapshots are as before, and the world model
keeps its level, so the gestalt overview above still holds.

The rules now need a runtime at `ad45ba4`, the NUC 93 commit, or later, run
with `--is-assignment`, which `src/lib/nucleoid.ts` now passes to every
program; without the flag, `obj54b166493c46 is Obj(...)` reads as three
juxtaposed statements and raises `ReferenceError`. Offline, with the accepted
runtime at `4ac649b` (last runtime change `ad45ba4`), the flag reproduced all
5 input and 5 output snapshots of the 5 pairs, both in a direct replay and
through the solver's own `nucleoid.run`, and the previous version reproduced
them with and without the flag. No NUC was requested, so no proposal strategy
was selected and strategy learning did not apply. No solver run has used this
version.

### Number colors

On 8-Nov-2026, at the user's request, the letter colors were reverted, and the
dataset writes every color as its number, as the puzzle's pairs hold it,
turning `A` into 2, `B` into 9, `C` into 7, `D` into 1, `E` into 8, `F` into
4, `G` into 5, and `H` into 6. The pair grids and both instance masks hold
numbers. The declarations and implementations name no color, so they and the
snapshots are unchanged.

The `is` assignments and bare words of the previous section are unchanged.
Offline, with the accepted runtime at `1a41ca7` (last runtime change
`f463d94`), all 5 input and 5 output snapshots of the 5 pairs replay
unchanged. The pair grids equal the puzzle's pairs cell for cell.
`Matrix.silhouette` again takes only the colors 0 to 9, and the orientation
calls' few-shot crops read exactly as they did with letters, because the
counts that rank them are unchanged. No NUC was requested, so no proposal
strategy was selected and strategy learning did not apply. No solver run has
measured this version, so its difference is unknown, not zero.

### Volume

On 17-Nov-2026, at the user's request, `volume` joined the standard object
entries as the sixth, after `orientation`: the number of nonzero cells in the
object's input mask, not the area of its bounding box. The solver's
`init_class` in `src/lib/llm.ts` declares it, `Matrix.locate` measures it, and
`object.implementation` receives the measured count as `input_volume`. The
class takes `volume: int` right after `orientation: int` and sets
`this.volume is volume` right after `this.orientation is orientation`, and
every implementation passes it right after `orientation`:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, volume: int):
obj54b166493c46 is Obj(x=0, y=0, width=3, height=3, orientation=0, volume=9)
```

No rule reads or changes `volume`, so each output state keeps its input volume.
Offline, with the accepted runtime at `16ae8c2` (last runtime change
`1612d6c`), all 5 input and 5 output snapshots of the 5 pairs replay, each
equal to its previous snapshot with `volume` added. The grids, masks,
positions, and instance names are unchanged, and every form the dataset uses
was already in the [dataset grammar](../arc.ebnf). No NUC was requested,
so no proposal strategy was selected and strategy learning did not apply. No
solver run has measured this version, so its difference is unknown, not zero.

### Optional tag

On 22-Nov-2026, at the user's request, the class takes its tag as an optional
constructor parameter right after `volume`. Its default is the initial tag
that `this.tag is l9100` used to set, and the constructor stores it with
`this.tag is tag`:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, volume: int, tag: str = 'l9100'):
```

No implementation passes `tag`, so every instance takes the default and its
input state still has the tag `l9100`. Offline, with the accepted runtime at
`82fd893` (last runtime change `28eb973`), all 5 input and 5 output snapshots
of the 5 pairs replay unchanged, and the declarations, implementations, grids,
masks, and instance names are unchanged. The [dataset grammar](../arc.ebnf)
now derives the default. The default keeps its quotes: accepted Nucleoid takes
only a literal as a parameter default and rejects the bare `tag: str = l9100`
with `SyntaxError`, so a quote-free spelling would need a NUC.

No NUC was requested, so no proposal strategy was selected and strategy
learning did not apply. No solver run has measured this version, so its
difference is unknown, not zero.

### Kind instead of tag

On 24-Nov-2026, at the user's request, the property that names the object's
geometry is called `kind` instead of `tag`. It acts as a child class that the
rules assign declaratively, since Nucleoid never converts an instance to
another class. The class takes `kind: str = 'l9100'` and stores it with
`this.kind is kind`, and its rules move instances to the kind `l7511` with
`$Obj.kind is`. Every snapshot's `tag` key is now `kind`, and every value is
unchanged.

Offline, with the accepted runtime at `9dac162` (last runtime change
`fda179e`), all 5 input and 5 output snapshots of the 5 pairs replay unchanged
apart from that key, and the old and new datasets replay alike. The dataset
differs from the old one only in its 14 uses of the name, byte for byte.

No NUC was requested, so no proposal strategy was selected and strategy
learning did not apply. No solver run has measured this version, so its
difference is unknown, not zero.

### Kind guards and unknown use case

On 27-Nov-2026, at the user's request, every instruction dataset took the
pattern of `dataset.27a28665.json`. The class default is now
`kind: str = 'default'`, which names no geometry, and every implementation
passes its object's kind, here `kind=l9100`, the old default. Every rule now
transforms only that kind:

```nuc
if $Obj.kind is l9100:
    $Obj.kind is l7511
    $Obj.height is $Obj.height@first * 2
    $Obj.volume is $Obj.volume@first * 2
```

At the user's request the guard reads the live kind, which gives the same states
although the rules change the kind. Rules that share a guard sit in one
`if` block, because a class-level `if` replaces an earlier one with the same
condition text. An object of any other kind, `unknown`, `default`, or an
invented one, matches no rule and keeps its input state, so the dataset needs no
rule of its own for it.

The dataset also ends with one synthesized use case, a new pair after its last
pair: a 3 by 3 object of 5 cells in colors 5, 7 and 9 at x 0, y 0 on a 3 by 3
canvas, at orientation 0, constructed as `objd025b1701492 is Obj(x=0, y=0,
width=3, height=3, orientation=0, volume=5, kind=unknown)`. Its output state
equals its input state.

Every existing snapshot keeps its value. The arc-dataset worker regenerated them
with the accepted runtime that `a880e06d` carries, which writes `kind` right
after `id`, where the rename from `tag` on 24-Nov-2026 had left it in `tag`'s
place; the caller replayed every snapshot offline on the same runtime. The
[dataset grammar](../arc.ebnf) lost the `=` assignment and the nullish
coalescing, which no dataset uses any more. No NUC was requested, so no proposal
strategy was selected, and no solver run has measured this version, so its
difference is unknown, not zero.

### Object and o names

On 27-Nov-2026, at the user's request, the class is called `Object` instead of
`Obj`, and every instance name starts with `o` instead of `obj`, so
`obj54b166493c46` is now `o54b166493c46`. Class references read `$Object`, and
the solver's state queries read `Object[:]`; the sections above keep the
spelling of their time. Every snapshot replays with the new names, with no other
change, and the [dataset grammar](../arc.ebnf) names no class, so it is
unchanged.

### Kind first

On 27-Nov-2026, at the user's request, `kind` moved to the front. The class
takes `kind: str = 'default'` as its first parameter, before the standard
entries `x`, `y`, `width`, `height`, `orientation`, and `volume`, and its body
sets `this.kind is kind` first, while every implementation passes its kind
first, as in
`o54b166493c46 is Object(kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=9)`.
Every snapshot replays unchanged, because the runtime orders a state's keys by
name and every implementation names its arguments.

### Kinds never change

On 27-Nov-2026, at the user's request, no rule changes `kind` any more. The
statement `$Object.kind is l7511` left the `if $Object.kind is l9100:` block, so
each block keeps its input kind, `l9100`, in its output state, and the guard
reads the live kind, which never changes. The rules now read:

```nuc
if $Object.kind is l9100:
    $Object.height is $Object.height@first * 2
    $Object.volume is $Object.volume@first * 2
```

An offline replay on the accepted runtime reproduces every stored state except
`kind`: each instance's `output_value.kind` now equals its `input_value.kind`,
and no other value changed. No NUC was requested, so no proposal strategy was
selected, and no solver run has measured this version, so its difference is
unknown, not zero.

### Unknown use case removed

On 28-Nov-2026, at the user's request, the synthesized use case left the
dataset, because not every dataset needs one. Its pair, which
[Kind guards and unknown use case](#kind-guards-and-unknown-use-case)
describes, held one object of kind `unknown`, `od025b1701492`; no rule names
`unknown`, so its output only repeated its input. The dataset again holds the
puzzle's original pairs alone, its 4 training pairs and its test pair, with 5
instances. Every remaining pair, instance, snapshot, and rule is unchanged byte
for byte, and [`dataset.pdf`](../dataset.pdf) was regenerated. The
[dataset grammar](../arc.ebnf) is unchanged, because the remaining
implementations use every form that the use case's did. Only
`dataset.27a28665.json` keeps one, because a rule of its own,
`if $Object.kind is unknown:`, gives that use case's point color 0. No NUC was
requested, so no proposal strategy was selected, and no solver run has measured
this version, so its difference is unknown, not zero.

### Grid first

On 29-Nov-2026, at the user's request, the class takes `grid` first, before
`kind`: the object's input cells, its input mask cropped to its nonzero
bounding box, with `0` where the box holds no cell of the object. Its body
sets `this.grid is grid` first, and every implementation passes its object's
grid first, as in
`o54b166493c46 is Object(grid=[[9, 1, 4], [9, 1, 4], [2, 1, 1]], kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=9)`.
No rule reads or assigns `grid`, so every output state keeps its object's
input grid. All 5 implementations gained `grid`, and every snapshot replays
with the added `grid` and no other change.
Its grids need no change to the [dataset grammar](../arc.ebnf), which now
allows a list literal with one item for other datasets' one-row and
one-column grids.
No solver run has measured the change, so its difference is unknown, not
zero.

### Validation rule

On 2-Dec-2026, at the user's request ("Add validation rule and if fails throw
error in each dataset, but try to make it more declarative"), the declarations
open with a validation rule, which throws when an object, whatever its kind,
breaks the assumption that the rules make:

```nuc
if $Object.y + $Object.height@first is not canvas_height:
    throw 'Object grid {{$Object.grid}} does not reach the bottom edge of the canvas'
```

It holds every block to the bottom edge of its canvas: the rule below doubles
its height, and the mirrored copy lies against the input's bottom edge only
when the block reaches it. It reads the input height with `@first`, because
that rule doubles it. A block that stops short of the edge runs the body,
`throw 'Object grid {{$Object.grid}} does not reach the bottom edge of the canvas'`,
and stops the run. Every block of the dataset fills its 3 by 3 canvas, so the
rule throws for none of them, and every snapshot is unchanged. An offline
replay with the rule in place reproduced all 5 stored output states. The first
training implementation with `height=2` stops the program with
`Object grid [[9,1,4],[9,1,4],[2,1,1]] does not reach the bottom edge of the canvas`,
along with the line and column of that implementation. The rule also held when
every object of every pair was moved one cell right and down and turned a
quarter turn, as synthesis does, and encoded from its own cells. The
[dataset grammar](../arc.ebnf) already derived it. The message and the class
default `'default'` are the dataset's only quotes; its spaces and braces leave
no bare-word spelling, so no quote-free NUC was started.
[`dataset.pdf`](../dataset.pdf) was regenerated. No solver run has measured
this version, so its difference is unknown, not zero.

On 22-Dec-2026, the bottom-edge check kept its original condition. Its
exception now identifies the block by ID instead of printing its grid.

Later on 22-Dec-2026, at the user's request ("Not every dataset needs to have
validation throws and error like throwing clean up dataset and only leave or
impliment if validation is logical"), the validation rules of all datasets
were reviewed, and this one stays unchanged, because it is logical: the rule
doubles a block's height, and the doubled block is the block above its mirror
image only when the block reaches the bottom edge of the canvas. A correctly
measured block can stop short of that edge. The review removed the rule from
twenty-one of the 34 datasets and trimmed three, so the few-shot context no
longer shows a validation rule in every dataset; the
[README](../README.md#instruction-datasets) says when a dataset has one. In an
offline probe, a block two rows tall on a canvas of three threw the rule's
message with the object's ID, and the rule held again for every object of
every pair moved one cell right and down and turned a quarter turn, as
synthesis does. The dataset itself did not change, and no solver run has
measured the reviewed set, so its difference is unknown, not zero.

## Runs

| Date | Command | Dataset version | Runtime | Exit status | Difference | Elapsed |
| --- | --- | --- | --- | --- | --- | --- |
| 8-Nov-2026 13:39 UTC | `bun start 6fa7a44f` | 1, SHA-256 letters | Accepted runtime at `11443aa` (last runtime change `34bbba0`), local | 0 | 0 | 2m 48.7s |

`/arc-purposal` ran `bun start 6fa7a44f` once from `arc/`, with a 30-minute
limit and `NUCLEOID_EXECUTABLE` unset, after `bun install --frozen-lockfile`
reported no changes. The setup was:

- **Runtime:** the primary checkout's debug runtime (`nucleoid 1.0.0`),
  current with `cargo build` at `11443aa`. Its sources last changed in
  `34bbba0`, "NUC 90 Enum Declarations".
- **Solver:** the one committed at `11443aa`, with only its default puzzle
  changed.
- **Model:** the committed `qwen/qwen3.8-27b`, pinned to the `deepinfra/bf16`
  provider with fallbacks and caching off. Each of the run's 17 model
  requests reported 0 cached input tokens.
- **Few-shot context:** `--only-puzzle-dataset` was off, so the calls that
  send few-shot examples held all 31 instruction datasets. This dataset's
  annotated test pair was among them, as the ARC instructions intend while
  the datasets are prepared as few-shot examples.

The run ended in an exact match, exit status 0 and difference 0, in 2m 48.7s
by the solver's own report. The runner recorded the process from 13:39:29.1
to 13:42:18.4 UTC. Its error log holds only bun's command line. The run wrote
`logs/6fa7a44f.log.json`, which Git ignores, as it ended. The runtime's hash
and every instruction dataset's hash were the same before and after the run.
No commit reached the primary checkout or the remote during it. The
invocation authorizes one run, so none was repeated.

`bun run typecheck` and `bun run lint` passed with the new default after the
run. The puzzle joined the **ARC Benchmark** workflow with this dataset, so
no workflow run is recorded yet.

No run has measured the count-ranked version of 8-Nov-2026. The user chose
offline verification for it, so its difference is unknown, not zero.

## Open items

- **Messages are not JSON-only.** Carried over from
  [ARC-NUC-6d0aefbc](ARC-NUC-6d0aefbc.md) and earlier records. The messages
  that `src/lib/llm.ts`, `src/analyzer.ts`, and `src/visualizer.ts` build
  wrap JSON in text labels such as `control_id:`, `few_shot_examples:`,
  `train_dataset:`, and `json_format:`, while the ARC instructions require
  every message to parse as one JSON document. It remains an open question
  for the user. This dataset does not depend on it.
- **The arc-dataset profile is out of date.** It still lists the six
  instance fields that `d0e3eed` removed (`input_x`, `output_x`, `input_y`,
  `output_y`, `input_orientation`, and `output_orientation`). It still asks
  for `#` comment lines in every implementation, which `ac49bb3` removed. It
  still labels symmetric or unrotated shapes 0, where the README's
  convention labels each shape by the direction it points. Parts of
  `arc/README.md` still describe the removed fields and the shared
  orientation comment line. The caller briefed the worker on all of these
  explicitly. Updating the profile and the README is the user's call.
- **Count-ranked version withdrawn.** No solver run measured the relettered
  version before the user reverted the letters on 8-Nov-2026. The dataset
  writes its colors as numbers, as the solver sends this puzzle's own grids,
  and no solver run has measured that version either, so its difference is
  unknown.
- **The `is` assignment version is unmeasured.** No solver run has used the
  8-Nov-2026 version with `is` assignments and bare words, so its effect on
  this puzzle's result is unknown. Every run's few-shot context now shows bare
  words beside quoted strings, and a word reads as its text only as a whole
  value: a model that writes one inside a larger value, such as
  `$Obj.fill_color is A if $Obj.symmetric else C`, gets a `ReferenceError`.
- **The kind-guard version is unmeasured.** No solver run has measured the
  27-Nov-2026 version with kind guards and its unknown use case, so its effect
  on this puzzle's result is unknown.
- **The version without the use case is unmeasured.** No solver run has
  measured the 28-Nov-2026 version, so whether dropping the use case changes
  this puzzle's result is unknown.
- **The validation version is unmeasured.** No solver run has measured the
  2-Dec-2026 version or its 22-Dec-2026 revisions, so whether its validation
  rule changes this puzzle's result, or ever stops one of its runs, is
  unknown.
  - A run needs a runtime from `73877d08` on, which holds NUC 187, so that the
    message shows the object's ID.
  - Since 22-Dec-2026 thirteen of the 34 datasets have a validation rule, this
    one among them, and the others have none, so a run's few-shot context
    shows one only where a transformation depends on an assumption, and the
    model may write its own. The solver catches a thrown error in learning and
    prediction, where the attempt fails and retries, and in synthesis, where
    it does not retry: a rule that a moved and turned copy breaks, for example
    because the model encodes the copy inconsistently, drops that synthesized
    pair, and synthesis continues with the next one. This dataset's own rule
    holds for every consistently encoded copy.
