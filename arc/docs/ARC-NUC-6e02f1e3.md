# ARC-NUC-6e02f1e3 -- Color Diversity Lines

Progress record for ARC training puzzle `6e02f1e3`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/6e02f1e3.json`](../data/training/6e02f1e3.json) |
| Instruction dataset | [`dataset.6e02f1e3.json`](../dataset/dataset.6e02f1e3.json): the puzzle's 5 original training pairs and its test pair, 6 mosaic instances, one per pair; committed with this record. An earlier invocation the same day verified a different model offline and did not publish it. On 6-Nov-2026 its orientation guard was respelled with `is`; shared orientation comment added on 6-Nov-2026; descriptive `implementation` comments added on 7-Nov-2026; colors written as letters on 8-Nov-2026; respelled on 8-Nov-2026 with the `is` assignments of NUC 93 and bare words, every snapshot unchanged; colors written as numbers again on 8-Nov-2026; `volume` added as the sixth standard entry on 17-Nov-2026; since 27-Nov-2026 every rule is guarded by kind; since 27-Nov-2026 no rule changes `kind`, so every output keeps its input kind; one synthesized use case of kind `unknown` followed the last pair from 27-Nov-2026 until the user removed it on 28-Nov-2026 |
| Output canvas | `EXACT`, inferred from the training pairs |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the accepted `distinct` list query of [NUC 71](../../docs/nuc-0071.md) and the accepted `is` of [NUC 86](../../docs/nuc-0086.md) |
| Solver changes | None; suggested changes await review, not applied; since 8-Nov-2026 every respelled dataset needs `is` assignments, which `src/lib/nucleoid.ts` enabled with `--is-assignment` until `d945213` made them the default; since 17-Nov-2026 `Matrix.locate` measures each object's `volume`, which `object.implementation` receives as `input_volume` |
| Solver runs | 1 local run on 5-Nov-2026, exit 1 before any model call (`OPENROUTER_API_KEY is required`); difference unknown; none of the current version; none of the 8-Nov-2026 `is` version |
| Updated | 22-Dec-2026 |

## Puzzle

Each training input is a completely filled 3 by 3 mosaic. The number of
distinct categorical colors determines the direction of one gray line:
one color produces a horizontal bar across the top, two produce a
northwest-to-southeast diagonal, and three produce a
southwest-to-northeast diagonal. The gray foreground is color 5 and the
output background is color 0. The original 3 by 3 canvas stays intact,
including the two empty rows beneath a horizontal bar, so the model uses
`EXACT`, not `FIT`.

`/arc-purposal` chose this puzzle by default twice on 5-Nov-2026. Both times
it was the first of 381 eligible puzzles: its largest training input or output
matrix has 9 cells, and all its training matrices total 90 cells. `794b24be`
also has a largest matrix of 9 cells, but 180 cells in all. The first
invocation started from `f4cf6803` and published no dataset, so the puzzle
stayed eligible. The second started from `c57cbd6`. Both times the working
tree was clean and the pulls brought in no commits.

## Gestalt overview

- **Whole grid.** A 3 by 3 canvas filled by a mosaic of one, two, or three
  colors; the output is one gray line on the background.
- **Figures.** One figure per grid, the whole mosaic. Its color regions are
  not figures of their own here, since the output line follows none of them.
- **Relations.** Only the mosaic's variety matters: how many distinct colors
  it holds.
- **Change.** The mosaic gives way to one gray line, color 5, across the
  whole canvas: the top row for one color, the diagonal from the top-left
  corner for two, and the diagonal from the bottom-left corner for three.
- **World model.** One object per pair, the whole mosaic, with `parts`
  listing its colors as data; its line is one tag whose orientation gives the
  axis.

## Dataset

Each grid's whole mosaic is one instance of `Obj(x, y, orientation, parts)`,
tagged `l9100`, a single shape, as in `dataset.28bf18c6.json` and
`dataset.3c9b0459.json`. `parts` is the flat list of the mosaic's cell colors
in reading order, as in `dataset.5582e5ca.json`; it is the only descriptive
property, so no input property names the color count or the line. Three
unconditional class-level rules turn the mosaic into its line:

```nuc
$Obj.tag = 'l6074'
$Obj.orientation = {1: 90, 2: 135, 3: 45}[$Obj.parts.distinct().length]
$Obj.fill_color = 5
```

`distinct` keeps each of the mosaic's colors once, so its length is the number
of colors. The object literal states each count's axis once: 90 for the
horizontal top row, 135 for the main diagonal, and 45 for the other diagonal.
The new tag `l6074` names a straight line of cells across the whole canvas,
along the axis its orientation gives, so the rules state no length. Every line's
box starts at the canvas origin, where the mosaic's box starts, so `x` and `y`
stay unchanged. The rules create only `fill_color`, which is absent from input
states. The [README](../README.md#instruction-datasets) describes the dataset in
full.

The worker started from the big picture, the whole mosaic as one figure, and
stayed at that level. It rejected color regions as objects, because the output
line follows none of them. The training pairs alone also fit counting
edge-connected pieces instead of colors, since every training color forms one
piece. The worker counted colors and froze the rules, with their hash, before
it extracted the test pair.

This model differs from the unpublished one below. It uses one line tag whose
orientation gives the axis, where the earlier model used separate bar and
diagonal tags. It drops `bar_width` and `line_length`, which only restated the
canvas width. And it looks the axis up by count in an object literal instead of
indexing a list with the count minus one.

The caller checked the handoff against the declarative, higher-order, and
gestalt requirements and found that it met them: each relation is stated once
over every mosaic, no property restates another, and no rule reaches below the
whole figure. It sent nothing back. Its own replay of the five training pairs
on the accepted runtime passed all 84 checks in 15 Nucleoid runs:

- grids and key order;
- mask shapes, cells, bounding boxes, and merges;
- implementations and orientations;
- input and output snapshots, with the rules declared before and after the
  instance;
- declarations without `#` comments, and instance names unique across all
  datasets.

The worker's own checks also passed, among them `document()` loading the
dataset in filename order.

The worker wrote the dataset, its README paragraph, and the puzzle's entry in
the **ARC puzzle report** workflow's list, its 20th puzzle. The caller made the
puzzle the solver's default in `src/app.ts`, in place of `ed36ccf7`, before
the run.

### Earlier unpublished model

The first invocation on 5-Nov-2026 also started from the entire mosaic as one
pattern with a row-major `parts` list, and verified this declaration set
offline for all six original pairs:

```nuc
class Obj(x: int, y: int, orientation: int, parts: list):
    this.x = x
    this.y = y
    this.orientation = orientation
    this.tag = 'l9100'
    this.parts = parts

$Obj.fill_color = 5
$Obj.orientation = [90, 135, 45][$Obj.parts.distinct().length - 1]

if $Obj.orientation == 90:
    $Obj.tag = 'l3058'
    $Obj.bar_width = canvas_width

if $Obj.orientation == 45 or $Obj.orientation == 135:
    $Obj.tag = 'l8831'
    $Obj.line_length = canvas_width
```

It reused `l3058` for the horizontal bar and proposed `l8831` for a
one-cell-thick diagonal. Its model and evidence stayed in that invocation's
session workspace. No canonical dataset, README paragraph, or reporting-list
entry was created.

### Publication blocker

The first invocation's worker returned `blocked` on the workflow timeout
wording. The arc-dataset profile asks for a job timeout of at least thirty
minutes per listed puzzle plus twenty minutes for setup and reporting, within
GitHub Actions' job limit. Read serially, adding this puzzle to the nineteen
listed would require 620 minutes, beyond the 360-minute hosted job limit.

The workflow already runs the puzzles in batches of `ARC_CONCURRENCY`, 5, and
the README asks for a timeout budget sufficient for all batches. The second
invocation sized the timeout by batch, as the `ed36ccf7` invocation did:
twenty puzzles take four batches of 30 minutes plus 20, or 140 minutes. That
fits the existing 150-minute timeout, so the timeout was left unchanged.

### Standard entries

On 5-Nov-2026, at the user's request, every ARC dataset moved to the standard
object entries `x`, `y`, `width`, `height`, and `orientation`. `width` and
`height` are the column and row counts of the object's input bounding box. An
orientation change alone leaves them unchanged, and a rule changes them only
when the shape itself changes size, reading the input with `@first`. Every
implementation now passes the input box's `width` and `height` after `y`, and
the class and rules read:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, parts: list):
$Obj.tag = 'l6074'
$Obj.orientation = {1: 90, 2: 135, 3: 45}[$Obj.parts.distinct().length]
if $Obj.orientation == 90:
    $Obj.height = 1
$Obj.fill_color = 5
```

One conditional rule sets `$Obj.height = 1` when `$Obj.orientation == 90`,
giving the top-row line its one-row height, while the diagonals stay 3 by 3.
The migration worker regenerated every snapshot with the accepted runtime at
`491512d`, and the caller replayed every pair offline against the unchanged
grids, masks, positions and instance names. No solver run has measured this
version yet.

### Is comparisons

On 6-Nov-2026 the user asked `/arc-purposal` to apply
[NUC 86](../../docs/nuc-0086.md) to the existing datasets where it fits. The
orientation guard now reads with `is`, NUC 86's spelling of `==`, and the
rules read:

```nuc
$Obj.tag = 'l6074'
$Obj.orientation = {1: 90, 2: 135, 3: 45}[$Obj.parts.distinct().length]
if $Obj.orientation is 90:
    $Obj.height = 1
$Obj.fill_color = 5
```

`is` compares exactly as `==` does, with the same loose equality and
precedence, and an `if` header is one of the enclosed positions where NUC 86
reads it as an operator. The right operand is the number 90, not a bare word,
so the condition is the same standing rule as before. Only that header line
changed. The class, the other rules, the grids, masks, positions, instance
names, implementations, and snapshots are as before, and the world model
keeps its level, so the gestalt overview above still holds. Replaying the
rules now needs a runtime at `7096171`, the NUC 86 commit, or later. The
genesis `dataset.line.json`, whose horizontal-line guard this rule mirrors,
was respelled the same way in the same invocation. No NUC was requested, so
no proposal strategy was selected and strategy learning did not apply.

The arc-dataset worker respelled the header in an external staging directory
and regenerated all 12 input and output snapshots with the accepted runtime at
`34d0b19`, which includes NUC 86; each is byte-identical to the previous
version's. The caller's own offline check passed all 27 of its checks on the
staged file and again after integration: the file equals the previous one
with only `==` respelled, its pairs are unchanged, no `==` or `!=` is left in
its declarations, every snapshot replays on that runtime, and the instance
names stay unique across all datasets. `document()` loads it with the other
28 datasets. At the user's choice, no solver run has measured this version.

### Orientation convention

On 6-Nov-2026 the user asked `/arc-purposal` to make `orientation` consistent
across all 29 instruction datasets, with a reference of eight directed 3-cell
lines, each of which points toward its head. Every state now takes the
direction its own shape points, by the convention in the
[README](../README.md#3-extract-instances): a line toward its head or along
its axis, a corner or chevron toward its vertex, and anything else 0, while a
turn adds its angle. Every dataset's first declaration also carries one shared
comment line, directly above its class, that states the convention for the
model:

```nuc
# Orientation is the direction an object points, in degrees clockwise from north (0 up, 90 right, 180 down, 270 left)
```

This dataset's labels already followed the convention, as the labeller
confirmed: each input mosaic is 0, and each output line keeps the value it
already had, 90, 135, or 45, the axis that the convention gives a straight
line without a head. Its README paragraph now cites that shared convention
instead of `dataset.line.json`, whose lines now point toward their endpoints.
Only the comment line changed, so the class, the rules, the grids, masks,
positions, instance names, implementations, and snapshots are as before, and
the gestalt overview above still holds.

The arc-dataset worker made the change in an external staging directory with
the accepted runtime at `d3413e6` (last runtime change `7096171`), and every
snapshot reruns byte for byte on it. The caller's own offline check passed on
the staged file and again after integration: the pairs, grids, masks,
positions, and instance names are as before, every state's orientation matches
the convention's labeller, every snapshot replays on that runtime, and
`document()` loads the dataset with the other 28. No NUC was requested, so no
proposal strategy was selected and strategy learning did not apply. At the
user's choice, no solver run has measured this version.

### Letter colors

On 8-Nov-2026, at the user's request, every instruction dataset started
writing its colors as letters instead of numbers. `0` stays `0`, and every
other color is a letter of `ABCDEFGHI`, ranked by how often it occurs across
all of the dataset's input and output matrices, training and test pairs
together: `A` for the most used, then `B`, and so on, a tie going to the color
read first, as `Matrix.silhouette` ranks one matrix. This dataset writes its
colors as letters ranked by count: 3 as `A`, 4 as `B`, 5 as `C`, and 2 as `D`.
Mapping the letters back reproduces the puzzle's pairs cell for cell.

The pair grids, both instance masks, the implementations, and the snapshots
use those letters, and the class and rules name the same colors by letter.
Only the color literals changed, and the changed declarations now read:

```nuc
$Obj.fill_color = 'C'
```

Every snapshot was regenerated with the accepted runtime at `adc282a` and
equals its earlier snapshot with its colors replaced by their letters, so the
rules behave as before; instance names, positions, sizes, orientations, and
tags are unchanged. `Matrix.silhouette` now also takes letters, so the
orientation call's few-shot crops read exactly as before. No solver run has
measured this version, so its difference is unknown, not zero.

### Is assignments

On 8-Nov-2026 the user asked to apply [NUC 93](../../docs/nuc-0093.md) and
[NUC 86](../../docs/nuc-0086.md) to every dataset in `src/dataset`. Every
assignment in the declarations and implementations now uses `is`, the opt-in
assignment of NUC 93, and a quoted word that was a whole value, or the whole
right operand of an `is` comparison, lost its quotes:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, parts: list):
    this.x is x
    this.y is y
    this.width is width
    this.height is height
    this.orientation is orientation
    this.tag is l9100
    this.parts is parts

$Obj.tag is l6074

$Obj.orientation is {1: 90, 2: 135, 3: 45}[$Obj.parts.distinct().length]

if $Obj.orientation is 90:
    $Obj.height is 1

$Obj.fill_color is C
```

`target is value` builds exactly the syntax tree of `target = value`. A bare
word reads the name of its spelling when one exists and otherwise stores its
own text: in the constructor, `this.x is x` reads the parameter `x`, and no
program of this dataset defines any of `l9100`, `l6074`, and `C`, so those
words read as their own text. Implementations construct their instances with
`is` as well, as in
`objf30b9a69fe75 is Obj(x=0, y=0, width=3, height=3, orientation=0, parts=['D', 'D', 'D', 'A', 'D', 'A', 'A', 'A', 'A'])`,
and keep their quoted keyword arguments, which are not assignments. Only the
spelling changed: the class, the rules' structure, the grids, masks,
positions, instance names, and snapshots are as before, and the world model
keeps its level, so the gestalt overview above still holds.

The rules now need a runtime at `ad45ba4`, the NUC 93 commit, or later, run
with `--is-assignment`, which `src/lib/nucleoid.ts` now passes to every
program; without the flag, `objf30b9a69fe75 is Obj(...)` reads as three
juxtaposed statements and raises `ReferenceError`. Offline, with the accepted
runtime at `4ac649b` (last runtime change `ad45ba4`), the flag reproduced all
6 input and 6 output snapshots of the 6 pairs, both in a direct replay and
through the solver's own `nucleoid.run`, and the previous version reproduced
them with and without the flag. No NUC was requested, so no proposal strategy
was selected and strategy learning did not apply. No solver run has used this
version.

### Number colors

On 8-Nov-2026, at the user's request, the letter colors were reverted, and the
dataset writes every color as its number again, as the puzzle's pairs hold it,
turning `A` back into 3, `B` into 4, `C` into 5, and `D` into 2. The pair
grids, both instance masks, the implementations' `parts` arguments, and the
snapshots hold numbers. The changed declarations now read:

```nuc
$Obj.fill_color is 5
```

The `is` assignments and bare words of the previous section are unchanged.
Offline, with the accepted runtime at `1a41ca7` (last runtime change
`f463d94`), all 6 input and 6 output snapshots of the 6 pairs replay, each
equal to its letter snapshot with every letter read as its number. The pair
grids equal the puzzle's pairs cell for cell, and the grids, masks, and
snapshots are again those of the version before the letters.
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
class Obj(x: int, y: int, width: int, height: int, orientation: int, volume: int, parts: list):
objf30b9a69fe75 is Obj(x=0, y=0, width=3, height=3, orientation=0, volume=9, parts=[2, 2, 2, 3, 2, 3, 3, 3, 3])
```

No rule reads or changes `volume`, so each output state keeps its input volume.
Offline, with the accepted runtime at `16ae8c2` (last runtime change
`1612d6c`), all 6 input and 6 output snapshots of the 6 pairs replay, each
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
class Obj(x: int, y: int, width: int, height: int, orientation: int, volume: int, tag: str = 'l9100', parts: list):
```

No implementation passes `tag`, so every instance takes the default and its
input state still has the tag `l9100`. Offline, with the accepted runtime at
`82fd893` (last runtime change `28eb973`), all 6 input and 6 output snapshots
of the 6 pairs replay unchanged, and the declarations, implementations, grids,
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
`this.kind is kind`, and its rules move instances to the kind `l6074` with
`$Obj.kind is`. Every snapshot's `tag` key is now `kind`, and every value is
unchanged.

Offline, with the accepted runtime at `9dac162` (last runtime change
`fda179e`), all 6 input and 6 output snapshots of the 6 pairs replay unchanged
apart from that key, and the old and new datasets replay alike. The dataset
differs from the old one only in its 16 uses of the name, byte for byte.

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
    $Obj.kind is l6074
    $Obj.orientation is {1: 90, 2: 135, 3: 45}[$Obj.parts.distinct().length]
    $Obj.fill_color is 5
    $Obj.volume is max of [$Obj.width, $Obj.height]

if $Obj.kind@first is l9100 and $Obj.orientation is 90:
    $Obj.height is 1
```

At the user's request the first guard reads the live kind, which gives the same
states although its block changes the kind. Rules that share a guard sit in one
`if` block, because a class-level `if` replaces an earlier one with the same
condition text. An object of any other kind, `unknown`, `default`, or an
invented one, matches no rule and keeps its input state, so the dataset needs no
rule of its own for it.

Its second guard keeps `@first`, because on the live kind it would never fire:
the kind is already `l6074` when the orientation turns 90.

The dataset also ends with one synthesized use case, a new pair after its last
pair: a 3 by 3 object of 7 cells in colors 2, 3 and 4 at x 0, y 0 on a 3 by 3
canvas, at orientation 0, constructed as `obj75c19d1f341f is Obj(x=0, y=0,
width=3, height=3, orientation=0, volume=7, kind=unknown, parts=[2, 2, 2, 3, 4,
4, 4])`. Its output state equals its input state.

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
`objf30b9a69fe75` is now `of30b9a69fe75`. Class references read `$Object`, and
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
`of30b9a69fe75 is Object(kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=9, parts=[2, 2, 2, 3, 2, 3, 3, 3, 3])`.
Every snapshot replays unchanged, because the runtime orders a state's keys by
name and every implementation names its arguments.

### Kinds never change

On 27-Nov-2026, at the user's request, no rule changes `kind` any more. The
statement `$Object.kind is l6074` left the `if $Object.kind is l9100:` block, so
each mosaic keeps its input kind, `l9100`, in its output state, and the guard
reads the live kind, which never changes. Its second guard,
`if $Object.kind@first is l9100 and $Object.orientation is 90:`, now reads the
live kind too, `if $Object.kind is l9100 and $Object.orientation is 90:`,
because the kind no longer turns `l6074` before the orientation turns 90. The
rules now read:

```nuc
if $Object.kind is l9100:
    $Object.orientation is {1: 90, 2: 135, 3: 45}[$Object.parts.distinct().length]
    $Object.fill_color is 5
    $Object.volume is max of [$Object.width, $Object.height]

if $Object.kind is l9100 and $Object.orientation is 90:
    $Object.height is 1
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
describes, held one object of kind `unknown`, `o75c19d1f341f`; no rule names
`unknown`, so its output only repeated its input. The dataset again holds the
puzzle's original pairs alone, its 5 training pairs and its test pair, with 6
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
`of30b9a69fe75 is Object(grid=[[2, 2, 2], [3, 2, 3], [3, 3, 3]], kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=9, parts=[2, 2, 2, 3, 2, 3, 3, 3, 3])`.
No rule reads or assigns `grid`, so every output state keeps its object's
input grid. All 6 implementations gained `grid`, and every snapshot replays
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
if $Object.parts is not [cell for cell in $Object.grid.flat() if cell is not 0]:
    throw 'Object parts {{$Object.parts}} are not the nonzero cells of grid {{$Object.grid}}'
```

It holds every mosaic's `parts`, the list that its color-count rule reads, to
the nonzero cells of its grid in reading order: the list comprehension of
[NUC 92](../../docs/nuc-0092.md) builds that list from the grid, and `is not`
compares the two lists by their contents. A mosaic whose `parts` leave out,
add, or reorder a cell runs the body,
`throw 'Object parts {{$Object.parts}} are not the nonzero cells of grid {{$Object.grid}}'`,
and stops the run. Every mosaic of the dataset lists its nine cells, so the
rule throws for none of them, and every snapshot is unchanged. An offline
replay with the rule in place reproduced all 6 stored output states. The first
training implementation with a `0` added to its `parts` stops the program with
`Object parts [2,2,2,3,2,3,3,3,3,0] are not the nonzero cells of grid [[2,2,2],[3,2,3],[3,3,3]]`,
along with the line and column of that implementation. The rule also held when
every object of every pair was moved one cell right and down and turned a
quarter turn, as synthesis does, and encoded from its own cells. For it, the
[dataset grammar](../arc.ebnf) gained the list comprehension, which reserves
`for`, and messages with several interpolations. The message and the class
default `'default'` are the dataset's only quotes; its spaces and braces leave
no bare-word spelling, so no quote-free NUC was started.
[`dataset.pdf`](../dataset.pdf) was regenerated. No solver run has measured
this version, so its difference is unknown, not zero.

On 22-Dec-2026, validation changed to require a nonempty `parts` list
matching the input mosaic's volume. It reports the mosaic's ID instead of
comparing or printing individual cells.

Later on 22-Dec-2026, at the user's request ("Not every dataset needs to have
validation throws and error like throwing clean up dataset and only leave or
impliment if validation is logical"), the rule kept only the half that can
fail:

```nuc
if $Object.parts.length is not $Object.volume@first:
    throw 'Object {{$Object.id}} must have one part per input cell'
```

The dropped half, `$Object.volume@first < 1`, could never fail: the solver
measures an object's volume from its cells, and an object has at least one.
The kept half is logical, because the line's orientation follows the number of
distinct colors in `parts`, a list that the model writes and the solver cannot
measure as it measures `volume`: a list with a part too few or too many could
change that number without any error. The message now names what is required.
No other rule, implementation, mask or stored state changed: an offline replay
reproduced the stored input and output states of all 6 instances, a mosaic of
volume 9 with eight parts threw the new message with its ID, and the rule held
again for every object of every pair moved one cell right and down and turned
a quarter turn, as synthesis does. The [dataset grammar](../arc.ebnf) is
unchanged, because every form in it still has a dataset that uses it, and
[`dataset.pdf`](../dataset.pdf) was regenerated. No solver run has measured
this version, so its difference is unknown, not zero.

## Runs

| Date | Dataset version | Runtime | Exit status | Difference | Elapsed |
| --- | --- | --- | --- | --- | --- |
| 5-Nov-2026 09:37 UTC | 1, one mosaic per object | Accepted `c57cbd6`, local | 1 | Unknown: `Error: OPENROUTER_API_KEY is required` | 0.5s |

The first invocation on 5-Nov-2026 started no run, because its dataset handoff
was blocked. It left the solver's default at `ed36ccf7`.

The run was `bun start 6e02f1e3` from `arc/`, run once by `/arc-purposal` with
a 30-minute limit and `NUCLEOID_EXECUTABLE` unset. Before it,
`bun install --frozen-lockfile` reported no changes. It used the primary
checkout's debug runtime (`nucleoid 1.0.0`), built with `cargo build` at
`c57cbd6`, and the committed solver at `c57cbd6` with only its default puzzle
changed.

The run stopped in the analyzer's first model call, `analyzer.declarations`,
where `src/lib/openrouter.ts` raised `OPENROUTER_API_KEY is required`. That was
before any model request, prediction, or score, so the difference is unknown,
not zero. The solver wrote no `logs/6e02f1e3.log.json` and reported no elapsed
time. The elapsed time is the process's run, from 09:37:48.5 to 09:37:49.0 UTC.

The runtime, the dataset, and `src/app.ts` had the same hashes before and after
the run. The invocation authorizes one run, so none was repeated. The puzzle
has not yet been in an **ARC puzzle report** workflow run.

No solver run has measured any version of this dataset: the one run stopped
before its first model request, and the user chose offline verification for
the `is` version of 6-Nov-2026. The difference is unknown, not zero.

None of these runs measured the orientation version of 6-Nov-2026: the user
chose offline verification for the batch, so its difference is unknown, not
zero.

## Open items

- **No model credential.** As in the runs of
  [ed36ccf7](ARC-NUC-ed36ccf7.md), [25d8a9c8](ARC-NUC-25d8a9c8.md),
  [25ff71a9](ARC-NUC-25ff71a9.md), and [3c9b0459](ARC-NUC-3c9b0459.md), the
  solver process had no `OPENROUTER_API_KEY` value, so it stopped before its
  first model request. Measuring this dataset takes a separately authorized
  run with the credential in the process environment. No environment file or
  credential was read.
- **A run would see the answer.** Resolved on 6-Nov-2026: the user decided
  this is intended, because the datasets are being prepared as few-shot
  examples and runs at this stage are not yet held-out tests. The ARC
  instructions now say so, and the suggested change to keep the running
  puzzle's test pairs out of `document(puzzle_id)` is withdrawn.
  `src/lib/llm.ts` sends `dataset.document(puzzle_id)` as few-shot context,
  and `src/dataset/dataset.ts` discards `puzzle_id`. Any run of this puzzle
  therefore holds this dataset's annotated test pair in its prompts, expected
  output included, and an exact match would not show that the rule was
  inferred from the training pairs.
- **Messages are not JSON-only.** `src/lib/llm.ts`, `src/analyzer.ts`, and
  `src/visualizer.ts` still wrap JSON in text labels such as `few_shot:` and
  `control_id:`, while the ARC instructions require every message to parse as
  one JSON document. Suggested, not applied: build each message with
  `JSON.stringify` of one data object.
- **Lint fails on untouched solver files.** At `c57cbd6`, `bun run lint`
  reports 28 `prettier/prettier` errors, 4 in `src/analyzer.ts` and 24 in
  `src/visualizer.ts`, which this invocation did not change. `src/app.ts`
  lints clean with the new default, and `bun run typecheck` passes.
  Suggested, not applied: reformat both files with Prettier, a
  formatting-only change.
- **Workflow timeout wording.** Resolved on 6-Nov-2026: at the user's request,
  the arc-dataset profile now asks for the batch budget the workflow needs,
  `ceil(listed puzzles / ARC_CONCURRENCY) * 30 + 20` minutes, within GitHub
  Actions' 360-minute job limit. The workflow's 150-minute timeout covers its
  20 listed puzzles.
- **The `is` version is unmeasured.** No solver run, local or in the
  **ARC Benchmark** workflow, has used the version of 6-Nov-2026. Its snapshots
  are unchanged, but every run's few-shot context now shows `is` in
  conditions. NUC 86 reads `is` as an operator only in enclosed positions, so a
  model that copies it straight into an assignment value, such as
  `$Obj.flag = $Obj.orientation is 90`, gets `is` read as a name and a
  `ReferenceError`. A dispatched **ARC Benchmark** run would measure the
  effect.
- **Orientation version unmeasured.** No solver run has measured the
  6-Nov-2026 orientation version, so whether consistent orientation labels
  change this puzzle's result is unknown.
- **Letter version withdrawn.** No solver run measured the 8-Nov-2026 letter
  version before the user reverted it the same day. The dataset writes its
  colors as numbers again, as the solver sends this puzzle's own grids, and
  no solver run has measured that version either, so its difference is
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
