# Dataset bdad9b1f

[Dataset](../../dataset/dataset.bdad9b1f.json),
[progress record](../ARC-NUC-bdad9b1f.md),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.bdad9b1f.json` annotates the two original training pairs from
`data\training\bdad9b1f.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.bdad9b1f.json`, six line instances in total,
two per pair. Every input and output retains its original 6 by 6 canvas, cell
for cell. Each input shows two short lines, a vertical one of color 8 and a
horizontal one of color 2. Each output runs both through the whole grid as a
cross, with color 4 in the cell where they meet. The whole picture falls short
as an object, because its box does not say in which corner the lines would meet
or which color each has. So each object is one line, two cells in the input and
six in the output.

One `if` per kind gives the horizontal line the whole width of the canvas and
the vertical one its whole height, whichever way they grow. An `if` for both
kinds says where they meet:

```nuc
$Object.crossing is [(the column in Object: column.kind is l8001).x, (the row in Object: row.kind is l3058).y]
```

`crossing_color` is 4, and `volume` is the width times the height. Both lines
draw the crossing, because the pairs give no reason to prefer one: each output
mask has 6 cells, the two overlap in that one, and merging them in either order
gives the 11 cells of the output. The rules create `kind`, `crossing`, and
`crossing_color`. Orientation stays the line's axis, 0 or 90. The class, the
`else`, and the output canvas, `EXACT`, are as in `dataset.46442a0e.json`. The
rules were fixed from the training pairs before the test pair was read, and they
annotate it unchanged.

The validation rule
`if not exactly 1 line in Object: line.kind is $Object.kind:` requires each
object to be the only one of its kind. With two lines in one direction, `the`
would leave a `null` in `crossing`. The rule also refuses two `unknown` objects,
such as a line described cell by cell, but not a line without a partner, for the
reason that the [page of `dataset.f76d97a5.json`](f76d97a5.md) gives.
