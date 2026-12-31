# Dataset 3aa6fb7a

[Dataset](../../dataset/dataset.3aa6fb7a.json),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.3aa6fb7a.json` annotates the two original training pairs from
`data\training\3aa6fb7a.json`, in order, followed by its test pair at the same
level, in the single canonical `dataset\dataset.3aa6fb7a.json`, nine corner
instances in total: two, three, and four per pair. These are the genesis
puzzle's own exact pairs; the four shared genesis datasets keep their
synthesized varieties unchanged, and this file adds no pair to them. Every input
and output retains its original 7 by 7 canvas, with its colors, positions, and
zero cells. Each input shows separate color-8 corners on a zero background, none
touching another even at a corner; each object is one whole corner, three cells
of a 2 by 2 box that meet at its vertex. Each output keeps every corner in place
and paints color 1 into the open cell of its box, diagonally across from its
vertex, completing a 2 by 2 square, as the inside markers of
`dataset.extension.json` do for its 3 by 3 corners. The class takes the optional
`kind` first, then `x`, `y`, `width`, `height`, `orientation`, `volume`, and
`color`. For every corner, `width` and `height` are the column and row counts of
its input mask's nonzero bounding box, 2 and 2, `volume` is the number of its
nonzero cells, 3, and `color` is 8. Each implementation passes `kind=l6747`
first and `width=2, height=2` right after `y`, as in
`kind=l6747, x=1, y=1, width=2, height=2, orientation=225, volume=3, color=8`
for the first training corner, so no instance takes the default. One class-level
`if` block holds every rule and selects the objects by their kind,
`if $Object.kind is l6747:`, with the comparison `is` of
[NUC 86](../../../docs/nuc-0086.md), with no color condition and no population
query, because every corner changes alike and independently of the others; the
condition reads the live kind, which never changes, because no rule assigns
`kind`. In the block, `$Object.marker_color is 1` introduces `marker_color`,
which is absent before the rules run, and
`$Object.volume is $Object.volume@first + 1` counts the marker's cell, 4 in all.
The two rules share one block because separate `if` rules with the same
condition text replace each other, so two blocks headed
`if $Object.kind is l6747:` would keep only the last rule. The marker fills a
cell of the corner's own box, so the rules leave `x`, `y`, `width`, `height`,
`orientation`, and `color` unchanged; each output state changes only `volume`,
keeps its input kind, and adds `marker_color` to its input state's keys. An
object of any other kind, such as the default `default` or an invented kind such
as `l5555`, matches no guard, so no rule changes it, its output state equals its
input state, and the rules raise no error. The default applies to no pair. After
`canvas_width` and `canvas_height`, run the class and one implementation for an
input snapshot. For output states, run the class, all declarations and the
pair's implementations together, followed by `Object[:]`. Kinds identify the
geometry: `l6747` is a corner, as in `dataset.core.json` and
`dataset.extension.json`, which keeps that kind with its inside marker. Input
masks retain each pair's full 7 by 7 input canvas and output masks its full 7 by
7 output, padded with `0` outside the object and its marker; merging them
reproduces each pair's input and output. The `output_x`/`output_y` fields equal
the input box's origin and `output_value.x`/`output_value.y`, and each output
state's `width` and `height` are the completed square's box. `output_canvas` is
`EXACT`, because every output keeps its input's 7 by 7 canvas. Each corner
points toward its vertex, at 45 when the vertex is at the top right of its box,
135 at the bottom right, 225 at the bottom left, and 315 at the top left, and
keeps that orientation with its inside marker: the training corners point at 225
and 45, and at 45, 225, and 135, and the test corners at 45, 315, 225, and 135,
so only the test pair has a corner at 315. The declarations write their
assignments with `is` and their kinds as bare words, with no quoted string, and
the implementations pass their kinds as bare words too, so the class default
`'default'` is the dataset's only quote. The test pair follows the training
pairs at the same level and is annotated by the same rules.

The dataset has no validation rule. Until 22-Dec-2026 it required exactly one
free cell in each object's box,
`if $Object.width * $Object.height is not $Object.volume@first + 1:`. No rule
needs that: the marker takes one cell, and a corner of any size leaves at
least one free, as the 3 by 3 corners of `dataset.extension.json` show. Only
a block, a line or a point has none, and that is no corner. Without a kind
guard the check also threw for an object of another kind, which the rules
leave as it is.
