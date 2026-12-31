# Dataset a3df8b1e

[Dataset](../../dataset/dataset.a3df8b1e.json),
[progress record](../ARC-NUC-a3df8b1e.md),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.a3df8b1e.json` annotates the three original training pairs from
`data\training\a3df8b1e.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.a3df8b1e.json`, four point instances in total,
one per pair. Every input and output retains its original canvas of 10 rows and
2, 3, 4, and 5 columns, cell for cell. Each input shows a single cell in the
lower left corner. In the output a line climbs from it to the top of the grid,
one row up and one column across at a time, and turns back at each side edge,
like a ball between two walls.

The training pairs settle this. Of 42,336 ways for the point to climb, eight
give all three outputs, all with this line. They differ in what no pair shows:
whether it ends at the top edge or after ten rows, whether it takes the point's
color or always color 1, and which way a point in an inner column would start.
The rules climb to the top edge in the point's color, and to the right first.

Each object is that point, the only figure in the input, and it grows into the
whole line, so nothing finer is needed. But a box and a volume do not say where
a line turns: 931,502 figures with one cell in each row share those of the third
output. So the rules also list the line's columns. The class, the masks, and the
snapshots are as in `dataset.46442a0e.json`. One `if $Object.kind is l7544:`
gives the line its course and then its box:

```nuc
$Object.round_trip is (0..<canvas_width).concat((1..<canvas_width - 1).reverse())
$Object.columns is (0..=$Object.y@first).map(row => $Object.round_trip[($Object.x@first + $Object.y@first - row) % $Object.round_trip.length])
$Object.x is min of $Object.columns
$Object.y is 0
$Object.width is $Object.columns.distinct().length
$Object.height is $Object.columns.length
$Object.volume is $Object.height
```

The first statement lists the columns of one trip across the grid and back,
`[0, 1, 2, 3, 2, 1]` in the third training pair. The second gives each row, from
the top edge down to the point, its column on that trip, which starts over as
often as the rows need. The box follows from the list, so it also fits a line
that ends before it reaches the other side. Each statement has to come after
those it reads. `orientation` stays 0, because a zigzag points nowhere. A last
case, `if $Object.kind is unknown:`, leaves any other object no cell.
`output_canvas` is `EXACT`. The rules create `kind`, `round_trip`, and
`columns`. They were fixed from the training pairs before the test pair was
read, and they annotate it unchanged.

The dataset has no validation rule, because a point gets its line wherever it
lies. Offline, `agentic` refused 243 of 282 descriptions of the training points
with one thing wrong, and the other 39 still gave the right output. It refuses
the three that leave out the volume only when their line is drawn. With an
`else` instead of the last case they would pass and draw nothing. A single cell
leaves no other way to divide a grid into objects. The solver's synthesized
copies lie in the second column of a grid of 11 rows, and each line starts at
its copy. Of a line that no learned pair shows, `agentic` measures only the box
and the volume, so it did not notice one drawn upside down or mirrored. That is
why the columns are listed from the top, in the order in which a grid is
written.
