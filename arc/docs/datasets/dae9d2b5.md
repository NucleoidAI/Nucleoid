# Dataset dae9d2b5

[Dataset](../../dataset/dataset.dae9d2b5.json),
[progress record](../ARC-NUC-dae9d2b5.md),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.dae9d2b5.json` annotates the five exact original training pairs from
`data\training\dae9d2b5.json`, in order, followed by its two test pairs at the
same level, in the single canonical `dataset\dataset.dae9d2b5.json`, fourteen
whole panel-figure instances in total, two per pair. Every training input
retains its original 3 by 6 canvas and every training output its original 3 by 3
canvas; the test pairs also retain their exact source grids, and every pair
keeps its colors, positions, and zero cells. Each input shows two equal-width
panels side by side, a color-4 figure on the left and a color-3 figure on the
right; each object is the whole occupied figure of one panel, including
disconnected pieces, and zero cells are background. Each output overlays the
panels at matching panel coordinates and paints their union color 6, retaining a
cell when either or both figures occupy it. Registration follows the canvas, not
the figures' tight crops: their empty rows and columns remain aligned. The class
takes the optional `kind` first, then `x`, `y`, `width`, `height`,
`orientation`, and `volume`, the number of the figure's cells, with no color,
panel index, cell list, or canvas-size parameter. Every implementation passes
its figure's kind as a bare word, `kind=l9100` for every figure, so no instance
takes the default. The class, the rules, and the implementations write every
assignment with `is`, as the other datasets do: a bare kind reads as its own
text only inside the value of an `is` assignment, as the item words of
[NUC 95](../../../docs/nuc-0095.md), so an implementation written with `=` that
passes `kind=l9100` raises `ReferenceError: l9100 is not defined`, while the
`is` spelling builds the same syntax tree and gives the same states. Training
figure boxes are 2 or 3 columns wide and 2 or 3 rows tall, and translation and
recoloring leave each figure's own `width` and `height` unchanged. Both
class-level rules select the panel figures by their kind with the comparison
`is` of [NUC 86](../../../docs/nuc-0086.md), so an object of any other kind is
left alone. One conditional rule,
`if $Object.kind is l9100 and $Object.x@first >= canvas_width / 2:`, moves only
a right-panel figure with `$Object.x is $Object.x@first - canvas_width / 2`;
`is` binds more tightly than `and`, and the `@first` anchor reads the figure's
input origin without cumulative movement. The other rule,
`if $Object.kind is l9100:`, introduces only `fill_color`, absent from input
states, as `$Object.fill_color is 6`, the common color of every occupied output
cell. Their conditions differ, so both rules stand: separate `if` rules with the
same condition replace each other, and the move joins the kind test to its own
condition with `and` rather than a nested `if`. No rule changes `kind`, so the
conditions read it without an `@first` anchor. The rules leave `y`, size,
orientation, and kind unchanged and need no population query: the canvas
determines registration, while identically colored masks compose the union
regardless of their order. The rules give the same states in reverse order, in
either instance order, and when they are declared after the instances. Native
snapshots start with the pair's input `canvas_width` and `canvas_height`. For
each input state, run the class and one implementation. For output states, run
the class, all declarations and both implementations, then `Object[:]`. The kind
`l9100` is a single shape, as in `dataset.28bf18c6.json`, in both states. Other
kinds, including `default` when an implementation leaves out `kind`, are left
alone. No pair uses the default. Both instance masks retain their respective
pair's complete canvas and pad every other cell with `0`; merging the input
masks and the overlapping output masks reproduces every pair. Each output
state's position equals its mask's nonzero bounding-box origin. `output_canvas`
is `FIT`, because each training output is the union's tight crop rather than the
larger two-panel input canvas. The two training corners point northwest, at 315,
and the other training figures take 0; every figure keeps its orientation
because none turns. The seven pairs keep the older instance fields `input_x`,
`output_x`, `input_y`, `output_y`, `input_orientation`, and
`output_orientation`, which most datasets leave out. The test pairs use these
same training-derived declarations without revision.

The declarations open with the validation rule
`if $Object.width > canvas_width / 2:`, which holds every panel figure to the
width of one panel, half the canvas: the rule below moves a figure of the right
panel onto the left one by its left edge, which keeps the figure whole only
when it lies within a panel. A wider figure triggers
`throw 'Figure {{$Object.id}} is wider than half of the canvas'`.
No rule changes `width`, so the condition reads it live.
