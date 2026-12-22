# ARC-NUC-a85d4709 -- Marker Columns Color Their Rows

Progress record for ARC training puzzle `a85d4709`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/a85d4709.json`](../data/training/a85d4709.json) |
| Instruction dataset | [`dataset.a85d4709.json`](../dataset/dataset.a85d4709.json): the puzzle's 4 original training pairs and its test pair, 15 marker instances, 3 in each pair; committed with this record; orientation labelled by shape and the shared orientation comment added on 6-Nov-2026; descriptive `implementation` comments added on 7-Nov-2026; colors written as letters on 8-Nov-2026; respelled on 8-Nov-2026 with the `is` assignments of NUC 93 and bare words, every snapshot unchanged; colors written as numbers again on 8-Nov-2026; `volume` added as the sixth standard entry on 17-Nov-2026; since 27-Nov-2026 every rule is guarded by kind; since 27-Nov-2026 no rule changes `kind`, so every output keeps its input kind; one synthesized use case of kind `unknown` followed the last pair from 27-Nov-2026 until the user removed it on 28-Nov-2026 |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply |
| Solver changes | None; earlier suggested changes still await review, not applied; since 8-Nov-2026 every respelled dataset needs `is` assignments, which `src/lib/nucleoid.ts` enabled with `--is-assignment` until `d945213` made them the default; since 17-Nov-2026 `Matrix.locate` measures each object's `volume`, which `object.implementation` receives as `input_volume` |
| Solver runs | 1 local run on 5-Nov-2026, exit 6, a difference of 6, not an exact match, with this dataset's test pair in its few-shot context; none of the current version; none of the 8-Nov-2026 `is` version |
| Updated | 22-Dec-2026 |

## Puzzle

Each training input is a 3 by 3 canvas with one gray cell, color 5, in each
row and zero cells everywhere else. The output keeps the canvas and paints
every row a single color, chosen by the column of that row's gray cell: 2 for
the left column, 4 for the middle column, and 3 for the right column, so no
output cell is zero. The column alone decides. In the first pair the gray
cells run diagonally, in the second they all sit in the right column, and the
third and fourth hold the same chevron one column apart, yet each column gives
the same color in every pair where it holds a gray cell. The output keeps the
input's 3 by 3 canvas, so the dataset is `EXACT`; with no zero cell in any
output, `FIT` would frame the same grids.

`/arc-purposal` chose this puzzle by default: among the 383 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset, its largest
training matrix has the fewest cells, 9, with 72 cells in all its training
matrices. `ed36ccf7` ties on both measures, and `a85d4709` has the lower ID.
Both had also tied with [`9565186b`](ARC-NUC-9565186b.md), which the previous
invocation took.

## Gestalt overview

- **Whole grid.** A 3 by 3 background canvas with one gray cell, color 5, in
  each row; the output is painted throughout.
- **Figures.** The three gray cells touch through edges or corners and form
  one figure from top to bottom: a diagonal line, a vertical line, or a
  right-pointing chevron.
- **Relations.** Each row's gray cell sits in a column, and the column
  decides the row's color; the figure's shape does not, since the two
  chevrons color their rows differently.
- **Change.** Every row is painted solid in the color its gray cell's column
  selects: 2 for the left column, 4 for the middle, and 3 for the right.
- **World model.** One object per gray cell, one level below the whole
  figure. The figure does not change as one, since each of its rows takes its
  own color, and its shape does not decide the colors, so the model went down
  to the row, where each row holds one figure, its marker.

## Dataset

The dataset holds the four original training pairs in source order, followed
at the same level by the puzzle's test pair, which the same rules annotate.
Each object is one gray cell, the marker of its row: an instance of
`Obj(x, y, orientation)`, tagged `l7544`, a single point, as in
`dataset.0ca9ddb6.json` and `dataset.d037b0a7.json`. The class takes no
descriptive property. Every marker is gray, which the rules never read, and
its column is its `x`; the class has no color, list, canvas size, or matrix of
cells. Four unconditional class-level rules turn each marker into its row's
bar:

```nuc
$Obj.tag = 'l3058'
$Obj.fill_color = [2, 4, 3][$Obj.x@first]
$Obj.bar_width = canvas_width
$Obj.x = 0
```

`l3058` is the horizontal bar of `dataset.d631b094.json` and
`dataset.25d8a9c8.json`. `fill_color` indexes a list of one color per column,
from left to right, with the marker's input column, anchored with `@first`
because the last rule moves `x` to the left edge. `bar_width` reads the
solver's `canvas_width`, as `dataset.d037b0a7.json` reads `canvas_height`,
and `y` keeps the marker's row. The rules create only `fill_color` and
`bar_width`, which input states lack. The declarations carry no `#` comments.
The [README](../README.md#instruction-datasets) describes the dataset in full.

The worker started from the big picture. In each training input the three
gray cells touch through edges or corners and form one figure from the top row
to the bottom: a diagonal line, a vertical line, and the same right-pointing
chevron in two positions. That fell short in two ways:

- The figure does not change as one: each of its rows takes its own color,
  which no scalar property of a single figure object can state.
- Its shape does not decide the colors: the two chevrons turn their rows 2, 4,
  and 2, and 4, 3, and 4.

The model therefore went down to the row, the unit in which every output
changes, and each row holds one figure, its marker. Each bar depends only on
its own marker, and the training pairs show no relation between markers, so no
population operation appears. The bar's length comes from the canvas, not the
other markers: in the second pair every marker sits in the right column, yet
every bar spans its whole row. The training pairs also fit two other readings,
because every canvas is 3 columns wide. The second pair's vertical line could
be one object that widens into a 3 by 3 block, and the colors could follow the
canvas edges rather than the columns. The worker took one marker per row and a
lookup by column in every pair. It fixed the rules from the training pairs
before it read the test pair and reported that the same rules reproduce it.

The caller checked the handoff against the declarative, higher-order, and
gestalt requirements and the user's ARC conventions, found that it met them,
and sent nothing back. It replayed the four training pairs on the accepted
runtime, and all 233 checks passed. They covered:

- grids and keys;
- mask shapes and cells, bounding boxes, and merges;
- implementations and instance names;
- input and output snapshots and the output positions.

The caller also ran each training pair with its three instances in every
order, the rules declared before and after them. All 48 programs gave every
marker its snapshot. `document()` includes the dataset as the 15th of the 21
JSON instruction datasets, in filename order.

The worker wrote the dataset, its README paragraph, and the puzzle's entry in
the **ARC puzzle report** workflow's list, its 18th puzzle. The caller made
the puzzle the solver's default in `src/app.ts`, in place of `9565186b`,
before the run.

### Standard entries

On 5-Nov-2026, at the user's request, every ARC dataset moved to the standard
object entries `x`, `y`, `width`, `height`, and `orientation`. `width` and
`height` are the column and row counts of the object's input bounding box. An
orientation change alone leaves them unchanged, and a rule changes them only
when the shape itself changes size, reading the input with `@first`. Every
implementation now passes the input box's `width` and `height` after `y`, and
the class and rules read:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int):
$Obj.tag = 'l3058'
$Obj.fill_color = [2, 4, 3][$Obj.x@first]
$Obj.width = canvas_width
$Obj.x = 0
```

`bar_width` became the standard `width`: `$Obj.width = canvas_width`, and the
bar stays one row tall. The migration worker regenerated every snapshot with
the accepted runtime at `491512d`, and the caller replayed every pair offline
against the unchanged grids, masks, positions and instance names. No solver
run has measured this version yet.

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

Every input is a single gray cell, 0, as before, and every output is a full
row of one color, a horizontal line without a head, so its orientation is now
90. One new unconditional rule, `$Obj.orientation = 90`, sets it for all
fifteen outputs. The rules now read:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int):
$Obj.tag = 'l3058'
$Obj.orientation = 90
$Obj.fill_color = [2, 4, 3][$Obj.x@first]
$Obj.width = canvas_width
$Obj.x = 0
```

The grids, masks, positions, instance names, tags, and every other property
are as before; only the orientation values and the new rule changed, so the
world model keeps its level.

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
colors as letters ranked by count: 3 as `A`, 5 as `B`, 4 as `C`, and 2 as `D`.
Mapping the letters back reproduces the puzzle's pairs cell for cell.

The pair grids, both instance masks, the implementations, and the snapshots
use those letters, and the class and rules name the same colors by letter.
Only the color literals changed, and the changed declarations now read:

```nuc
$Obj.fill_color = ['D', 'C', 'A'][$Obj.x@first]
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
class Obj(x: int, y: int, width: int, height: int, orientation: int):
    this.x is x
    this.y is y
    this.width is width
    this.height is height
    this.orientation is orientation
    this.tag is l7544

$Obj.tag is l3058

$Obj.orientation is 90

$Obj.fill_color is ['D', 'C', 'A'][$Obj.x@first]

$Obj.width is canvas_width

$Obj.x is 0
```

`target is value` builds exactly the syntax tree of `target = value`. A bare
word reads the name of its spelling when one exists and otherwise stores its
own text: in the constructor, `this.x is x` reads the parameter `x`, and no
program of this dataset defines any of `l7544` and `l3058`, so those words
read as their own text. A string inside a larger value keeps its quotes, as in
`$Obj.fill_color is ['D', 'C', 'A'][$Obj.x@first]`, because a word must be the
whole value. Implementations construct their instances with `is` as well, as
in `obja98bf6900c1c is Obj(x=2, y=0, width=1, height=1, orientation=0)`. Only
the spelling changed: the class, the rules' structure, the grids, masks,
positions, instance names, and snapshots are as before, and the world model
keeps its level, so the gestalt overview above still holds.

The rules now need a runtime at `ad45ba4`, the NUC 93 commit, or later, run
with `--is-assignment`, which `src/lib/nucleoid.ts` now passes to every
program; without the flag, `obja98bf6900c1c is Obj(...)` reads as three
juxtaposed statements and raises `ReferenceError`. Offline, with the accepted
runtime at `4ac649b` (last runtime change `ad45ba4`), the flag reproduced all
15 input and 15 output snapshots of the 5 pairs, both in a direct replay and
through the solver's own `nucleoid.run`, and the previous version reproduced
them with and without the flag. No NUC was requested, so no proposal strategy
was selected and strategy learning did not apply. No solver run has used this
version.

### Number colors

On 8-Nov-2026, at the user's request, the letter colors were reverted, and the
dataset writes every color as its number again, as the puzzle's pairs hold it,
turning `A` back into 3, `B` into 5, `C` into 4, and `D` into 2. The pair
grids, both instance masks, and the snapshots hold numbers. The changed
declarations now read:

```nuc
$Obj.fill_color is [2, 4, 3][$Obj.x@first]
```

The `is` assignments and bare words of the previous section are unchanged.
Offline, with the accepted runtime at `1a41ca7` (last runtime change
`f463d94`), all 15 input and 15 output snapshots of the 5 pairs replay, each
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
class Obj(x: int, y: int, width: int, height: int, orientation: int, volume: int):
obja98bf6900c1c is Obj(x=2, y=0, width=1, height=1, orientation=0, volume=1)
```

No rule reads or changes `volume`, so each output state keeps its input volume.
Offline, with the accepted runtime at `16ae8c2` (last runtime change
`1612d6c`), all 15 input and 15 output snapshots of the 5 pairs replay, each
equal to its previous snapshot with `volume` added. The grids, masks,
positions, and instance names are unchanged, and every form the dataset uses
was already in the [dataset grammar](../arc.ebnf). No NUC was requested,
so no proposal strategy was selected and strategy learning did not apply. No
solver run has measured this version, so its difference is unknown, not zero.

### Optional tag

On 22-Nov-2026, at the user's request, the class takes its tag as an optional
constructor parameter right after `volume`. Its default is the initial tag
that `this.tag is l7544` used to set, and the constructor stores it with
`this.tag is tag`:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int, volume: int, tag: str = 'l7544'):
```

No implementation passes `tag`, so every instance takes the default and its
input state still has the tag `l7544`. Offline, with the accepted runtime at
`82fd893` (last runtime change `28eb973`), all 15 input and 15 output
snapshots of the 5 pairs replay unchanged, and the declarations,
implementations, grids, masks, and instance names are unchanged. The
[dataset grammar](../arc.ebnf) now derives the default. The default keeps its
quotes: accepted Nucleoid takes only a literal as a parameter default and
rejects the bare `tag: str = l7544` with `SyntaxError`, so a quote-free
spelling would need a NUC.

No NUC was requested, so no proposal strategy was selected and strategy
learning did not apply. No solver run has measured this version, so its
difference is unknown, not zero.

### Kind instead of tag

On 24-Nov-2026, at the user's request, the property that names the object's
geometry is called `kind` instead of `tag`. It acts as a child class that the
rules assign declaratively, since Nucleoid never converts an instance to
another class. The class takes `kind: str = 'l7544'` and stores it with
`this.kind is kind`, and its rules move instances to the kind `l3058` with
`$Obj.kind is`. Every snapshot's `tag` key is now `kind`, and every value is
unchanged.

Offline, with the accepted runtime at `9dac162` (last runtime change
`fda179e`), all 15 input and 15 output snapshots of the 5 pairs replay
unchanged apart from that key, and the old and new datasets replay alike. The
dataset differs from the old one only in its 34 uses of the name, byte for
byte.

No NUC was requested, so no proposal strategy was selected and strategy
learning did not apply. No solver run has measured this version, so its
difference is unknown, not zero.

### Kind guards and unknown use case

On 27-Nov-2026, at the user's request, every instruction dataset took the
pattern of `dataset.27a28665.json`. The class default is now
`kind: str = 'default'`, which names no geometry, and every implementation
passes its object's kind, here `kind=l7544`, the old default. Every rule now
transforms only that kind:

```nuc
if $Obj.kind is l7544:
    $Obj.kind is l3058
    $Obj.orientation is 90
    $Obj.fill_color is [2, 4, 3][$Obj.x@first]
    $Obj.width is canvas_width
    $Obj.x is 0
    $Obj.volume is $Obj.width * $Obj.height
```

At the user's request the guard reads the live kind, which gives the same states
although the rules change the kind. Rules that share a guard sit in one
`if` block, because a class-level `if` replaces an earlier one with the same
condition text. An object of any other kind, `unknown`, `default`, or an
invented one, matches no rule and keeps its input state, so the dataset needs no
rule of its own for it.

The statements of its block run in order, so the volume rule follows the width
rule that it reads.

The dataset also ends with one synthesized use case, a new pair after its last
pair: a 2 by 1 object of 2 cells in color 5 at x 0, y 1 on a 3 by 3 canvas, at
orientation 90, constructed as `obj35a9e700bb1d is Obj(x=0, y=1, width=2,
height=1, orientation=90, volume=2, kind=unknown)`. Its output state equals its
input state.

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
`obja98bf6900c1c` is now `oa98bf6900c1c`. Class references read `$Object`, and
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
`oa98bf6900c1c is Object(kind=l7544, x=2, y=0, width=1, height=1, orientation=0, volume=1)`.
Every snapshot replays unchanged, because the runtime orders a state's keys by
name and every implementation names its arguments.

### Kinds never change

On 27-Nov-2026, at the user's request, no rule changes `kind` any more. The
statement `$Object.kind is l3058` left the `if $Object.kind is l7544:` block, so
each marker keeps its input kind, `l7544`, in its output state, and the guard
reads the live kind, which never changes. The rules now read:

```nuc
if $Object.kind is l7544:
    $Object.orientation is 90
    $Object.fill_color is [2, 4, 3][$Object.x@first]
    $Object.width is canvas_width
    $Object.x is 0
    $Object.volume is $Object.width * $Object.height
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
describes, held one object of kind `unknown`, `o35a9e700bb1d`; no rule names
`unknown`, so its output only repeated its input. The dataset again holds the
puzzle's original pairs alone, its 4 training pairs and its test pair, with 15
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
`oa98bf6900c1c is Object(grid=[[5]], kind=l7544, x=2, y=0, width=1, height=1, orientation=0, volume=1)`.
No rule reads or assigns `grid`, so every output state keeps its object's
input grid. All 15 implementations gained `grid`, and every snapshot replays
with the added `grid` and no other change.
The [dataset grammar](../arc.ebnf) now allows a list literal with one
item, as in this dataset's `[[5]]`.
No solver run has measured the change, so its difference is unknown, not
zero.

### Validation rule

On 2-Dec-2026, at the user's request ("Add validation rule and if fails throw
error in each dataset, but try to make it more declarative"), the declarations
open with a validation rule, which throws when an object, whatever its kind,
breaks the assumption that the rules make:

```nuc
if not exactly 1 other in Object: other.y is $Object.y:
    throw 'Object grid {{$Object.grid}} shares row {{$Object.y}} with another object'
```

It holds every marker to a row of its own: the counting quantifier of
[NUC 176](../../docs/nuc-0176.md) counts the pair's objects in the marker's
row, the marker itself included, and `not` negates it. The rule below fills the
marker's whole row with the color of its column, so a second marker in the same
row would claim that row too. A marker that shares its row runs the body,
`throw 'Object grid {{$Object.grid}} shares row {{$Object.y}} with another object'`,
and stops the run. The condition reads the population, so it is tested again as
each instance is added, and the instance that first shares a row throws. No
rule changes `y`, so the condition reads it live. Every pair of the dataset
holds one marker in each row, so the rule throws for none of them, and every
snapshot is unchanged. An offline replay with the rule in place reproduced all
15 stored output states. The first training implementation with its second
marker moved into the first one's row stops the program with
`Object grid [[5]] shares row 0 with another object`, along with the line and
column of that implementation. The rule also held when every object of every
pair was moved one cell right and down and turned a quarter turn, as synthesis
does, and encoded from its own cells. For it, the
[dataset grammar](../arc.ebnf) gained `not` before the counting quantifier
`exactly` and messages with several interpolations. The message and the class
default `'default'` are the dataset's only quotes; its spaces and braces leave
no bare-word spelling, so no quote-free NUC was started.
[`dataset.pdf`](../dataset.pdf) was regenerated. No solver run has measured
this version, so its difference is unknown, not zero.

On 22-Dec-2026, the one-marker-per-row check kept its original condition.
Its exception now reports the marker's ID and row without printing the grid.

Later on 22-Dec-2026, at the user's request ("Not every dataset needs to have
validation throws and error like throwing clean up dataset and only leave or
impliment if validation is logical"), the validation rules of all datasets
were reviewed, and this one stays unchanged, because it is logical: the rule
fills a marker's whole row, so a second marker in the same row would claim
that row too. It is a relation between objects, which no measurement of one
object settles. The review removed the rule from twenty-one of the 34 datasets
and trimmed three, so the few-shot context no longer shows a validation rule
in every dataset; the [README](../README.md#instruction-datasets) says when a
dataset has one. In an offline probe, two markers in row 1 threw the rule's
message with the object's ID, and the rule held again for every object of
every pair moved one cell right and down and turned a quarter turn, as
synthesis does. The dataset itself did not change, and no solver run has
measured the reviewed set, so its difference is unknown, not zero.

## Runs

| Date | Dataset version | Runtime | Exit status | Difference | Elapsed |
| --- | --- | --- | --- | --- | --- |
| 5-Nov-2026 06:29 UTC | 1, one marker per row | Accepted `9318a95`, local | 6 | 6, mismatch | 5m 19.6s |

The run was `bun start a85d4709` from `arc/`, run once by `/arc-purposal` with
a 30-minute limit and `NUCLEOID_EXECUTABLE` unset, after
`bun install --frozen-lockfile` reported no changes. It used the primary
checkout's debug runtime (`nucleoid 1.0.0`), current under `cargo build` at
`9318a95`, whose runtime sources last changed in `a605465`. The solver was the
committed one at `9318a95`, with only its default puzzle changed. The solver
reported a mismatch: a difference of 6, the number of cells that
`Matrix.difference` finds unequal, and an elapsed time of 5m 19.6s. Its error
output held only the exit code, and it wrote `logs/a85d4709.log.json`, which
Git ignores. The hashes of the runtime, the dataset, and `src/app.ts` were the
same before and after the run. The invocation authorizes one run, so none was
repeated, and nothing was changed from its output. The puzzle has not been in
an **ARC puzzle report** workflow run.

The run missed even though its few-shot context held this dataset, its
annotated test pair and expected output included, as the second open item
explains.

None of these runs measured the orientation version of 6-Nov-2026: the user
chose offline verification for the batch, so its difference is unknown, not
zero.

## Open items

- **Unexplained mismatch.** The invocation read only the run's exit status,
  difference, error output, and elapsed time, because the log shows the
  expected test grid, so why the prediction differs is unknown. A separate
  `/arc-debug a85d4709` can look for abnormalities in the pipeline stages.
  Any dataset revision must come from the training pairs, never from the
  run's output.
- **A run sees the answer.** Resolved on 6-Nov-2026: the user decided this is
  intended, because the datasets are being prepared as few-shot examples and
  runs at this stage are not yet held-out tests. The ARC instructions now say
  so, and the suggested change to keep the running puzzle's test pairs out of
  `document(puzzle_id)` is withdrawn. As in earlier records, `src/lib/llm.ts`
  sends `dataset.document(puzzle_id)` as few-shot context, and
  `src/dataset/dataset.ts` discards `puzzle_id`, so this run's prompts held
  this dataset's annotated test pair, expected output included.
- **Messages are not JSON-only.** `src/lib/llm.ts`, `src/analyzer.ts`, and
  `src/visualizer.ts` still wrap JSON in text labels such as `few_shot:`,
  `control_id:`, `train_dataset:`, and `json_format:`, while the ARC
  instructions require every message to parse as one JSON document.
  Suggested, not applied: build each message with `JSON.stringify` of one
  data object.
- **Lint fails on untouched solver files.** At `9318a95`, `bun run lint`
  reports 28 `prettier/prettier` errors, all in `src/analyzer.ts` and
  `src/visualizer.ts`, which this invocation did not change. `src/app.ts`
  lints clean with the new default, and `bun run typecheck` passes.
  Suggested, not applied: reformat both files with Prettier, a
  formatting-only change.
- **Workflow timeout.** Resolved on 6-Nov-2026: at the user's request, the
  arc-dataset profile now asks for the batch budget the workflow needs,
  `ceil(listed puzzles / ARC_CONCURRENCY) * 30 + 20` minutes, within GitHub
  Actions' 360-minute job limit. The workflow's 150-minute timeout covers its
  20 listed puzzles.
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
