# Dataset cbded52d

[Dataset](../../dataset/dataset.cbded52d.json),
[progress record](../ARC-NUC-cbded52d.md),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.cbded52d.json` annotates the three original training pairs from
`data\training\cbded52d.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.cbded52d.json`, thirty-six tile instances in
total, nine per pair. Every input and output retains its original 8 by 8 canvas,
cell for cell. Each input shows nine tiles of 2 by 2 cells in three rows and
three columns, all of color 1 but for a few marks, single cells in other colors.
In the output, a mark that the two outer tiles of a row or a column share, the
same color at the same place, appears on the tile between them as well, and
everything else stays.

The training pairs show this seven times, and twice that a mark shared by two
opposite corner tiles does nothing. Of 474 ways to spread the marks, 48 give all
three outputs, and they part only in cases that no pair shows, such as marks
that differ at the two ends, equal marks in neighboring tiles, or a new mark
that makes another pair. In these the rules add nothing.

The figures seen first are the tiles, so they are the objects. The whole picture
as one object gives the training outputs too, but its rule names a distance in
cells, and of 60 made-up grids with tiles of other sizes and gaps it drew five
right, the tiles all 60. The class adds `marks`, which the
[paragraphs on kinds](../../README.md#kinds) describe. The first object is
`oa3e0e296a5b8 is Object(x=0, y=0, width=2, height=2, orientation=0, volume=4, marks=[[1, 0, 4]])`.
One `if $Object.kind is l9100:` changes a tile:

```nuc
$Object.marks is (those start in Object, mark in start.marks@first, end in Object: mark in end.marks@first and start.x + end.x is 2 * $Object.x and start.y + end.y is 2 * $Object.y and (start.x is end.x or start.y is end.y)).map(shared => shared.mark).distinct()
```

A tile has the marks that two tiles share when it lies midway between them in a
row or a column, and, as the middle between itself and itself, its own. The list
names every cell of another color, in an order that says nothing, and the rest
of the tile stays. The solver's synthesized copies validate, because the marks
turn with their tiles. The rules create `kind` alone and give the same states in
every order, apart from that within a list. They were fixed from the training
pairs before the test pair was read, and they annotate it unchanged.
`output_canvas` is `EXACT`.

The validation rule asks for full tiles of one size, whose corners the rules
compare, and for one mark at most on each cell. So it also refuses what no pair
shows, a row and a column that bring two colors to one cell, or a new mark on a
mark of another color. Its message is the dataset's only quote. Offline, it
refused 547 of 559 divisions of the training grids into objects; the other 12,
the tiles themselves or all tiles cut alike, gave the right output. It also
refused 216 of 500 descriptions with one thing wrong. Of the others, 99 still
gave the right output, `agentic` notices 116, and 69 misstate a mark, which
nothing measures.
