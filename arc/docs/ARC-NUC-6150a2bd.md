# ARC-NUC-6150a2bd -- Half-Turn Rotation

Progress record for ARC training puzzle `6150a2bd`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/6150a2bd.json`](../data/training/6150a2bd.json) |
| Instruction dataset | [`dataset.6150a2bd.json`](../dataset/dataset.6150a2bd.json): the puzzle's 2 original training pairs and its test pair, one whole-block instance each (3 instances); the third version, which reads the canvas size from the solver's `canvas_width` and `canvas_height`, committed in `f771c15` and moved to the standard entries in `521aa3c`, replacing the second, which `cc87228` committed, and the first, with 12 region instances, which `ed49ce3` committed; orientation labelled by shape and the shared orientation comment added on 6-Nov-2026; descriptive `implementation` comments added on 7-Nov-2026; colors written as letters on 8-Nov-2026; respelled on 8-Nov-2026 with the `is` assignments of NUC 93 and bare words, every snapshot unchanged; colors written as numbers again on 8-Nov-2026; `volume` added as the sixth standard entry on 17-Nov-2026; since 27-Nov-2026 every rule is guarded by kind; one synthesized use case of kind `unknown` followed the last pair from 27-Nov-2026 until the user removed it on 28-Nov-2026 |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested; the rules use the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md) |
| Solver changes | On 4-Nov-2026, at the user's request, every `nucleoid.run` call in `src/analyzer.ts` and `src/visualizer.ts` declares `canvas_width` and `canvas_height` at the start of its program; one suggested change awaits review, not applied; since 8-Nov-2026 every respelled dataset needs `is` assignments, which `src/lib/nucleoid.ts` enabled with `--is-assignment` until `d945213` made them the default; since 17-Nov-2026 `Matrix.locate` measures each object's `volume`, which `object.implementation` receives as `input_volume` |
| Solver runs | 1 GitHub Actions run on 2-Nov-2026 for version 1 and 1 local run on 3-Nov-2026 for version 2, both exit 0; version 3 not run; none of the current version; none of the 8-Nov-2026 `is` version |
| Updated | 22-Dec-2026 |

## Puzzle

Each training input is a 3 by 3 canvas of colored cells and zeros. The output
turns the whole input a half turn, 180 degrees, about the canvas center. The
canvas keeps its size, so the dataset is `EXACT`. In both training inputs the
nonzero cells form one edge-connected block across colors: six cells of four
colors, then four cells of three colors. The first block's bounding box fills
the canvas. The second is 3 cells wide and 2 tall, so the half turn moves it
from the top two rows to the bottom two.

## Gestalt overview

- **Whole grid.** A 3 by 3 canvas of colored and background cells.
- **Figures.** One figure per grid, the block of nonzero cells, connected
  through edges across its colors: six cells of four colors, then four cells
  of three colors.
- **Relations.** The block relates to the canvas center, which it turns
  about, so a block that does not fill the canvas changes sides: the second
  moves from the top two rows to the bottom two.
- **Change.** The whole grid turns a half turn about its center.
- **World model.** One object per pair, the whole block, turned by its
  orientation and moved by its box. Version 1 split each block into its
  single-color regions, finer than the figure, and the user's hint for
  version 2 moved the model to the whole block.

## Dataset

The dataset holds the two original training pairs in source order, followed
by the original test pair at the same level. Each pair is one instance, the
whole block of nonzero cells: `Obj(x, y, orientation, width, height)`, tagged
`l9100`, a single shape. The class has no color, parts list, canvas size, or
cell matrix, and zero cells are background. The rules read the canvas's size
from `canvas_width` and `canvas_height`, which the solver declares at the
start of every program. Unconditional class rules turn the block and move its
bounding box:

```nuc
$Obj.orientation = ($Obj.orientation@first + 180) % 360
$Obj.x = canvas_width - $Obj.x@first - $Obj.width
$Obj.y = canvas_height - $Obj.y@first - $Obj.height
```

Orientation is 0 in every input state and 180 in every output state. The
solver's model redraws each block from its input mask and that change of
orientation, then places the drawing at the output `x` and `y`. The `@first`
anchors read the block's input origin and orientation, so no rule reads the
value it writes. The 3 by 3 blocks keep their origin at 0 and 0, while the
second training block moves down one row. Like the other datasets since
`e1bdb5a`, the declarations carry `#` comments. The
[README](../README.md#instruction-datasets) describes the dataset in full.

On 3-Nov-2026 the second version replaced the first at the user's request,
with the hint "how about consider whole thing is one instance change
orientation to 180 and redraw". The training pairs confirm one instance per
pair, since all nonzero cells form one block, and the 180-degree turn. They
contradict two readings of the hint. The whole 3 by 3 canvas cannot be the
object, because its origin would stay at 0 while the second training block
moves down a row. Redrawing the turned block at its input origin fails for the
same reason. The rules therefore still move `x` and `y`, as version 1's did.
The arc-dataset worker wrote the dataset and its README paragraph. The user
committed both, with the solver's default puzzle, in `cc87228` during the run.

### Versions

| Version | Request | Instances | Rules |
| --- | --- | --- | --- |
| 1 | The puzzle's first dataset, `ed49ce3` | One per 4-connected single-color region, with `color`, `width`, `height`, `canvas_width`, and `canvas_height`: 12, with 4, 3, and 5 per pair | Orientation turned by 180 with `@first`; `x` and `y` moved to the opposite side of the canvas |
| 2 | `/arc-purposal 6150a2bd` with the hint "how about consider whole thing is one instance change orientation to 180 and redraw" | One whole block per pair, without `color`: 3 | The same three rules |
| 3 | The user's request on 4-Nov-2026 that every `nucleoid.run` call declare `canvas_width` and `canvas_height`, so that datasets need not carry them | The same blocks, without `canvas_width` and `canvas_height`: 3 | The same three rules, reading the solver's variables |

Version 3 removes `canvas_width` and `canvas_height` from the class, the three
implementations, and their snapshots, and the `x` and `y` rules read the
solver's variables instead of the properties. Regenerated with the accepted
runtime, built at `6d3acec`, from programs that start with the same canvas
declarations as the solver's `nucleoid.run` calls, every input and output
state equals version 2's without the two properties, so the
turned orientation and moved origins are unchanged. Instance names, masks,
pair grids, and the output canvas are unchanged.

### Gestalt review

On 5-Nov-2026 the dataset was checked against the gestalt requirement, which
`/arc-purposal` and the arc-dataset profile added on 4-Nov-2026, after this
dataset was written: start from the big picture, the figures each grid shows,
and go down to single cells only when that cannot express what the training
pairs show. Version 3 meets it. Each training input's nonzero cells form one
block, and the whole block is the object that turns. Version 1 split each
block into its single-color regions, finer than the figure the training pairs
show, and the user's hint for version 2 moved the model to the whole block.
Nothing needs to change.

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
$Obj.orientation = ($Obj.orientation@first + 180) % 360
$Obj.x = canvas_width - $Obj.x@first - $Obj.width
$Obj.y = canvas_height - $Obj.y@first - $Obj.height
```

No rule changed: the class's existing `width` and `height` moved into the
standard position, and the half turn stays in `orientation`. The migration
worker regenerated every snapshot with the accepted runtime at `491512d`, and
the caller replayed every pair offline against the unchanged grids, masks,
positions and instance names. No solver run has measured this version yet.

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

One of the three blocks changed: the second training block is a three-color
corner whose full top row and left column meet at the top-left vertex of its
box, so it is 315 in its input, and the half-turn rule,
`($Obj.orientation@first + 180) % 360`, makes it 135 in its output, where the
vertex lies at the bottom right. The other blocks have no direction and stay 0
in their inputs and 180 in their outputs. No rule changed.

The grids, masks, positions, instance names, tags, and every other property
are as before; only the orientation values changed, so the world model keeps
its level.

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
colors as letters ranked by count: 3 as `A`, 5 as `B`, 8 as `C`, 6 as `D`, 7
as `E`, 2 as `F`, 1 as `G`, and 4 as `H`. Mapping the letters back reproduces
the puzzle's pairs cell for cell.

The class and rules hold no color, so only the pair grids and both instance
masks changed; the declarations and implementations are unchanged.

Every snapshot was regenerated with the accepted runtime at `adc282a` and
equals its earlier snapshot byte for byte, so the rules behave as before;
instance names, positions, sizes, orientations, and tags are unchanged. `Matrix.silhouette` now also takes letters, so the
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
    this.tag is l9100

$Obj.orientation is ($Obj.orientation@first + 180) % 360

$Obj.x is canvas_width - $Obj.x@first - $Obj.width

$Obj.y is canvas_height - $Obj.y@first - $Obj.height
```

`target is value` builds exactly the syntax tree of `target = value`. A bare
word reads the name of its spelling when one exists and otherwise stores its
own text: in the constructor, `this.x is x` reads the parameter `x`, and no
program of this dataset defines `l9100`, so that word reads as its own text.
Implementations construct their instances with `is` as well, as in
`obj0c2414cf33eb is Obj(x=0, y=0, width=3, height=3, orientation=0)`. Only the
spelling changed: the class, the rules' structure, the grids, masks,
positions, instance names, and snapshots are as before, and the world model
keeps its level, so the gestalt overview above still holds.

The rules now need a runtime at `ad45ba4`, the NUC 93 commit, or later, run
with `--is-assignment`, which `src/lib/nucleoid.ts` now passes to every
program; without the flag, `obj0c2414cf33eb is Obj(...)` reads as three
juxtaposed statements and raises `ReferenceError`. Offline, with the accepted
runtime at `4ac649b` (last runtime change `ad45ba4`), the flag reproduced all
3 input and 3 output snapshots of the 3 pairs, both in a direct replay and
through the solver's own `nucleoid.run`, and the previous version reproduced
them with and without the flag. No NUC was requested, so no proposal strategy
was selected and strategy learning did not apply. No solver run has used this
version.

### Number colors

On 8-Nov-2026, at the user's request, the letter colors were reverted, and the
dataset writes every color as its number again, as the puzzle's pairs hold it,
turning `A` back into 3, `B` into 5, `C` into 8, `D` into 6, `E` into 7, `F`
into 2, `G` into 1, and `H` into 4. The pair grids and both instance masks
hold numbers. The declarations and implementations name no color, so they and
the snapshots are unchanged.

The `is` assignments and bare words of the previous section are unchanged.
Offline, with the accepted runtime at `1a41ca7` (last runtime change
`f463d94`), all 3 input and 3 output snapshots of the 3 pairs replay
unchanged. The pair grids equal the puzzle's pairs cell for cell, and the
grids, masks, and snapshots are again those of the version before the letters.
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
obj0c2414cf33eb is Obj(x=0, y=0, width=3, height=3, orientation=0, volume=6)
```

No rule reads or changes `volume`, so each output state keeps its input volume.
Offline, with the accepted runtime at `16ae8c2` (last runtime change
`1612d6c`), all 3 input and 3 output snapshots of the 3 pairs replay, each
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
`82fd893` (last runtime change `28eb973`), all 3 input and 3 output snapshots
of the 3 pairs replay unchanged, and the declarations, implementations, grids,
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
`this.kind is kind`, and no rule changes it, so every instance keeps the kind
`l9100`. Every snapshot's `tag` key is now `kind`, and every value is
unchanged.

Offline, with the accepted runtime at `9dac162` (last runtime change
`fda179e`), all 3 input and 3 output snapshots of the 3 pairs replay unchanged
apart from that key, and the old and new datasets replay alike. The dataset
differs from the old one only in its 9 uses of the name, byte for byte.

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
    $Obj.orientation is ($Obj.orientation@first + 180) % 360
    $Obj.x is canvas_width - $Obj.x@first - $Obj.width
    $Obj.y is canvas_height - $Obj.y@first - $Obj.height
```

No rule changes the kind, so the guard reads it live. Rules that share a guard
sit in one `if` block, because a class-level `if` replaces an earlier one with
the same condition text. An object of any other kind, `unknown`, `default`, or
an invented one, matches no rule and keeps its input state, so the dataset needs
no rule of its own for it.

The dataset also ends with one synthesized use case, a new pair after its last
pair: a 3 by 3 object of 5 cells in colors 2, 3, 5 and 7 at x 0, y 0 on a 3 by 3
canvas, at orientation 0, constructed as `obj637cf3b66051 is Obj(x=0, y=0,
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
`obj0c2414cf33eb` is now `o0c2414cf33eb`. Class references read `$Object`, and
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
`o0c2414cf33eb is Object(kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=6)`.
Every snapshot replays unchanged, because the runtime orders a state's keys by
name and every implementation names its arguments.

### Unknown use case removed

On 28-Nov-2026, at the user's request, the synthesized use case left the
dataset, because not every dataset needs one. Its pair, which
[Kind guards and unknown use case](#kind-guards-and-unknown-use-case)
describes, held one object of kind `unknown`, `o637cf3b66051`; no rule names
`unknown`, so its output only repeated its input. The dataset again holds the
puzzle's original pairs alone, its 2 training pairs and its test pair, with 3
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
`o0c2414cf33eb is Object(grid=[[3, 3, 8], [3, 7, 0], [5, 0, 0]], kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=6)`.
No rule reads or assigns `grid`, so every output state keeps its object's
input grid. All 3 implementations gained `grid`, and every snapshot replays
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
if $Object.grid.length is not $Object.height or any row in $Object.grid: row.length is not $Object.width:
    throw 'Object grid {{$Object.grid}} does not have {{$Object.height}} rows of {{$Object.width}} cells'
```

It holds every block's grid to its box: `height` rows of `width` cells each.
The rules below turn the block half a turn and move its box across the canvas.
A grid of another size, cropped wrongly or from another object, runs the body,
`throw 'Object grid {{$Object.grid}} does not have {{$Object.height}} rows of {{$Object.width}} cells'`,
and stops the run. No rule changes `width` or `height`, so the condition reads
them live. Every block of the dataset fills its box, so the rule throws for
none of them, and every snapshot is unchanged. An offline replay with the rule
in place reproduced all 3 stored output states. The first training
implementation with `height=4` stops the program with
`Object grid [[3,3,8],[3,7,0],[5,0,0]] does not have 4 rows of 3 cells`, along
with the line and column of that implementation. The rule also held when every
object of every pair was moved one cell right and down and turned a quarter
turn, as synthesis does, and encoded from its own cells. For it, the
[dataset grammar](../arc.ebnf) gained messages with several interpolations. The
message and the class default `'default'` are the dataset's only quotes; its
spaces and braces leave no bare-word spelling, so no quote-free NUC was
started. [`dataset.pdf`](../dataset.pdf) was regenerated. No solver run has
measured this version, so its difference is unknown, not zero.

On 22-Dec-2026, validation changed to compare the block's original position
and size with the canvas bounds before the half turn. It reports the block's
ID instead of its grid.

Later on 22-Dec-2026, at the user's request ("Not every dataset needs to have
validation throws and error like throwing clean up dataset and only leave or
impliment if validation is logical"), the validation rule was removed:

```nuc
if ($Object.x@first < 0 or $Object.x@first + $Object.width > canvas_width) or ($Object.y@first < 0 or $Object.y@first + $Object.height > canvas_height):
    throw 'Block {{$Object.id}} must fit on the input canvas'
```

It could never fail. The solver measures a block's position and size from its
cells on the input canvas, so a measured block always fits there. The
declarations now open with the first transformation rule, and the class
default `'default'` is the dataset's only quote. No other rule,
implementation, mask or stored state changed: an offline replay without the
rule reproduced the stored input and output states of all 3 instances. The
[dataset grammar](../arc.ebnf) is unchanged, because every form in it still
has a dataset that uses it, and [`dataset.pdf`](../dataset.pdf) was
regenerated. No solver run has measured this version, so its difference is
unknown, not zero.

## Runs

| Date | Dataset version | Runtime | Exit status | Difference | Elapsed |
| --- | --- | --- | --- | --- | --- |
| 2-Nov-2026 06:45 UTC | 1, per-color regions | `ed49ce3`, GitHub Actions run [41401913542](https://github.com/NucleoidAI/Nucleoid/actions/runs/41401913542) | 0 | 0 | 157s |
| 3-Nov-2026 11:01 UTC | 2, one whole block per pair | Accepted `7709519`, local | 0 | 0 | 1m 16.3s |

The first run is the **ARC puzzle report** workflow's
`bun --no-env-file run start 6150a2bd` on `ubuntu-latest`, with the commit's
debug runtime and a 30-minute limit. Its elapsed time is the workflow's wall
time for the puzzle, from the run's `arc-puzzle-report` artifact.

The second run was `bun start 6150a2bd` from `arc/`, run once by
`/arc-purposal` with a 30-minute limit. It used the primary checkout's debug
runtime (`nucleoid 1.0.0`), rebuilt with `cargo build` at `7709519`, whose
only source change since `4ad55da` is the REPL header in `src/terminal/`. The
dataset worker had captured the snapshots with the build before it. Rerun
with the rebuilt runtime before the solver run, the worker's check script
reproduced every input and output snapshot. The runtime's hash was the same
before and after the run, and the dataset the run read is byte for byte the
file `cc87228` committed. Elapsed is the solver's own report. Version 3 has
not been run; measuring it takes a new `/arc-purposal 6150a2bd` invocation,
which authorizes its one run.

None of these runs measured the orientation version of 6-Nov-2026: the user
chose offline verification for the batch, so its difference is unknown, not
zero.

## Open items

- **Every run saw the answer.** Resolved on 6-Nov-2026: the user decided this
  is intended, because the datasets are being prepared as few-shot examples
  and runs at this stage are not yet held-out tests. The ARC instructions now
  say so, and the suggested change to keep the running puzzle's test pairs out
  of `document(puzzle_id)` is withdrawn. `src/lib/llm.ts` sends
  `document(puzzle_id)` as few-shot context, and `src/dataset/dataset.ts`
  discards `puzzle_id`. Both prompts therefore held this puzzle's annotated
  test pair, expected output included, so neither exact match shows that the
  rule was inferred from the training pairs. While overwriting, the dataset
  worker also had version 1 at hand, which held the annotated test pair; it
  reports inferring the rules and the canvas mode from the training pairs.
- **Canvas size, resolved by version 3.** In versions 1 and 2 the model had
  to fill in `canvas_width` and `canvas_height` for the test instance,
  although `value()` in `src/visualizer.ts` sends only the cropped mask with
  `input_x` and `input_y`, not the test canvas's size. Since 4-Nov-2026
  every `nucleoid.run` call declares both at the start of its program, from
  the test input in the visualizer, and version 3 reads them from there, so
  the model no longer supplies them. This replaces the earlier suggestion to
  pass the test input's row and column counts to `visualizer.value`, which
  [ARC-NUC-d037b0a7](ARC-NUC-d037b0a7.md) also recorded.
- **Messages are not JSON-only.** `src/lib/llm.ts`, `src/analyzer.ts`, and
  `src/visualizer.ts` wrap JSON in text labels such as `few_shot:`,
  `train_dataset:`, and `input_x:`, while the ARC instructions require every
  message to parse as one JSON document. Suggested, not applied: build each
  message with `JSON.stringify` of one data object.
- **Comments in declarations.** Resolved on 6-Nov-2026: the user decided that
  natural-language `#` comments may reach the model only as part of
  `declarations`, and the ARC instructions now say so. Datasets with and
  without such comments both follow them, so nothing needs to change. On
  7-Nov-2026 the user also allowed them in `implementation`, and each
  implementation in this dataset now opens with comment lines that describe
  its object.
- **Committed.** `f771c15` committed version 3, its README paragraph, the
  solver change in `src/analyzer.ts`, `src/visualizer.ts`, and `src/app.ts`,
  and this record's updates.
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
