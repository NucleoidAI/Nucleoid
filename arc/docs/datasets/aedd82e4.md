# Dataset aedd82e4

[Dataset](../../dataset/dataset.aedd82e4.json),
[progress record](../ARC-NUC-aedd82e4.md),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.aedd82e4.json` annotates the four exact original training pairs from
`data\training\aedd82e4.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.aedd82e4.json`, sixteen figure instances in
total (2, 3, 3, and 3 per training pair and 5 in the test pair). Every input and
output retains its original canvas, colors, positions, and zero cells: 3 by 3, 4
by 4, 5 by 4, and 3 by 3 in the training pairs and 5 by 4 in the test pair, rows
by columns. Each input shows a few color-2 figures on a background of zero
cells, and its output leaves the whole scene in place and recolors only the lone
cells: every figure of a single cell turns color 1, 6 of the 11 training
figures, while every larger figure keeps color 2. Each object is one whole
figure, the unit seen first, whose cells touch through edges, listed in reading
order of each figure's first cell: a 2 by 2 block and a single cell in the first
training pair; a T of four cells and two single cells in the second; a C of five
cells, a single cell, and a row of three cells in the third; and a corner of
three cells and two single cells in the fourth. Cells that touch only at a
corner belong to separate figures, which the first and fourth training pairs
settle: each of their single cells touches another figure at a corner, so
joining cells across corners would make either input one figure of five cells,
with no single cell left to turn. The class takes the optional `kind` first,
then the standard entries `x`, `y`, `width`, `height`, `orientation`, and
`volume`, then `color` as its only descriptive scalar, as in
`dataset.9565186b.json`, with no cell list, output color, or canvas size.
`width` and `height` are the column and row counts of the figure's bounding box,
from 1 and 1 for a single cell to 3 and 2 for the T and 2 and 3 for the C, and
`volume` is its number of cells, 1 to 5. Every implementation passes
`kind=l9100`, a single shape, first, whatever the figure's outline and number of
cells, as in
`kind=l9100, x=0, y=2, width=1, height=1, orientation=0, volume=1, color=2` for
the first training pair's single cell, so no instance takes the default, and no
label sets apart the figures that change. The one-cell regions of
`dataset.9565186b.json`, `dataset.9af7a82c.json`, and `dataset.d631b094.json`
take `l9100` the same way; `l7544`, a single point, belongs to datasets whose
objects are all points, such as `dataset.d037b0a7.json`. One conditional
class-level rule, `if $Object.kind is l9100 and $Object.volume is 1:` with the
body `$Object.color is 1`, states the whole transformation and its reason: every
figure made of one cell is color 1. Nucleoid itself makes the distinction, from
a property that the solver measures on the figure's own cells. The condition
joins a kind guard and the cell count with `and`, both with the comparison `is`
of [NUC 86](../../../docs/nuc-0086.md), and reads live values, because no rule
changes the kind or `volume`; the rule reads no color, so it rewrites `color`
without an `@first` anchor. It needs no test of `width` or `height`, because one
cell fills a 1 by 1 box, and no `else`, which would only restate the color that
the larger figures already have. The figure's own count decides, not its rank
among the figures: the row of three in the third training pair has fewer cells
than the C, yet it keeps its color, so the comparison of
`dataset.9565186b.json`, which turns every outnumbered region, would turn the
row as well. The training pairs alone also fit turning the smallest figures of
each pair, because every training input holds a single cell, and turning every
figure of fewer than three cells, because no training figure has two; the rule
names the only cell count that changes in any training pair, a choice fixed from
the training pairs before the test pair was read. Each figure changes on its
own, whatever else its grid holds, so no population operation appears, and the
states are the same in every instance order, with the rule declared before or
after the instances. An `if` that looked for the smallest figure would depend on
that order: a class-level `if` keeps its effect when its condition later turns
false, so a large figure constructed before any smaller one would stay color 1.
The dataset has no validation rule, because the solver measures `volume` itself
and no relation between figures enters the rule. An object of any other kind,
such as the default `default` or an invented kind such as `l5555`, does not
match the guard, so even a single cell of that kind keeps its input state, and
the rule raises no error. The rule creates no property and leaves `x`, `y`,
`width`, `height`, `orientation`, `volume`, and the kind unchanged, since a
figure keeps its cell when it changes color, so input and output states share
the same keys, and a recolored figure's output state differs from its input
state only in `color`. Native snapshots start with the pair's `canvas_width` and
`canvas_height`, and output snapshots are captured with all of the same pair's
implementations together, followed by `Object[:]`. Input masks retain each
pair's full-size input canvas and output masks the complete output, each padded
with `0` outside its figure; merging them reproduces each pair's input and
output. `output_value.x` and `output_value.y` record the figure's nonzero
bounding-box origin, unchanged from its input. `output_canvas` is `EXACT`
because each output keeps its input's canvas; the figures of every output reach
all four of its edges, so `FIT` would frame the same grids. Orientation is the
direction each figure points, the same in both states because no figure turns:
90 for the rows of three and two cells, horizontal lines without a head; 315 for
the fourth training pair's corner and 45 for the test pair's, which point toward
their vertices at the top left and top right of their boxes; and 0 for the
single cells, the block, the T, and the C. The test pair follows the training
pairs at the same level and is annotated by the same rules. The kinds of the
guard and of the implementations are bare words, so the class default
`'default'` is the dataset's only quote.
