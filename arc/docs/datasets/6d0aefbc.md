# Dataset 6d0aefbc

[Dataset](../../dataset/dataset.6d0aefbc.json),
[progress record](../ARC-NUC-6d0aefbc.md),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.6d0aefbc.json` annotates the four original training pairs from
`data\training\6d0aefbc.json`, in order, followed by its test pair, five block
instances in total, one per pair. Every input retains its original 3 by 3 canvas
and every output its original 3 by 6 canvas, 3 rows of 6 columns, with their
colors and positions. No cell is zero: each grid is one block of colors 1, 6,
and 8, only 1 and 6 in the fourth training pair, so each object is that whole
block, the figure seen first, and its box is the whole canvas. Each output sets
the block beside its left-right mirror image: the input reappears unchanged in
the left three columns, and its column c reappears as column 5 - c, so every
output row reads the same from right to left as from left to right. Repeating
the block to the right without mirroring it reproduces no training output,
because no training block is left-right symmetric, and neither does setting its
half turn or its top-bottom mirror image to the right, or its mirror image on
its left. Every block fills its canvas, so its own right edge is the canvas's
right edge: the canvas-edge rule of `dataset.c9e6f938.json`,
`$Object.width is 2 * (canvas_width - $Object.x@first)`, and doubling the
block's own width give the same 6 columns in every training pair, and the rules
take the latter, which reads only the block. These choices were fixed from the
training pairs before the test pair was read; the test block happens to be
left-right symmetric, and the same rules annotate it. The class takes the
optional `kind` first, then `x`, `y`, `width`, `height`, `orientation`, and
`volume`. `width` and `height` are the column and row counts of the block's box,
the nonzero bounding box of its input mask, and `volume` the number of its
nonzero cells, 3, 3, and 9 in every pair, with no color, parts list, or canvas
size, because the rules need none: the block's cells travel in its masks. Its
class declaration is that of `dataset.6150a2bd.json`. No instance takes the
default: each implementation passes
`kind=l9100, x=0, y=0, width=3, height=3, orientation=0, volume=9`. One
class-level `if` case, `if $Object.kind is l9100:`, selects the blocks of kind
`l9100`, and the two rules of its body turn each such block into the figure it
forms with its mirror image: `$Object.width is $Object.width@first * 2` makes
the figure twice as wide as the block, 6 columns, as `dataset.28bf18c6.json`
multiplies its shape's width by its copies, and
`$Object.volume is $Object.volume@first * 2` counts the block's cells with their
mirror images. The condition reads the live kind, which never changes, because
no rule assigns `kind`, so each block keeps its input kind in its output. The
two rules share the one case because separate `if` rules with the same condition
text replace each other, as
[Control Flow](../../../docs/README.md#8-control-flow) in the language reference
states, so a case per rule would keep only the last. A block of any other kind,
the default `default` or an invented kind such as `l5555`, matches no case, so
the rules leave it unchanged: its output state equals its input state. The rules
leave `x`, `y`, `height`, and `orientation` unchanged, because the figure keeps
the block's top-left corner and rows, and state no `mirror_axis`, because the
box grows only in `width`, to the right. Each grid holds a single block and
shows no relation between objects, so no population operation appears, and the
case needs no exclusion of other kinds. The rules create no property, so input
and output states share the same keys and differ only in `width` and `volume`,
and the rules give the same states with the case's rules in reverse order and
with the case declared after the instance. Native snapshots start with the
pair's `canvas_width` and `canvas_height`, and output snapshots are captured
with the pair's implementation followed by `Object[:]`. Kinds identify the
geometry: `l9100` is a single shape, as in `dataset.6150a2bd.json`, which each
block keeps when it grows into its figure, as in `dataset.c9e6f938.json`. Input
masks retain each pair's full 3 by 3 input canvas and output masks the complete
3 by 6 output; with one block per grid, each mask equals its pair's grid, and
merging them reproduces each pair's input and output. Each output state's `x`,
`y`, `width`, and `height`, 0, 0, 6, and 3, are the figure's nonzero bounding
box in its output mask. `output_canvas` is `EXACT`: the composed canvas starts
at the input's 3 by 3 dimensions and grows right to retain the figure placed
from column 0, giving the 3 by 6 outputs, as `dataset.c9e6f938.json` grows its
canvas right. `FIT` would compose the same outputs, because each output's
nonzero cells span its canvas, but the outputs keep the input's origin and cut
nothing from a larger canvas. Orientation is 0 in both states: each block, every
cell of its box colored, is neither a line, a corner, nor a chevron, and its
mirror image is part of the figure, not a turn. The test pair follows the
training pairs at the same level and is annotated by the same rules.

The declarations open with the validation rule
`if $Object.x + $Object.width@first is not canvas_width:`, which holds every
block to the right edge of its canvas: the rule below doubles its width, and
the mirrored copy lies against the input's right edge only when the block
reaches it. The check reads the original width with `@first`. A block that
misses the edge triggers
`throw 'Object {{$Object.id}} must reach the right edge of the canvas'`.
