# Dataset b8cdaf2b

[Dataset](../../dataset/dataset.b8cdaf2b.json),
[progress record](../ARC-NUC-b8cdaf2b.md),
[what the datasets have in common](../../README.md#instruction-datasets)

`dataset.b8cdaf2b.json` annotates the four original training pairs from
`data\training\b8cdaf2b.json`, in order, followed by its test pair, in the
single canonical `dataset\dataset.b8cdaf2b.json`, five hat instances in total,
one per pair. Every input and output retains its original canvas, 3 by 3, twice
5 by 5, 7 by 7, and 9 by 9 in the test pair, its colors, positions, and zero
cells. Each object is the one figure of its grid, a hat on the bottom edge: a
bar as wide as the grid, whose middle cells have a color of their own, and a cap
over exactly these, in the color of the free ends, the brim. In the output, the
inner color leaves the cap's two upper corners as rays, up and outward at 45
degrees, each as long as the brim is wide on its side. The hat itself stays.

The class takes the six standard properties. The one case says how the rays run
and lets the box and the volume grow with them:

```nuc
$Object.ray_color is inner
$Object.ray_corners is [($Object.orientation + 315) % 360, $Object.orientation + 45]
$Object.ray_length is ($Object.width@first * $Object.height@first - $Object.volume@first) / 2
```

`inner`, a bare word as `opposite` in `dataset.93b581b8.json`, is the color
inside the hat. The corners are named by the angles of the orientations: a ray
leaves the cap's corner of that name and ends in the same corner of the new box.
The cells that the input's box leaves empty lie over the brim, half of them on
each side, so half their number is the brim's width. Masks and native snapshots
are made as in `dataset.62c24649.json`, and `output_canvas` is `EXACT`.

In every pair the brim ends at the edge of the grid, so the pairs do not tell
whether a ray stops with the brim or runs on to the edge. The rules take the
brim. With it, the solver's practice copies, turned by 90 degrees on a larger
canvas, come out as the training outputs turned alike, and with the edge only
one of the four would. A hat points toward its cap, and the box grows that way;
in every pair that is 0, in both states.

The validation rule, `if $Object.kind is not l9100:`, asks for a whole hat, as
`dataset.ea786f4a.json` does for a whole plate, and its message is the dataset's
only quote. The rules give the same states in any order. They were fixed from
the training pairs before the test pair was read, and they annotate it
unchanged. Offline, they refused 542 of 544 divisions of the training hats; the
other two cut one hat into two pieces with the numbers of a hat. Of 314 wrong
descriptions they refused 194, and 54 still gave the right output. `agentic`
notices 62 of the other 66 by measuring, but not the last 4, hats said to point
down.
