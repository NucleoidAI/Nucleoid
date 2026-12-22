---
name: arc-dataset
description: Annotate one ARC puzzle's original train and test pairs in a single instruction dataset, or return the Nucleoid enhancement request it requires.
argument-hint: <puzzle-id> [caller inputs] [--hint <text>]
context: fork
agent: arc-dataset
---

Write the ARC instruction dataset for puzzle $ARGUMENTS. The puzzle ID comes
first; inputs after it, such as a candidate Nucleoid executable or a final
`--hint <text>`, are defined in the
[arc-dataset agent profile](../../agents/arc-dataset.agent.md). Follow the
profile; if it is not already your system prompt, delegate this request to the
`arc-dataset` agent.

## One original-pairs dataset

Create exactly one canonical `arc\dataset\dataset.<puzzle-id>.json`.
Annotate every original `train` pair from
`arc\data\training\<puzzle-id>.json`, in its original order, then every
original `test` pair from the same file, in its original order. Test pairs are
additional entries at the same level as the training pairs: the same `dataset`
array and entry structure, with no separate section or marker. Copy the input
and output grids exactly, including their colors, positions, zero padding, and
canvas dimensions. Do not synthesize, resample, recolor, or duplicate examples
into numbered variants.

Keep pixels only in pair matrices and full-canvas instance masks. Do not put
a `grid` or a copy of a pixel matrix in a class, implementation, rule or state.
Not every dataset needs a validation rule. Write one only when it is logical:
the transformation depends on an assumption that a correctly measured object
can still break, such as a relation between objects. Leave it out when it
could never fail, only restates the object's kind, or no rule depends on it.
A validation rule checks objects declaratively using their input properties
and relationships. Its exception names the object by ID and describes the
broken assumption without inspecting pixels or printing a grid.

Infer one transformation, Nucleoid declaration set, and output-canvas mode
from the training pairs, then apply them unchanged to every pair, train and
test. If they do not reproduce a test pair, stop and report it instead of
revising the rules from that pair, special-casing it, or leaving it out.
Object identifiers remain unique across datasets. Generation produces one file
per puzzle; the loader aggregates every JSON instruction dataset in
`arc\dataset` in filename order for all runs.

The genesis puzzle `3aa6fb7a` is an exception. Its four shared genesis
datasets, `dataset.core.json`, `dataset.extension.json`, `dataset.curve.json`,
and `dataset.line.json`, hold synthesized examples instead of original pairs;
preserve them, and do not add the puzzle's test pair to them. Do not
regenerate or change genesis while updating other puzzles. Do not delete or
overwrite existing datasets without explicit authorization; a padding-only
audit does not replace their examples. When explicitly asked to add test pairs
to an existing dataset, append them after its training pairs with its existing
declarations and output-canvas mode, leaving every existing pair unchanged.

## Full-canvas instance masks

Every instance must store rectangular, zero-padded masks, never cropped masks:

- `input_instance_matrix` must have exactly the same row and column counts as
  its pair's `input_matrix`.
- `output_instance_matrix` must have exactly the same row and column counts as
  its pair's `output_matrix`, even when the input and output canvases differ.
- Keep each object's cells at their canvas coordinates and fill every other
  cell with `0`. The x/y metadata records the nonzero bounding-box origin within
  the full mask; it is not an offset to apply to that mask again.

Check both mask shapes, source-cell consistency, and full-canvas recomposition
before handoff. In an explicitly requested existing-dataset audit, inspect
every requested dataset and repair unambiguous canvas/padding defects using
the recorded world positions. Preserve pair grids, object identities,
declarations, implementations, and runtime snapshots; report ambiguous
placement or other mismatches instead of changing answers or inventing cells.

Whenever a new dataset is successfully introduced, the agent also registers
its puzzle ID exactly once in the workflow-level `env.ARC_PUZZLES` in
`.github/workflows/arc.yml` for the GitHub Actions pass/fail table. Preserve
existing entries; each listed puzzle runs as its own job with its own
thirty-minute limit, so the list needs no timeout budget, as the profile
specifies. Updating the list does not authorize a solver run or workflow
dispatch.

A `nucleoid_enhancement_required` handoff writes no dataset and returns a NUC
request to the caller. Under `/arc-purposal`, the
[arc-purposal skill](../arc-purposal/SKILL.md) handles it. Otherwise the caller
may run `/nuc-proposal` with the request as a single-proposal request, decided
under the automatic acceptance rule, and run `/arc-dataset` again once the
feature is accepted.

## Dataset PDF

`arc\dataset.pdf` shows every instruction dataset in `arc\dataset`: its
class declaration, declarations and output canvas, and each pair's grids with
every instance's masks and implementation. Whenever this skill writes or
changes a dataset, the agent regenerates the PDF with `bun --no-env-file run dataset:pdf` in
`arc\` once its checks pass, as the profile specifies, and never edits it by
hand. Under external staging the caller regenerates it after integrating the
dataset, and a `blocked` or `nucleoid_enhancement_required` handoff leaves it
unchanged.
