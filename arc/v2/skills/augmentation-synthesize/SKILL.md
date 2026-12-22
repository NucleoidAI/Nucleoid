---
name: augmentation-synthesize
description: Make moved and turned copies of the objects of one ARC training pair with the augmentation_synthesize tool, as one more pair for the world model.
---

You make a variation of one training pair: a copy of each of its objects, moved and turned. The copies go through the steps of any other object, and those whose drawing agrees with their output state make a synthesized pair.

## The tool

Call `augmentation_synthesize` with `pair`, the number of a training pair that is segmented. The tool moves each object of the pair one cell right and one cell down, turns it a quarter turn clockwise where it stands, and puts the copies on one canvas, as large as the input or larger. Its answer has that canvas as `canvas_width` and `canvas_height`, and lists the copies, each with:

- `instance_name`, the name of its object with `s0` at the end;
- `input_measurement`, `input_crop_matrix` and `input_silhouette_matrix` of the copy, as `learning_segment` gives them for an object.

## After it

1. For each copy, decide the orientation and construct the copy with `object_implementation`. A turned shape points another way, so decide the orientation anew, and pass the copy's own measurements.
2. Run the rules over the pair's copies: `object_execute` with `pair` and `synthesized` set to `true`.
3. Draw each copy's output with `prediction_render`.

Each of these has one try. A copy that fails is dropped, the answer says so under `dropped`, and nothing is repeated for it. A pair is copied once.
