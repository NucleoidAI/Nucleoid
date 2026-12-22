# ARC-NUC-c8f0f002 -- Color-7 Regions Turn Gray

Progress record for ARC training puzzle `c8f0f002`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/c8f0f002.json`](../data/training/c8f0f002.json) |
| Instruction dataset | [`dataset.c8f0f002.json`](../dataset/dataset.c8f0f002.json): the puzzle's 3 original training pairs and its test pair, 12 color-region instances, 3 in each pair; committed with this record; condition respelled with `is` later on 6-Nov-2026; shared orientation comment added on 6-Nov-2026; descriptive `implementation` comments added on 7-Nov-2026; colors written as letters on 8-Nov-2026; respelled on 8-Nov-2026 with the `is` assignments of NUC 93 and bare words, every snapshot unchanged; colors written as numbers again on 8-Nov-2026; `volume` added as the sixth standard entry on 17-Nov-2026; since 27-Nov-2026 every rule is guarded by kind; one synthesized use case of kind `unknown` followed the last pair from 27-Nov-2026 until the user removed it on 28-Nov-2026; since later that day, at the user's request, one synthesized use case of kind `unknown`, a region of color 3, which no pair shows, follows the last pair, so the dataset holds 13 color-region instances; at the user's request that object is not drawn: `if $Object.kind is unknown:` gives it `volume` 0, so the use case's output is empty |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rule uses the class-level `@first` anchor of [NUC 55](../../docs/nuc-0055.md), built on the state versions of [NUC 53](../../docs/nuc-0053.md), and the accepted `is` of [NUC 86](../../docs/nuc-0086.md) |
| Solver changes | None applied or suggested; the JSON-only message question carried over from earlier records stays open; since 8-Nov-2026 every respelled dataset needs `is` assignments, which `src/lib/nucleoid.ts` enabled with `--is-assignment` until `d945213` made them the default; since 17-Nov-2026 `Matrix.locate` measures each object's `volume`, which `object.implementation` receives as `input_volume` |
| Solver runs | 1 local run on 6-Nov-2026: exit 0, difference 0, before the `is` respelling; none of the current version; none of the 8-Nov-2026 `is` version |
| Updated | 22-Dec-2026 |

## Puzzle

Each training input is a canvas of 3 rows, 6, 4, and 5 columns wide in the
three training pairs, filled edge to edge by a mosaic of colors 1, 7, and 8,
with no background cell of color 0. The output keeps the canvas and every
color-1 and color-8 cell, and turns every color-7 cell gray, color 5, which no
training input holds. The color decides, not the count or the shape: color 7
has the most cells in the first and second training pairs, 7 of 18 and 6 of
12, and the fewest in the third, 4 of 15, and in every training input it lies
in two or three separate edge-connected pieces, all of which turn gray. The
output keeps the input's canvas, so the dataset is `EXACT`; with no zero cell
to crop, `FIT` would frame the same grids.

`/arc-purposal` chose this puzzle by default: among the 375 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset, its
largest training matrix has the fewest cells, 18, with 90 cells in all its
training matrices. Four other puzzles also have an 18-cell largest matrix,
`6d0aefbc` and `6fa7a44f` with 108 cells in all and `dae9d2b5` and
`fafffa47` with 135, so `c8f0f002` came first on total cells, as
[ARC-NUC-c9e6f938](ARC-NUC-c9e6f938.md) anticipated.

## Gestalt overview

- **Whole grid.** A small canvas, 3 rows by 4 to 6 columns, filled by a
  mosaic of three colors, 1, 7, and 8, with no background cell; the output is
  the same mosaic with gray, color 5, wherever color 7 was.
- **Figures.** The mosaic first, then its color regions: all the cells of one
  color form one group, whether or not they touch. The color-7 region lies in
  two or three edge-connected pieces in every training input, one of them a
  single cell in the bottom-left corner of the first.
- **Relations.** None decides the change. The three regions tile the canvas
  without overlapping, and the color-7 region is the largest in the first two
  training pairs and the smallest in the third, so neither size nor rank
  matters.
- **Change.** The whole color-7 region turns gray, every piece of it, while
  the color-1 and color-8 regions keep their colors. Nothing moves, turns, or
  changes size, and the canvas stays the same.
- **World model.** One object per color region, one level below the whole
  mosaic, as in `dataset.9565186b.json`. The mosaic does not change as one:
  only its color-7 cells turn gray, which a single mosaic object could state
  only cell by cell, through a list of its cells' colors. The regions are
  still whole figures, and no piece or cell is modeled on its own.

## Dataset

The single dataset holds the three original training pairs in source order,
followed at the same level by the puzzle's test pair, which the same rule
annotates. Each object is one color region, all the cells of one color
whether or not they touch, as in `dataset.9565186b.json` and
`dataset.d631b094.json`: an instance of `Obj(x, y, width, height,
orientation, color)` whose initial tag `l9100` is a single shape. `color` is
its only descriptive property, as in `dataset.0d3d703e.json`; the class has
no cell count, parts list, output color, canvas size, or matrix of cells, so
no input property names the output color. One conditional class-level rule
turns the color-7 region gray:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, color: int):
if $Obj.color@first == 7:
    $Obj.color = 5
```

The condition reads the region's input color through the `@first` anchor,
because the body rewrites `color` itself, as `dataset.0d3d703e.json` reads
`$Obj.color@first`. A region of another color fails the condition and keeps
its color, so the rule states only the change. It creates no property and
leaves `x`, `y`, `width`, `height`, `orientation`, and the tag unchanged, so a
gray region's output state differs from its input state only in `color`; 3 of
the 9 training regions turn gray, one per pair. Each region's change depends
on its own color alone, and no relation between regions decides it, so no
population operation appears. The declarations carry no `#` comments. The
[README](../README.md#instruction-datasets) describes the dataset in full.

The worker started from the big picture, each grid as one whole mosaic, the
figure seen first in `dataset.3c9b0459.json` and `dataset.74dd1130.json`.
That fell short because the mosaic does not change as one, so the model went
one level down, to the color regions the mosaic is made of. The training
pairs also fit edge-connected pieces, 6, 7, and 8 in the three training
inputs, because the rule reads only a piece's color, and they fit turning
gray every region that is neither color 1 nor color 8, because every
training grid holds the same three colors. The worker took each color as one
region, the unit in which every output changes, and named the one color that
changes. A conditional expression,
`5 if $Obj.color@first == 7 else $Obj.color@first`, gave the same states but
restates every other region's color, and a live condition,
`if $Obj.color == 7`, gave them too but reads the color its own body
rewrites. The worker kept the anchored conditional, which also gives the same
states when it is declared after the instances. It fixed the rule from the
training pairs before it read the test pair and reported that the same rule
reproduces it.

The caller checked the handoff against the declarative, higher-order, and
gestalt requirements, found that it met them, and sent nothing back. It
reran the worker's offline check from its own copy on the accepted runtime,
printing only each check's name and result, and all 238 checks passed:

- the file parses, with the datasets' top-level, pair, and instance keys in
  their order and their layout;
- the 3 training pairs and the test pair keep their original grids, in
  order;
- every mask keeps its pair's full canvas, holds only its grid's cells
  without overlap, and matches its x/y fields and box, and the masks merge
  back into each grid;
- each output mask is its input region recolored by its output state, and
  the composed outputs reproduce every original output under `EXACT`;
- every implementation names the region's box, orientation, and color, and
  every input and output snapshot reruns exactly;
- the 12 instance names are well formed and unique across all datasets.

`document()` includes the dataset as the 20th of the 29 JSON instruction
datasets, in filename order, and among the 5 it sends with
`only_puzzle_dataset`. `bun install --frozen-lockfile` reported no changes,
and `bun run typecheck` and `bun run lint` passed with the new default.

The worker wrote the dataset, its README paragraph, in filename order after
the `dataset.a9f96cdd.json` paragraph, and the puzzle's entry in the
**ARC Benchmark** workflow's `ARC_PUZZLES` list, its 26th puzzle, which runs
as its own matrix job. The caller made the puzzle the solver's default in
`src/app.ts`, in place of `c9e6f938`, before the run.

### Is comparisons

Later on 6-Nov-2026 the user asked `/arc-purposal` to apply
[NUC 86](../../docs/nuc-0086.md) to the existing datasets where it fits. The
condition now reads with `is`, NUC 86's spelling of `==`:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, color: int):
if $Obj.color@first is 7:
    $Obj.color = 5
```

`is` compares exactly as `==` does, with the same loose equality and
precedence, and an `if` header is one of the enclosed positions where NUC 86
reads it as an operator. Its left operand, the anchored `$Obj.color@first`,
is a complete operand, and its right operand is the number 7, not a bare
word, so the condition is the same standing rule as before. Only that header
line changed. The class, the body, the grids, masks, positions, instance
names, implementations, and snapshots are as before, and the world model
keeps its level, so the gestalt overview above still holds. Replaying the
rule now needs a runtime at `7096171`, the NUC 86 commit, or later. The
README paragraph spells the rejected conditional expression with `is` too,
so the two formulations still differ only in structure. No NUC was
requested, so no proposal strategy was selected and strategy learning did
not apply.

The arc-dataset worker respelled the header in an external staging directory
and regenerated all 24 input and output snapshots with the accepted runtime at
`34d0b19`, which includes NUC 86; each is byte-identical to the previous
version's. The caller's own offline check passed all 37 of its checks on the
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
confirmed: each region has no direction, so both states are 0. Only the
comment line changed, so the class, the rules, the grids, masks, positions,
instance names, implementations, and snapshots are as before, and the gestalt
overview above still holds.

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
colors as letters ranked by count: 1 as `A`, 8 as `B`, 7 as `C`, and 5 as `D`.
Mapping the letters back reproduces the puzzle's pairs cell for cell.

The pair grids, both instance masks, the implementations, and the snapshots
use those letters, and the class and rules name the same colors by letter.
Only the color literals changed, and the changed declarations now read:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, color: str):
if $Obj.color@first is 'C':
    $Obj.color = 'D'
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
class Obj(x: int, y: int, width: int, height: int, orientation: int, color: str):
    this.x is x
    this.y is y
    this.width is width
    this.height is height
    this.orientation is orientation
    this.tag is l9100
    this.color is color

if $Obj.color@first is C:
    $Obj.color is D
```

`target is value` builds exactly the syntax tree of `target = value`. A bare
word reads the name of its spelling when one exists and otherwise stores its
own text: in the constructor, `this.x is x` reads the parameter `x`, and no
program of this dataset defines any of `l9100`, `C`, and `D`, so those words
read as their own text. The condition `if $Obj.color@first is C:` now compares
with a bare word by NUC 86's word rule, as the quoted letter did.
Implementations construct their instances with `is` as well, as in
`obj956c87d67c7c is Obj(x=0, y=0, width=5, height=3, orientation=0, color='A')`,
and keep their quoted keyword arguments, which are not assignments. Only the
spelling changed: the class, the rules' structure, the grids, masks,
positions, instance names, and snapshots are as before, and the world model
keeps its level, so the gestalt overview above still holds.

The rules now need a runtime at `ad45ba4`, the NUC 93 commit, or later, run
with `--is-assignment`, which `src/lib/nucleoid.ts` now passes to every
program; without the flag, `obj956c87d67c7c is Obj(...)` reads as three
juxtaposed statements and raises `ReferenceError`. Offline, with the accepted
runtime at `4ac649b` (last runtime change `ad45ba4`), the flag reproduced all
12 input and 12 output snapshots of the 4 pairs, both in a direct replay and
through the solver's own `nucleoid.run`, and the previous version reproduced
them with and without the flag. No NUC was requested, so no proposal strategy
was selected and strategy learning did not apply. No solver run has used this
version.

### Number colors

On 8-Nov-2026, at the user's request, the letter colors were reverted, and the
dataset writes every color as its number again, as the puzzle's pairs hold it,
turning `A` back into 1, `B` into 8, `C` into 7, and `D` into 5. The pair
grids, both instance masks, the implementations' `color` arguments, and the
snapshots hold numbers, and `color` is an `int` parameter again. The changed
declarations now read:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, color: int):

if $Obj.color@first is 7:
    $Obj.color is 5
```

The `is` assignments and bare words of the previous section are unchanged.
Offline, with the accepted runtime at `1a41ca7` (last runtime change
`f463d94`), all 12 input and 12 output snapshots of the 4 pairs replay, each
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
class Obj(x: int, y: int, width: int, height: int, orientation: int, volume: int, color: int):
obj956c87d67c7c is Obj(x=0, y=0, width=5, height=3, orientation=0, volume=6, color=1)
```

No rule reads or changes `volume`, so each output state keeps its input volume.
Offline, with the accepted runtime at `16ae8c2` (last runtime change
`1612d6c`), all 12 input and 12 output snapshots of the 4 pairs replay, each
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
class Obj(x: int, y: int, width: int, height: int, orientation: int, volume: int, tag: str = 'l9100', color: int):
```

No implementation passes `tag`, so every instance takes the default and its
input state still has the tag `l9100`. Offline, with the accepted runtime at
`82fd893` (last runtime change `28eb973`), all 12 input and 12 output
snapshots of the 4 pairs replay unchanged, and the declarations,
implementations, grids, masks, and instance names are unchanged. The
[dataset grammar](../arc.ebnf) now derives the default. The default keeps its
quotes: accepted Nucleoid takes only a literal as a parameter default and
rejects the bare `tag: str = l9100` with `SyntaxError`, so a quote-free
spelling would need a NUC.

No NUC was requested, so no proposal strategy was selected and strategy
learning did not apply. No solver run has measured this version, so its
difference is unknown, not zero.

### Kind instead of tag

On 24-Nov-2026, at the user's request, the property that names the object's
geometry is called `kind` instead of `tag`. It acts as a child class that the
rules assign declaratively, since Nucleoid never converts an instance to
another class. The class takes `kind: str = 'l9100'` and stores it with
`this.kind is kind`, and no rule changes it, so every instance keeps the kind
`l9100`. Every snapshot's `tag` key is now `kind`, and every value is
unchanged.

Offline, with the accepted runtime at `9dac162` (last runtime change
`fda179e`), all 12 input and 12 output snapshots of the 4 pairs replay
unchanged apart from that key, and the old and new datasets replay alike. The
dataset differs from the old one only in its 27 uses of the name, byte for
byte.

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
if $Obj.kind is l9100 and $Obj.color@first is 7:
    $Obj.color is 5
```

No rule changes the kind, so the guard reads it live. Rules that share a guard
sit in one `if` block, because a class-level `if` replaces an earlier one with
the same condition text. An object of any other kind, `unknown`, `default`, or
an invented one, matches no rule and keeps its input state, so the dataset needs
no rule of its own for it.

Its use case is a color-7 square, which the rule would turn gray without the
guard.

The dataset also ends with one synthesized use case, a new pair after its last
pair: a 2 by 2 object of 4 cells in color 7 at x 1, y 0 on a 5 by 3 canvas, at
orientation 0, constructed as `obje1767cd89f3c is Obj(x=1, y=0, width=2,
height=2, orientation=0, volume=4, kind=unknown, color=7)`. Its output state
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
`obj956c87d67c7c` is now `o956c87d67c7c`. Class references read `$Object`, and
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
`o956c87d67c7c is Object(kind=l9100, x=0, y=0, width=5, height=3, orientation=0, volume=6, color=1)`.
Every snapshot replays unchanged, because the runtime orders a state's keys by
name and every implementation names its arguments.

### Unknown use case removed

On 28-Nov-2026, at the user's request, the synthesized use case left the
dataset, because not every dataset needs one. Its pair, which
[Kind guards and unknown use case](#kind-guards-and-unknown-use-case)
describes, held one object of kind `unknown`, `oe1767cd89f3c`; no rule names
`unknown`, so its output only repeated its input. The dataset again holds the
puzzle's original pairs alone, its 3 training pairs and its test pair, with 12
instances. Every remaining pair, instance, snapshot, and rule is unchanged byte
for byte, and [`dataset.pdf`](../dataset.pdf) was regenerated. The
[dataset grammar](../arc.ebnf) is unchanged, because the remaining
implementations use every form that the use case's did. Only
`dataset.27a28665.json` keeps one, because a rule of its own,
`if $Object.kind is unknown:`, gives that use case's point color 0. No NUC was
requested, so no proposal strategy was selected, and no solver run has measured
this version, so its difference is unknown, not zero.

### Unknown color use case

Later on 28-Nov-2026 the user gave the criterion for an unknown object here:
an object whose color is not one of the training colors is unknown. The rule
compares a region's input color with 7, and the training pairs show colors 1,
7, and 8, so the dataset again ends with one synthesized use case, a 3 by 5
pair after the test pair that holds one region of color 3, a color that no
pair shows, in the shape of the third training pair's color-8 region:
`oe45c30c7de19 is Object(kind=unknown, x=1, y=0, width=3, height=3, orientation=0, volume=5, color=3)`.
It does not match the gray rule's guard. The user also asked that an unknown
object not be drawn, so a second block, `if $Object.kind is unknown:` with the
body `$Object.volume is 0`, gives it no cell: its output state keeps its
position, box, and color with `volume` 0, and its output mask and the pair's
output are empty. The dataset holds 13 region instances. The removed use case, a color-7 square,
was unknown by its shape; this one is unknown by its color alone. An offline replay with the
repository's debug build of Nucleoid reproduces every stored state of the
original instances and gives the use case's two states. Every other pair, instance, snapshot, and rule is unchanged byte for
byte, and [`dataset.pdf`](../dataset.pdf) was regenerated. The
[dataset grammar](../arc.ebnf) is unchanged, because `kind=unknown`, the
`unknown` guard, and every other form of the new pair already appear in the
datasets. The
genesis `dataset.core.json`, `dataset.extension.json`, and
`dataset.curve.json`, whose rules also compare colors, gained use cases of the
same kind. No NUC was requested, so no proposal strategy was selected, and no
solver run has measured this version, so its difference is unknown, not zero.

### Grid first

On 29-Nov-2026, at the user's request, the class takes `grid` first, before
`kind`: the object's input cells, its input mask cropped to its nonzero
bounding box, with `0` where the box holds no cell of the object. Its body
sets `this.grid is grid` first, and every implementation passes its object's
grid first, as in
`o956c87d67c7c is Object(grid=[[1, 0, 0, 0, 0], [1, 1, 0, 0, 1], [0, 1, 1, 0, 0]], kind=l9100, x=0, y=0, width=5, height=3, orientation=0, volume=6, color=1)`.
No rule reads or assigns `grid`, so every output state keeps its object's
input grid. All 13 implementations gained `grid`, and every snapshot replays
with the added `grid` and no other change.
The [dataset grammar](../arc.ebnf) now allows a list literal with one
item, as in this dataset's `[[8]]`.
No solver run has measured the change, so its difference is unknown, not
zero.

### Validation rule

On 2-Dec-2026, at the user's request ("Add validation rule and if fails throw
error in each dataset, but try to make it more declarative"), the declarations
open with a validation rule, which throws when an object, whatever its kind,
breaks the assumption that the rules make:

```nuc
if any cell in $Object.grid.flat(): cell not in [0, $Object.color@first]:
    throw 'Object grid {{$Object.grid}} contains a color other than {{$Object.color@first}}'
```

It holds every region to its own color: each cell of its grid is `0`, a cell of
its box that the region does not cover, or its `color`. The rule below recolors
a color-7 region as a whole, which keeps its shape only when every cell is the
region's. A region whose grid holds another color, because it merges two
objects or its `color` names the wrong one, runs the body,
`throw 'Object grid {{$Object.grid}} contains a color other than {{$Object.color@first}}'`,
and stops the run. It reads the input color with `@first`, because that rule
recolors color-7 regions to 5, and the live color would no longer match the
grid. Every region of the dataset, the use case's included, holds only its own
color, so the rule throws for none of them, and every snapshot is unchanged. An
offline replay with the rule in place reproduced all 13 stored output states.
The first training implementation with `color=5` stops the program with
`Object grid [[1,0,0,0,0],[1,1,0,0,1],[0,1,1,0,0]] contains a color other than 5`,
along with the line and column of that implementation. The rule also held when
every object of every pair was moved one cell right and down and turned a
quarter turn, as synthesis does, and encoded from its own cells. For it, the
[dataset grammar](../arc.ebnf) gained the membership test `not in` and messages
with several interpolations. The message and the class default `'default'` are
the dataset's only quotes; its spaces and braces leave no bare-word spelling,
so no quote-free NUC was started. [`dataset.pdf`](../dataset.pdf) was
regenerated. No solver run has measured this version, so its difference is
unknown, not zero.

On 22-Dec-2026, validation changed to require one region per input color
before recoloring. The exception reports the region's ID without inspecting
or printing individual cells.

Later on 22-Dec-2026, at the user's request ("Not every dataset needs to have
validation throws and error like throwing clean up dataset and only leave or
impliment if validation is logical"), the validation rule was removed:

```nuc
if not exactly 1 region in Object: region.color@first is $Object.color@first:
    throw 'Region {{$Object.id}} shares its input color with another region'
```

No rule depends on it. The one transformation rule recolors each region of
color 7 on its own and compares no region with another, so two regions of one
color are recolored exactly as one would be. The same condition stays in
`dataset.9565186b.json`, whose rule compares the regions' volumes. The
declarations now open with the first transformation rule, and the class
default `'default'` is the dataset's only quote. No other rule,
implementation, mask or stored state changed: an offline replay without the
rule reproduced the stored input and output states of all 13 instances. The
[dataset grammar](../arc.ebnf) is unchanged, because every form in it still
has a dataset that uses it, and [`dataset.pdf`](../dataset.pdf) was
regenerated. No solver run has measured this version, so its difference is
unknown, not zero.

## Runs

| Date | Command | Runtime | Exit status | Difference | Elapsed |
| --- | --- | --- | --- | --- | --- |
| 6-Nov-2026 13:46 UTC | `bun start c8f0f002` | Accepted runtime at `c49aee8` (last runtime change `7096171`), local | 0 | 0 | 4m 52.7s |

The run was `bun start c8f0f002` from `arc/`, run once by `/arc-purposal`
with a 30-minute limit and `NUCLEOID_EXECUTABLE` unset. It used the primary
checkout's debug runtime (`nucleoid 1.0.0`), current under `cargo build` at
`c49aee8`, whose runtime sources last changed in `7096171`, "NUC 86 Is and Is
Not Comparisons". The solver was the one committed at `c49aee8`, "Show output
orientation in ARC output crop header", with only its default puzzle
changed; no other session's solver change was uncommitted when the run
started. The model settings were the committed `qwen/qwen3.8-27b`, pinned to
the `deepinfra/bf16` provider with caching off, and each of the run's 20
model requests reported 0 cached input tokens. `--only-puzzle-dataset` was
off, so the few-shot context held all 29 instruction datasets, this
dataset's annotated test pair among them, as the ARC instructions intend
while the datasets are prepared as few-shot examples.

The run ended in an exact match, exit status 0 and difference 0, in 4m 52.7s
by the solver's own report; the runner recorded the process from 13:45:59.1
to 13:50:52.2 UTC. Its error log holds only bun's command line, and it wrote
`logs/c8f0f002.log.json`, which Git ignores. The runtime's hash was the same
before and after the run, and no commit reached the primary checkout during
it. The invocation authorizes one run, so none was repeated. The puzzle
joined the **ARC Benchmark** workflow with this dataset, so no workflow run
is recorded yet.

The exact match above used the version with `==`. No solver run has measured
the version with `is` of 6-Nov-2026, which the user chose to verify offline,
so its difference is unknown, not zero.

None of these runs measured the orientation version of 6-Nov-2026: the user
chose offline verification for the batch, so its difference is unknown, not
zero.

## Open items

- **Messages are not JSON-only.** Carried over from
  [ARC-NUC-c9e6f938](ARC-NUC-c9e6f938.md): `src/lib/llm.ts` sends its system
  messages as JSON, but the user and assistant messages that
  `src/analyzer.ts` and `src/visualizer.ts` build still wrap JSON in text
  labels such as `train_dataset:` and `json_format:`, while the ARC
  instructions require every message to parse as one JSON document. It
  remains an open question for the user. This dataset does not depend on it.
- **The `is` version is unmeasured.** No solver run, local or in the
  **ARC Benchmark** workflow, has used the version with `is`. Its snapshots
  are unchanged, but every run's few-shot context now shows `is` in
  conditions. NUC 86 reads `is` as an operator only in enclosed positions, so a
  model that copies it straight into an assignment value, such as
  `$Obj.flag = $Obj.color@first is 7`, gets `is` read as a name and a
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
- **The color use case is unmeasured.** No solver run has measured the
  28-Nov-2026 versions, first without a use case and then with the color use
  case, so their effect on this puzzle's result is unknown.
- **The use case is synthesized.** The last pair is a synthesized pair, which
  the arc-dataset profile reserves for the genesis datasets; the user asked
  for it. Its output is empty, because the `unknown` case gives its object
  no cell, as the user asked for every unknown object.
- **The version without a validation rule is unmeasured.** No solver run
  measured the 2-Dec-2026 version with its validation rule, and none has
  measured the 22-Dec-2026 version without it, so whether either changes
  this puzzle's result is unknown.
  - Since 22-Dec-2026 thirteen of the 34 datasets have a validation rule, not
    this one, and the others have none, so a run's few-shot context shows one
    only where a transformation depends on an assumption, and the model may
    write its own. The solver catches a thrown error in learning and
    prediction, where the attempt fails and retries, and in synthesis, where
    it does not retry: a rule that a moved and turned copy breaks, for example
    because the model encodes the copy inconsistently, drops that synthesized
    pair, and synthesis continues with the next one.
