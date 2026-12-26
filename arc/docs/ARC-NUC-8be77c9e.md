# ARC-NUC-8be77c9e -- Grid Stacked Over Its Mirror Image

Progress record for ARC training puzzle `8be77c9e`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/8be77c9e.json`](../data/training/8be77c9e.json) |
| Instruction dataset | [`dataset.8be77c9e.json`](../dataset/dataset.8be77c9e.json): the puzzle's 3 original training pairs and its test pair, 4 pattern instances, 1 in each pair; committed with this record; shared orientation comment added on 6-Nov-2026; descriptive `implementation` comments added on 7-Nov-2026; colors written as letters on 8-Nov-2026; respelled on 8-Nov-2026 with the `is` assignments of NUC 93 and bare words, every snapshot unchanged; colors written as numbers again on 8-Nov-2026; `volume` added as the sixth standard entry on 17-Nov-2026; since 27-Nov-2026 every rule is guarded by kind; since 27-Nov-2026 no rule changes `kind`, so every output keeps its input kind; one synthesized use case of kind `unknown` followed the last pair from 27-Nov-2026 until the user removed it on 28-Nov-2026 |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the rules use the `@first` anchors of [NUC 53](../../docs/nuc-0053.md) and [NUC 55](../../docs/nuc-0055.md) |
| Solver changes | None applied; one suggested and not applied, an output canvas framed on the world model's canvas size; the JSON-only message question carried over from earlier records stays open; since 8-Nov-2026 every respelled dataset needs `is` assignments, which `src/lib/nucleoid.ts` enabled with `--is-assignment` until `d945213` made them the default; since 17-Nov-2026 `Matrix.locate` measures each object's `volume`, which `object.implementation` receives as `input_volume` |
| Solver runs | 1 local run on 6-Nov-2026: exit 3, difference 3; none of the current version; none of the 8-Nov-2026 `is` version |
| Updated | 25-Dec-2026 |

## Puzzle

Each training input is a 3 by 3 canvas holding one pattern of color-1 cells
on a background of zero cells: 5, 4, and 2 cells in the three training
pairs. Each output is a 6 by 3 canvas, twice as tall, that stacks the input
over its top-bottom mirror image: the input reappears unchanged in the top
three rows, and its row r reappears as row 5 - r, so the output reads the
same from the bottom up as from the top down. The mirror line is the
canvas's bottom edge, not the pattern's: the first training pattern lies in
the top two rows above an empty bottom row, so two empty rows separate it
from its mirror image, while the second and third patterns reach the bottom
edge and meet theirs. The output keeps the input's 3 columns and grows only
downward, so the dataset is `EXACT`.

`/arc-purposal` chose this puzzle by default: among the 377 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset, its
largest training matrix has the fewest cells, 18, with 81 cells in all its
training matrices. `c9e6f938` ties on both measurements and follows it by
ID; the next, `c8f0f002`, has 18 and 90.

## Gestalt overview

- **Whole grid.** A small 3 by 3 canvas with one color-1 pattern; the output
  is the same grid on top and its reflection below, a 6 by 3 canvas that is
  symmetric about its horizontal center line.
- **Figures.** The whole color-1 pattern is the figure seen first, one per
  grid, including where its cells touch only at a corner, as the second
  training pattern's top-right cell does.
- **Relations.** The pattern sits against the canvas's edges: on the top row
  above an empty bottom row in the first pair, and against the bottom edge
  below an empty top row in the second and third. The canvas's bottom edge
  is the line the pattern is mirrored across.
- **Change.** The canvas doubles downward, and the whole grid is joined by
  its reflection across its bottom edge, so each pattern gains its mirror
  image below, keeping its color, its columns, and its place.
- **World model.** One object per grid, the whole pattern, the figure seen
  first. Its box grows down to hold the pattern and its reflection, so
  nothing finer was needed. The worker set aside mirroring across the
  pattern's own bottom edge, which fails the first training pair, and a plain
  copy or a half turn placed below, which fail all three, before it read the
  test pair.

## Dataset

The single dataset holds the three original training pairs in source order,
followed at the same level by the puzzle's test pair, which the same rules
annotate. Each object is one whole pattern: an instance of
`Obj(x, y, width, height, orientation)` with only the standard entries, whose
initial tag `l9100` is the single shape of `dataset.28bf18c6.json` and
`dataset.25ff71a9.json`. The class takes no descriptive property: the
pattern's cells travel in its masks, and the rules read the canvas's height
from the solver's `canvas_height`, so there is no color, parts list, canvas
size, or matrix of cells. Two unconditional class-level rules turn every
pattern into the figure it forms with its reflection:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int):
$Obj.tag = 'l7511'
$Obj.height = 2 * (canvas_height - $Obj.y@first)
```

`l7511`, a new tag, is a shape over its top-bottom mirror image, symmetric
about the horizontal center line of its box. `height` becomes twice the
distance from the pattern's top row to the canvas's bottom edge, so the
mirror line lies at the box's center: 6 rows for the first training pattern,
which starts on the top row, and 4 for the second and third, which start one
row down. The rule reads `canvas_height` as `dataset.d037b0a7.json` grows its
bars with `canvas_height - $Obj.y@first`, anchored with `@first` to read the
pattern's input row. `x`, `y`, `width`, and `orientation` stay as they were:
the reflection keeps the pattern's columns, the figure starts on the
pattern's top row, and the reflection is part of the figure `l7511` names,
not a turn. The rules create no property and state no `mirror_axis`, the
property of `dataset.74dd1130.json`, because the tag and the growing `height`
already determine the axis. Each grid holds a single pattern and shows no
relation between objects, so no population operation appears. The
declarations carry no `#` comments. The
[README](../README.md#instruction-datasets) describes the dataset in full.

The caller checked the handoff against the declarative, higher-order, and
gestalt requirements and found that it met them, so it sent nothing back. It
then ran its own check of the dataset's training pairs on the accepted
runtime, without reading the test pair, and all 61 checks passed:

- the file has the datasets' top-level and instance keys in their order,
  with LF line endings and no byte-order mark;
- each training pair's grids equal the originals, in order;
- every mask keeps its full canvas, 3 by 3 for inputs and 6 by 3 for
  outputs, holds only its grid's cells, and matches its x/y fields;
- every implementation passes the input box's `x`, `y`, `width`, `height`,
  and `orientation`, and every input and output snapshot reruns exactly;
- each output mask is its input mask over its row-reversed copy, and each
  output box's height is `2 * (canvas_height - y)`;
- the masks merge back into each grid, and the 242 instance names across
  the 27 JSON datasets are unique.

The worker's own offline checks, which also cover the test pair, all passed:
`document()` includes the dataset as the 15th of the 27 JSON instruction
datasets, in filename order, the rules reproduce every output, the
snapshots rerun with the rules reversed and declared after the instances,
and `bun run typecheck` and `bun run lint` pass.

The worker wrote the dataset, its README paragraph, and the puzzle's entry
in the **ARC puzzle report** workflow's list, its 24th puzzle, which leaves
the job's 170-minute timeout sufficient. The caller made the puzzle the
solver's default in `src/app.ts`, in place of `a9f96cdd`, before the run.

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
confirmed: each pattern is 0 in both states, the vertical line of the third
training pair by its axis and the others because they have no direction. Only
the comment line changed, so the class, the rules, the grids, masks,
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
only color, 1, as `A`. Mapping the letters back reproduces the puzzle's pairs
cell for cell.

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

$Obj.tag is l7511

$Obj.height is 2 * (canvas_height - $Obj.y@first)
```

`target is value` builds exactly the syntax tree of `target = value`. A bare
word reads the name of its spelling when one exists and otherwise stores its
own text: in the constructor, `this.x is x` reads the parameter `x`, and no
program of this dataset defines any of `l9100` and `l7511`, so those words
read as their own text. Implementations construct their instances with `is` as
well, as in
`obj4b7fccaa77ad is Obj(x=0, y=0, width=3, height=2, orientation=0)`. Only the
spelling changed: the class, the rules' structure, the grids, masks,
positions, instance names, and snapshots are as before, and the world model
keeps its level, so the gestalt overview above still holds.

The rules now need a runtime at `ad45ba4`, the NUC 93 commit, or later, run
with `--is-assignment`, which `src/lib/nucleoid.ts` now passes to every
program; without the flag, `obj4b7fccaa77ad is Obj(...)` reads as three
juxtaposed statements and raises `ReferenceError`. Offline, with the accepted
runtime at `4ac649b` (last runtime change `ad45ba4`), the flag reproduced all
4 input and 4 output snapshots of the 4 pairs, both in a direct replay and
through the solver's own `nucleoid.run`, and the previous version reproduced
them with and without the flag. No NUC was requested, so no proposal strategy
was selected and strategy learning did not apply. No solver run has used this
version.

### Number colors

On 8-Nov-2026, at the user's request, the letter colors were reverted, and the
dataset writes every color as its number again, as the puzzle's pairs hold it,
turning `A` back into 1. The pair grids and both instance masks hold numbers.
The declarations and implementations name no color, so they and the snapshots
are unchanged.

The `is` assignments and bare words of the previous section are unchanged.
Offline, with the accepted runtime at `1a41ca7` (last runtime change
`f463d94`), all 4 input and 4 output snapshots of the 4 pairs replay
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
obj4b7fccaa77ad is Obj(x=0, y=0, width=3, height=2, orientation=0, volume=5)
```

No rule reads or changes `volume`, so each output state keeps its input volume.
Offline, with the accepted runtime at `16ae8c2` (last runtime change
`1612d6c`), all 4 input and 4 output snapshots of the 4 pairs replay, each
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
`82fd893` (last runtime change `28eb973`), all 4 input and 4 output snapshots
of the 4 pairs replay unchanged, and the declarations, implementations, grids,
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
`fda179e`), all 4 input and 4 output snapshots of the 4 pairs replay unchanged
apart from that key, and the old and new datasets replay alike. The dataset
differs from the old one only in its 12 uses of the name, byte for byte.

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
    $Obj.height is 2 * (canvas_height - $Obj.y@first)
    $Obj.volume is 2 * $Obj.volume@first
```

At the user's request the guard reads the live kind, which gives the same states
although the rules change the kind. Rules that share a guard sit in one
`if` block, because a class-level `if` replaces an earlier one with the same
condition text. An object of any other kind, `unknown`, `default`, or an
invented one, matches no rule and keeps its input state, so the dataset needs no
rule of its own for it.

The dataset also ends with one synthesized use case, a new pair after its last
pair: a 3 by 3 object of 5 cells in color 1 at x 0, y 0 on a 3 by 3 canvas, at
orientation 0, constructed as `objbe03859f875d is Obj(x=0, y=0, width=3,
height=3, orientation=0, volume=5, kind=unknown)`. Its output state equals its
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
`obj4b7fccaa77ad` is now `o4b7fccaa77ad`. Class references read `$Object`, and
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
`o4b7fccaa77ad is Object(kind=l9100, x=0, y=0, width=3, height=2, orientation=0, volume=5)`.
Every snapshot replays unchanged, because the runtime orders a state's keys by
name and every implementation names its arguments.

### Kinds never change

On 27-Nov-2026, at the user's request, no rule changes `kind` any more. The
statement `$Object.kind is l7511` left the `if $Object.kind is l9100:` block, so
each pattern keeps its input kind, `l9100`, in its output state, and the guard
reads the live kind, which never changes. The rules now read:

```nuc
if $Object.kind is l9100:
    $Object.height is 2 * (canvas_height - $Object.y@first)
    $Object.volume is 2 * $Object.volume@first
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
describes, held one object of kind `unknown`, `obe03859f875d`; no rule names
`unknown`, so its output only repeated its input. The dataset again holds the
puzzle's original pairs alone, its 3 training pairs and its test pair, with 4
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
`o4b7fccaa77ad is Object(grid=[[1, 1, 0], [1, 1, 1]], kind=l9100, x=0, y=0, width=3, height=2, orientation=0, volume=5)`.
No rule reads or assigns `grid`, so every output state keeps its object's
input grid. All 4 implementations gained `grid`, and every snapshot replays
with the added `grid` and no other change.
The [dataset grammar](../arc.ebnf) now allows a list literal with one
item, as in this dataset's `[[1], [1]]`.
No solver run has measured the change, so its difference is unknown, not
zero.

### Validation rule

On 2-Dec-2026, at the user's request ("Add validation rule and if fails throw
error in each dataset, but try to make it more declarative"), the declarations
open with a validation rule, which throws when an object, whatever its kind,
breaks the assumption that the rules make:

```nuc
if $Object.grid.length is not $Object.height@first or any row in $Object.grid: row.length is not $Object.width:
    throw 'Object grid {{$Object.grid}} does not have {{$Object.height@first}} rows of {{$Object.width}} cells'
```

It holds every pattern's grid to its box: `height` rows of `width` cells each.
The rule below grows the box down over the mirrored copy, which reverses the
grid's rows. A grid of another size, cropped wrongly or from another object,
runs the body,
`throw 'Object grid {{$Object.grid}} does not have {{$Object.height@first}} rows of {{$Object.width}} cells'`,
and stops the run. It reads the input height with `@first`, because that rule
grows it; no rule changes `width`, so the condition reads it live. Every
pattern of the dataset fills its box, so the rule throws for none of them, and
every snapshot is unchanged. An offline replay with the rule in place
reproduced all 4 stored output states. The first training implementation with
`height=3` stops the program with
`Object grid [[1,1,0],[1,1,1]] does not have 3 rows of 3 cells`, along with the
line and column of that implementation. The rule also held when every object of
every pair was moved one cell right and down and turned a quarter turn, as
synthesis does, and encoded from its own cells. For it, the
[dataset grammar](../arc.ebnf) gained messages with several interpolations. The
message and the class default `'default'` are the dataset's only quotes; its
spaces and braces leave no bare-word spelling, so no quote-free NUC was
started. [`dataset.pdf`](../dataset.pdf) was regenerated. No solver run has
measured this version, so its difference is unknown, not zero.

On 22-Dec-2026, validation changed to require the original box's bottom
edge to lie within the input canvas. It reports the pattern's ID instead
of reading its grid.

Later on 22-Dec-2026, at the user's request ("Not every dataset needs to have
validation throws and error like throwing clean up dataset and only leave or
impliment if validation is logical"), the validation rule was removed:

```nuc
if $Object.y@first + $Object.height@first > canvas_height:
    throw 'Pattern {{$Object.id}} extends below the input canvas'
```

It could never fail. The solver measures a pattern's position and size from
its cells on the input canvas, so a measured pattern never extends below it.
The transformation rule already reads the distance to the bottom edge,
`canvas_height - $Object.y@first`, so a pattern that stops short of that edge
needs no check either. The declarations now open with the first transformation
rule, and the class default `'default'` is the dataset's only quote. No other
rule, implementation, mask or stored state changed: an offline replay without
the rule reproduced the stored input and output states of all 4 instances. The
[dataset grammar](../arc.ebnf) is unchanged, because every form in it still
has a dataset that uses it, and [`dataset.pdf`](../dataset.pdf) was
regenerated. No solver run has measured this version, so its difference is
unknown, not zero.

## Runs

| Date | Command | Runtime | Exit status | Difference | Elapsed |
| --- | --- | --- | --- | --- | --- |
| 6-Nov-2026 12:40 UTC | `bun start 8be77c9e` | Accepted runtime at `4772793` (last runtime change `7096171`), local | 3 | 3 | 2m 3.0s |

The run was `bun start 8be77c9e` from `arc/`, run once by `/arc-purposal`
with a 30-minute limit and `NUCLEOID_EXECUTABLE` unset, after
`bun install --frozen-lockfile` reported no changes. It used the primary
checkout's debug runtime (`nucleoid 1.0.0`), current with `cargo build` at
`4772793`, and the committed solver at `4772793` with only its default puzzle
changed. The model settings were the committed `qwen/qwen3.8-27b`, pinned to
the `deepinfra/bf16` provider. `--only-puzzle-dataset` was off, so the
few-shot context held all 27 instruction datasets, this dataset's annotated
test pair among them, as the ARC instructions intend while the datasets are
prepared as few-shot examples.

The run was no exact match: exit status 3, difference 3, in 2m 3.0s by the
solver's own report. The runner recorded the process from 12:40:11.7 to
12:42:15.2 UTC. Its error log holds only bun's command line and the script's
exit line, and it wrote `logs/8be77c9e.log.json`, which Git ignores. The
runtime's hash was the same before and after the run, and no commit reached
the primary checkout during it. The invocation authorizes one run, so none
was repeated, and nothing was revised from its output. `bun run typecheck`
and `bun run lint` passed with the new default after the run. The puzzle
joined the **ARC puzzle report** workflow with this dataset, so no workflow
run is recorded yet.

None of these runs measured the orientation version of 6-Nov-2026: the user
chose offline verification for the batch, so its difference is unknown, not
zero.

## Open items

- **The output canvas cannot keep a trailing empty row.** This evidence
  comes from the training pairs alone. Training outputs 2 and 3 are 6 by 3,
  and their bottom row is empty. `src/visualizer.ts` crops each predicted
  output instance to its nonzero cells and pads it to the input's 3 rows, or
  down to the object's lowest cell. `Matrix.frame` in `src/lib/Matrix.ts`
  then returns the merged result for `EXACT` and crops it for `FIT`. Composed
  that way, the second and third training outputs come out 5 rows tall, while
  the first comes out at its full 6. No dataset can close the gap, because an
  output mask holds only cells of its output, and that row has none.
  Suggested, not applied: add an `output_canvas` form whose width and height
  are Nucleoid expressions over `canvas_width` and `canvas_height`, here
  `canvas_width` and `2 * canvas_height`. The solver would evaluate them with
  the same canvas declarations and frame the merged result to exactly that
  size, in `src/app.ts`, `src/lib/Matrix.ts`, the `output_canvas` format in
  `src/analyzer.ts`, and the README's output-canvas description. `EXACT` and
  `FIT` would stay unchanged, and this dataset could adopt the new form in a
  later invocation.
  - Since 25-Dec-2026 `agentic` crops the expected output and the result to
    their nonzero cells before it compares them, so an empty edge no longer
    costs a match there. The composed canvas is unchanged, and `static` still
    compares whole grids. Of two local runs of `agentic` on 26-Dec-2026 (UTC),
    one matched; the other ended at difference 4, because the model drew the
    test object wrong.
- **Messages are not JSON-only.** Carried over from
  [ARC-NUC-a9f96cdd](ARC-NUC-a9f96cdd.md): `src/lib/llm.ts` sends its system
  messages as JSON, but the user and assistant messages that
  `src/analyzer.ts` and `src/visualizer.ts` build still wrap JSON in text
  labels, while the ARC instructions require every message to parse as one
  JSON document. It remains an open question for the user. This dataset does
  not depend on it.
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
  - Since 22-Dec-2026 twelve of the 34 datasets have a validation rule, not
    this one, and the others have none, so a run's few-shot context shows one
    only where a transformation depends on an assumption, and the model may
    write its own. The solver catches a thrown error in learning and
    prediction, where the attempt fails and retries, and in synthesis, where
    it does not retry: a rule that a moved and turned copy breaks, for example
    because the model encodes the copy inconsistently, drops that synthesized
    pair, and synthesis continues with the next one.
