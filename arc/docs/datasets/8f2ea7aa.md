# Dataset 8f2ea7aa

[Dataset](../../dataset/dataset.8f2ea7aa.json),
[progress record](../ARC-NUC-8f2ea7aa.md),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.8f2ea7aa.json` annotates the three original training pairs from
`data\training\8f2ea7aa.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.8f2ea7aa.json`, four figure instances in
total, one per pair. Every input and output retains its original canvas, 9 by 9,
cell for cell. Each grid is a board of three by three tiles, each of 3 by 3
cells. One tile of the input holds a figure of four or five cells in one color,
whose box fills the tile. The output repeats it: each cell of the figure stands
for the tile in the same place on the board, which shows the whole figure, and
the other tiles are empty.

The object is the whole figure, the shape seen first, whether its cells touch or
not. One `if` turns it into the board:

```nuc
if $Object.kind is l9100:
    $Object.x is ($Object.tile_size + 1) * ($Object.x@first % $Object.tile_size)
    $Object.width is $Object.width@first + $Object.tile_size * ($Object.width@first - 1)
    $Object.volume is $Object.volume@first ** 2
```

`y` and `height` follow in the same way. These are the rules of
[`dataset.007bbfb7.json`](007bbfb7.md), whose whole input is one tile. Here it
has nine, and the remainder gives the figure's place in its own, so it does not
matter which of them holds the figure.

`$Object.tile_size is Math.sqrt(canvas_width)` states why a cell can stand for a
tile: the board has as many tiles in a row as a tile has cells. The figure's box
would do as the tile in every pair, but not for a figure that leaves an edge of
its tile empty, which no pair shows.

The kind `l9100`, a whole figure, asks for a box inside one tile. Any other
object gets no cell, such as the solver's practice copies, which reach over the
edges of their tile after a move by one cell. The rules create only `kind` and
`tile_size`, and orientation is 0 in both states, because every figure is a
pattern. `output_canvas` is `EXACT`. The rules were fixed from the training
pairs before the test pair was read, and they annotate it unchanged.

The validation rule is that of `dataset.007bbfb7.json`: a figure is alone on its
canvas, because a part of it would be repeated only in the tiles of its own
cells. Its message is the dataset's only quote.
