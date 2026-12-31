# Dataset f25ffba3

[Dataset](../../dataset/dataset.f25ffba3.json),
[progress record](../ARC-NUC-f25ffba3.md),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.f25ffba3.json` annotates the two original training pairs from
`data\training\f25ffba3.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.f25ffba3.json`, three picture instances in
total, one per pair. Every input and output retains its original canvas of 10
rows and 4 columns, cell for cell. Each input shows one picture of three or four
colors that reaches all four edges of the grid's lower half, with 12 and 11
cells in the training pairs and 14 in the test pair. Above it the grid is empty.
In the output the picture stays, and the upper half shows its mirror image, so
the grid reads the same from the bottom up as from the top down.

The training pairs settle this. Of 100,000 ways to fill the rows of the upper
half with rows of the picture, as they are or reversed, four give the first
output, four the second, and only this one both. The pairs leave open what the
mirror line is, because the middle of the grid is also every picture's top edge.
The rules take the middle, as `dataset.8be77c9e.json` takes an edge of the grid,
because that mirrors every part of a picture to its place. Offline, all 498
other divisions of the training pictures that were tried gave the right output,
and over each object's own top edge none did.

Each object is that whole picture, the figure seen first, and since it is
mirrored as one, no finer object is needed. The class, the masks, the snapshots,
and the kind `l9100`, a single shape, are as in `dataset.46442a0e.json`. One
`if $Object.kind is l9100:` makes the picture and its mirror image one figure:

```nuc
$Object.mirror_direction is up
$Object.y is canvas_height - $Object.y@first - $Object.height@first
$Object.height is canvas_height - 2 * $Object.y
$Object.orientation is 0
$Object.volume is 2 * $Object.volume@first
```

The direction, as in `dataset.4c4377d9.json`, tells a mirror image from a second
copy, which would have the same box and volume. The figure starts where the
mirror image of the picture's last row lies. It leaves as many rows free below
as above, so the height follows from the new `y` and has to come after it.
`orientation` is 0 in both states of every pair. It is stated, as in
`dataset.7fe24cdd.json`, because a picture with empty cells can be a line or a
corner, which points somewhere, but none does together with its mirror image.
The last case, `if $Object.kind is unknown:`, leaves an unknown object no cell.
`output_canvas` is `EXACT`. The rules create `kind` and `mirror_direction`. They
were fixed from the training pairs before the test pair was read, and they
annotate it unchanged.

The dataset has no validation rule, because its kind already asks for all that
the rules need. Offline, `agentic` refused 126 of 150 descriptions of the
training pictures with one thing wrong, and the other 24 still gave the right
output. With an `else` instead of the last case, the two that leave out `y`
would pass and draw nothing, because their kind is `null` and not `unknown`. The
solver's synthesized copies lie in the lower half of a grid of 11 rows, so they
are mirrored upwards too, with an empty row in the middle.
