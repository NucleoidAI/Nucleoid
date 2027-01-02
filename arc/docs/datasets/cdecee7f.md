# Dataset cdecee7f

[Dataset](../../dataset/dataset.cdecee7f.json),
[progress record](../ARC-NUC-cdecee7f.md),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.cdecee7f.json` annotates the three original training pairs from
`data\training\cdecee7f.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.cdecee7f.json`, thirty-one cell instances in
total: six, seven, nine, and nine. Every input retains its original canvas, 10
by 10, and every output its own, 3 by 3, cell for cell. Each input shows single
colored cells, scattered over the grid, each in a column of its own. The output
takes them from left to right and winds them into a square: the first three fill
the top row from the left, the next three the middle row from the right, and the
last three the bottom row from the left again. Fewer than nine cells leave the
end of this path empty.

The whole picture falls short as an object, because its box and volume do not
say which color follows which. So each object is one cell, listed in reading
order. Its place follows from the number of cells to its left:

```nuc
if $Object.kind is l7544:
    $Object.cell_index is count cell in Object: cell.x@first < $Object.x@first
    $Object.x is [0, 1, 2, 2, 1, 0][$Object.cell_index % 6]
    $Object.y is Math.floor($Object.cell_index / 3)
```

A new row begins after every three cells, and the list is the path of
[`dataset.b0c4d837.json`](b0c4d837.md): three columns to the right, then three
back. The count reads the columns with `@first`, because the rules move the
cells.

The class is that of [`dataset.1e0a9b12.json`](1e0a9b12.md). It asks for no
color, because every cell keeps its own. `l7544` is a single cell, an object
with a volume of 1. The rules create only `kind` and `cell_index`, and
orientation is 0 in both states. `output_canvas` is `FIT`, because an output is
smaller than its input. It crops the bottom row that six cells leave empty, and
so does the solver's score. The rules were fixed from the training pairs before
the test pair was read, and they annotate it unchanged.

The validation rule asks for a single cell in a column of its own. Two cells in
one column would get the same place, and no pair shows which of them comes
first. An object of several cells would count only once, and every cell after it
would come too early. The message is the dataset's only quote.
