# ARC-NUC-6d0aefbc -- Block Beside Its Mirror Image

Progress record for ARC training puzzle `6d0aefbc`: its instruction dataset,
the solver and Nucleoid changes it needed, its runs, and what is still open.

| Item | Status |
| --- | --- |
| Puzzle | [`data/training/6d0aefbc.json`](../data/training/6d0aefbc.json) |
| Instruction dataset | [`dataset.6d0aefbc.json`](../dataset/dataset.6d0aefbc.json): the puzzle's 4 original training pairs and its test pair, 5 block instances, 1 in each pair; committed with this record; colors written as letters on 8-Nov-2026; respelled on 8-Nov-2026 with the `is` assignments of NUC 93 and bare words, every snapshot unchanged; colors written as numbers again on 8-Nov-2026; `volume` added as the sixth standard entry on 17-Nov-2026; since 27-Nov-2026 every rule is guarded by kind; since 27-Nov-2026 no rule changes `kind`, so every output keeps its input kind; one synthesized use case of kind `unknown` followed the last pair from 27-Nov-2026 until the user removed it on 28-Nov-2026 |
| Output canvas | `EXACT` |
| Nucleoid enhancements | None requested, so no proposal strategy was selected and strategy learning did not apply; the width rule uses the class-level `@first` anchor of [NUC 55](../../docs/nuc-0055.md), built on the state versions of [NUC 53](../../docs/nuc-0053.md) |
| Solver changes | None applied or suggested; the JSON-only message question carried over from earlier records stays open; since 8-Nov-2026 every respelled dataset needs `is` assignments, which `src/lib/nucleoid.ts` enabled with `--is-assignment` until `d945213` made them the default; since 17-Nov-2026 `Matrix.locate` measures each object's `volume`, which `object.implementation` receives as `input_volume` |
| Solver runs | 1 local run on 7-Nov-2026: exit 0, difference 0; none of the 8-Nov-2026 `is` version |
| Updated | 22-Dec-2026 |

## Puzzle

Each training input is a 3 by 3 canvas with no zero cell, one block of
colors 1, 6, and 8, only 1 and 6 in the fourth pair. Each output is a 3 by 6
canvas, twice as wide, that sets the block beside its left-right mirror
image: the input reappears unchanged in the left three columns, and its
column c reappears as column 5 - c, so every output row reads the same from
right to left as from left to right. The block fills its canvas, so its own
right edge is the canvas's right edge and the line it is mirrored across. The
output keeps the input's 3 rows and its origin and grows only to the right,
so the dataset is `EXACT`.

`/arc-purposal` chose this puzzle by default: among the 374 training puzzles
other than the genesis puzzle `3aa6fb7a` and those with a dataset, its
largest training matrix has the fewest cells, 18, with 108 cells in all its
training matrices. `6fa7a44f` tied on both measurements and came after it by
ID; the next, `dae9d2b5`, has 18 and 135. The puzzle makes the change of
[ARC-NUC-c9e6f938](ARC-NUC-c9e6f938.md), which mirrors a one-color pattern
across the same edge, on a canvas the block fills, and it is the left-right
counterpart of [ARC-NUC-8be77c9e](ARC-NUC-8be77c9e.md), which stacks its grid
over its top-bottom mirror image.

## Gestalt overview

- **Whole grid.** A small 3 by 3 canvas filled edge to edge with colors 1,
  6, and 8; the output is the same grid on the left and its reflection on the
  right, a 3 by 6 canvas that is symmetric about its vertical center line.
- **Figures.** The whole block is the figure seen first, one per grid: no
  cell is zero, so the block is the canvas.
- **Relations.** The block fills its canvas, so its right edge is the
  canvas's right edge, the line it is mirrored across. Each grid holds one
  block, so no relation between objects arises.
- **Change.** The canvas doubles to the right, and the block is joined by its
  reflection across its right edge, keeping its colors, its rows, and its
  place.
- **World model.** One object per grid, the whole block, the figure seen
  first. Its box doubles in width to hold the block and its reflection, so
  nothing finer was needed. Before it read the test pair, the worker set
  aside a plain copy placed to the right, a half turn or a top-bottom mirror
  image placed to the right, and a mirror image placed on the left, none of
  which reproduces any training output, because no training block is
  symmetric in those ways. Color regions or single cells would be finer than
  the training pairs need.

## Dataset

The single dataset holds the four original training pairs in source order,
followed at the same level by the puzzle's test pair, which the same rules
annotate. Each object is one whole block: an instance of
`Obj(x, y, width, height, orientation)` with only the standard entries, whose
initial tag `l9100` is the single shape; its declaration, comments included,
is that of `dataset.6150a2bd.json`. The class takes no descriptive property:
the block's cells and colors travel in its masks, so there is no color, parts
list, canvas size, or matrix of cells. Two unconditional class-level rules
turn every block into the figure it forms with its mirror image:

```nuc
class Obj(x: int, y: int, width: int, height: int, orientation: int):
$Obj.tag = 'l6919'
$Obj.width = $Obj.width@first * 2
```

`l6919`, the tag of `dataset.c9e6f938.json`, is a shape beside its
left-right mirror image, symmetric about the vertical center line of its box.
`width` doubles from the block's input width, read with `@first`, so the
figure is 6 columns wide and its center line is the block's right edge. `x`,
`y`, `height`, and `orientation` stay as they were: the figure keeps the
block's top-left corner and rows, and the reflection is part of the figure
that `l6919` names, not a turn, so orientation is 0 in both states, as for
any block. The rules create no property and state no mirror axis, because the
tag and the doubled width already determine it. Each grid holds a single
block and shows no relation between objects, so no population operation
appears. Each rule carries `#` comment lines that describe it, and each
implementation opens with comment lines that name the block's colors in
reading order and its box, such as `# The whole block of colors 6, 1 and 8,`
and `# 3 by 3 at x 0, y 0` for the first training input. The
[README](../README.md#instruction-datasets) describes the dataset in full.

The training pairs cannot tell the canvas-edge rule of
`dataset.c9e6f938.json`, `$Obj.width = 2 * (canvas_width - $Obj.x@first)`,
from doubling the block's own width: every block fills its canvas, so both
give 6 columns in every pair. The worker took the doubling rule, which reads
only the block.

The caller passed the arc-dataset worker the declarative, higher-order, and
gestalt requirements, the orientation convention with its shared comment
line, the standard entries, and the six instance keys that every dataset has
had since `d0e3eed`, which the arc-dataset profile does not list yet. It
checked the handoff against those requirements and found that it met them,
so it sent nothing back. It reran the worker's offline check on the accepted
runtime, printing only each check's name and result, and all 146 checks
passed:

- the file parses, with the datasets' top-level, pair, and instance keys in
  their order, LF line endings, and the datasets' layout;
- the 4 training pairs and the test pair keep their original grids, in
  order;
- every mask keeps its full canvas, 3 by 3 for inputs and 3 by 6 for
  outputs, holds only its grid's cells, and matches its snapshot's box, and
  the masks merge back into each grid;
- each model state reproduces its original output, the input beside its
  left-right mirror image;
- every input and output snapshot reruns exactly, also with the rules
  reversed and declared after the instance;
- the instance names are unique across all 30 JSON datasets.

After the run, the pull before this record's commit merged `64bc0c9`,
"Split long Rust files under a 500-line limit", which by its own account
moves the runtime's items verbatim into child modules, and the same 146
checks pass on a scratch build of the merged runtime as well.

The worker's other offline checks passed as well: `document()` includes the
dataset as the 12th of the 30 JSON instruction datasets, in filename order,
and with `--only-puzzle-dataset` it loads the four genesis datasets and this
one. The worker wrote the dataset, its README paragraph, between the
`dataset.6150a2bd.json` and `dataset.6e02f1e3.json` paragraphs, and the
puzzle's entry at the end of the **ARC Benchmark** workflow's list, its 27th
puzzle. The caller made the puzzle the solver's default in `src/app.ts`, in
place of the genesis puzzle `3aa6fb7a`, before the run.

### Letter colors

On 8-Nov-2026, at the user's request, every instruction dataset started
writing its colors as letters instead of numbers. `0` stays `0`, and every
other color is a letter of `ABCDEFGHI`, ranked by how often it occurs across
all of the dataset's input and output matrices, training and test pairs
together: `A` for the most used, then `B`, and so on, a tie going to the color
read first, as `Matrix.silhouette` ranks one matrix. This dataset writes its
colors as letters ranked by count: 6 as `A`, 1 as `B`, and 8 as `C`. Mapping
the letters back reproduces the puzzle's pairs cell for cell.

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

$Obj.tag is l6919

$Obj.width is $Obj.width@first * 2
```

`target is value` builds exactly the syntax tree of `target = value`. A bare
word reads the name of its spelling when one exists and otherwise stores its
own text: in the constructor, `this.x is x` reads the parameter `x`, and no
program of this dataset defines any of `l9100` and `l6919`, so those words
read as their own text. Implementations construct their instances with `is` as
well, as in
`objce22a605afee is Obj(x=0, y=0, width=3, height=3, orientation=0)`. Only the
spelling changed: the class, the rules' structure, the grids, masks,
positions, instance names, and snapshots are as before, and the world model
keeps its level, so the gestalt overview above still holds.

The rules now need a runtime at `ad45ba4`, the NUC 93 commit, or later, run
with `--is-assignment`, which `src/lib/nucleoid.ts` now passes to every
program; without the flag, `objce22a605afee is Obj(...)` reads as three
juxtaposed statements and raises `ReferenceError`. Offline, with the accepted
runtime at `4ac649b` (last runtime change `ad45ba4`), the flag reproduced all
5 input and 5 output snapshots of the 5 pairs, both in a direct replay and
through the solver's own `nucleoid.run`, and the previous version reproduced
them with and without the flag. No NUC was requested, so no proposal strategy
was selected and strategy learning did not apply. No solver run has used this
version.

### Number colors

On 8-Nov-2026, at the user's request, the letter colors were reverted, and the
dataset writes every color as its number again, as the puzzle's pairs hold it,
turning `A` back into 6, `B` into 1, and `C` into 8. The pair grids and both
instance masks hold numbers. The declarations and implementations name no
color, so they and the snapshots are unchanged.

The `is` assignments and bare words of the previous section are unchanged.
Offline, with the accepted runtime at `1a41ca7` (last runtime change
`f463d94`), all 5 input and 5 output snapshots of the 5 pairs replay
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
objce22a605afee is Obj(x=0, y=0, width=3, height=3, orientation=0, volume=9)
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
`this.kind is kind`, and its rules move instances to the kind `l6919` with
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
    $Obj.kind is l6919
    $Obj.width is $Obj.width@first * 2
    $Obj.volume is $Obj.volume@first * 2
```

At the user's request the guard reads the live kind, which gives the same states
although the rules change the kind. Rules that share a guard sit in one
`if` block, because a class-level `if` replaces an earlier one with the same
condition text. An object of any other kind, `unknown`, `default`, or an
invented one, matches no rule and keeps its input state, so the dataset needs no
rule of its own for it.

The dataset also ends with one synthesized use case, a new pair after its last
pair: a 3 by 3 object of 5 cells in colors 1, 6 and 8 at x 0, y 0 on a 3 by 3
canvas, at orientation 0, constructed as `obj1a9bda272b62 is Obj(x=0, y=0,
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
`objce22a605afee` is now `oce22a605afee`. Class references read `$Object`, and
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
`oce22a605afee is Object(kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=9)`.
Every snapshot replays unchanged, because the runtime orders a state's keys by
name and every implementation names its arguments.

### Kinds never change

On 27-Nov-2026, at the user's request, no rule changes `kind` any more. The
statement `$Object.kind is l6919` left the `if $Object.kind is l9100:` block, so
each block keeps its input kind, `l9100`, in its output state, and the guard
reads the live kind, which never changes. The rules now read:

```nuc
if $Object.kind is l9100:
    $Object.width is $Object.width@first * 2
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
describes, held one object of kind `unknown`, `o1a9bda272b62`; no rule names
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
`oce22a605afee is Object(grid=[[6, 6, 6], [1, 6, 1], [8, 8, 6]], kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=9)`.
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
if $Object.x + $Object.width@first is not canvas_width:
    throw 'Object grid {{$Object.grid}} does not reach the right edge of the canvas'
```

It holds every block to the right edge of its canvas: the rule below doubles
its width, and the mirrored copy lies against the input's right edge only when
the block reaches it. It reads the input width with `@first`, because that rule
doubles it. A block that stops short of the edge runs the body,
`throw 'Object grid {{$Object.grid}} does not reach the right edge of the canvas'`,
and stops the run. Every block of the dataset fills its 3 by 3 canvas, so the
rule throws for none of them, and every snapshot is unchanged. An offline
replay with the rule in place reproduced all 5 stored output states. The first
training implementation with `width=2` stops the program with
`Object grid [[6,6,6],[1,6,1],[8,8,6]] does not reach the right edge of the canvas`,
along with the line and column of that implementation. The rule also held when
every object of every pair was moved one cell right and down and turned a
quarter turn, as synthesis does, and encoded from its own cells. The
[dataset grammar](../arc.ebnf) already derived it. The message and the class
default `'default'` are the dataset's only quotes; its spaces and braces leave
no bare-word spelling, so no quote-free NUC was started.
[`dataset.pdf`](../dataset.pdf) was regenerated. No solver run has measured
this version, so its difference is unknown, not zero.

On 22-Dec-2026, the right-edge check kept its original condition. Its
exception now identifies the block by ID instead of printing its grid.

Later on 22-Dec-2026, at the user's request ("Not every dataset needs to have
validation throws and error like throwing clean up dataset and only leave or
impliment if validation is logical"), the validation rules of all datasets
were reviewed, and this one stays unchanged, because it is logical: the rule
doubles a block's width, and the doubled block is the block beside its mirror
image only when the block reaches the right edge of the canvas. A correctly
measured block can stop short of that edge. The review removed the rule from
twenty-one of the 34 datasets and trimmed three, so the few-shot context no
longer shows a validation rule in every dataset; the
[README](../README.md#instruction-datasets) says when a dataset has one. In an
offline probe, a block two columns wide on a canvas of three threw the rule's
message with the object's ID, and the rule held again for every object of
every pair moved one cell right and down and turned a quarter turn, as
synthesis does. The dataset itself did not change, and no solver run has
measured the reviewed set, so its difference is unknown, not zero.

## Runs

| Date | Command | Runtime | Exit status | Difference | Elapsed |
| --- | --- | --- | --- | --- | --- |
| 7-Nov-2026 14:12 UTC | `bun start 6d0aefbc` | Accepted runtime at `363e5a5` (last runtime change `33a66ec`), local | 0 | 0 | 4m 7.1s |

The run was `bun start 6d0aefbc` from `arc/`, run once by `/arc-purposal`
with a 30-minute limit and `NUCLEOID_EXECUTABLE` unset, after
`bun install --frozen-lockfile` reported no changes. It used the primary
checkout's debug runtime (`nucleoid 1.0.0`), built with `cargo build` at the
start of the invocation, whose runtime sources last changed in `33a66ec`,
"NUC 88 Derivation Path Selections". The solver was the one committed at
`363e5a5`, "Remove input instances from visualizer prompts", with only its
default puzzle changed. The user committed `363e5a5` while the dataset was
being written, on top of `4909f30`, which amended the invocation's starting
revision `6880522`; neither changed the runtime, and no solver change was
uncommitted when the run started. The model settings were the committed
`qwen/qwen3.8-27b`, pinned to the `deepinfra/bf16` provider with caching
off, and each of the run's 21 model requests reported 0 cached input tokens.
`--only-puzzle-dataset` was off, so the calls that send few-shot examples
held all 30 instruction datasets, this dataset's annotated test pair among
them, as the ARC instructions intend while the datasets are prepared as
few-shot examples.

The run ended in an exact match, exit status 0 and difference 0, in 4m 7.1s
by the solver's own report; the runner recorded the process from 14:12:02.4
to 14:16:10.2 UTC. Its error log holds only bun's command line. The
runtime's hash was the same before and after the run, and no commit reached
the primary checkout during it. The invocation authorizes one run, so none
was repeated.

At 14:13:17 UTC, 74 seconds into the run, an edit outside the invocation
added `few_shot: () => ""` to three calls in `src/visualizer.ts`. The solver
had loaded its modules when it started, so the run used the committed file;
the user committed the edit after the run as `9f73238`, "Disable few-shot
examples in visualizer calls", which gives those three calls an empty
few-shot projection in later runs. A solver run started outside the
invocation rewrote `logs/6d0aefbc.log.json`, which Git ignores, at 14:16:46
UTC, 36 seconds after this run ended, so that file is not this run's log;
this run's own output stays in the invocation's session workspace. The
puzzle joined the **ARC Benchmark** workflow with this dataset, so no
workflow run is recorded yet.

## Open items

- **Messages are not JSON-only.** Carried over from
  [ARC-NUC-c9e6f938](ARC-NUC-c9e6f938.md) and
  [ARC-NUC-c8f0f002](ARC-NUC-c8f0f002.md): the messages that
  `src/lib/llm.ts`, `src/analyzer.ts`, and `src/visualizer.ts` build wrap
  JSON in text labels such as `few_shot_examples:`, `declarations:`, and
  `json_format:`, while the ARC instructions require every message to parse
  as one JSON document. It remains an open question for the user. This
  dataset does not depend on it.
- **Removed instance fields are still documented.** `d0e3eed` removed
  `input_x`, `output_x`, `input_y`, `output_y`, `input_orientation`, and
  `output_orientation` from every dataset, but the arc-dataset profile still
  lists them among an instance's keys, and parts of `arc/README.md` still
  describe them as dataset fields: the sentence after the analysis table
  that the dataset files keep every property, and the "3. Extract
  instances" text, which says the genesis datasets expose them on each
  instance. This dataset has the six keys the current datasets share.
  Updating the profile and the README is the user's call.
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
