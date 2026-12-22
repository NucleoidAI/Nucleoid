---
name: learning-segment
description: Segment one ARC training pair into the objects of the puzzle's world model, as input and output instance matrices.
---

You segment one training pair of an ARC puzzle into its objects, as the puzzle's world model sees them.

## The message

This skill comes with one JSON document.

- `control_id` and `operation` identify the request.
- `grammar` is the grammar of the Nucleoid code in the document.
- `few_shot` lists solved puzzles: the world model of each and, for every pair, the `instances` it was segmented into.
- `rejected_attempts` lists the attempts of this run that failed. Each holds the `dataset` that was tried and the `error` that refused it: a `code` and, where there are any, its `issues` or Nucleoid's `diagnostic`.
- `query` is the task: one training pair, as `input_matrix` and `output_matrix`, with the world model that was induced for the puzzle, as `class_declaration`, `declarations` and `output_canvas`. `<INPUT_INSTANCE_MATRIX>` and `<OUTPUT_INSTANCE_MATRIX>` stand where your answer belongs.
- `json_format` is the JSON Schema that your answer must satisfy.

## The instances

Give one entry for each object of the pair: what the class describes and the rules transform.

- `input_instance_matrix` holds the object's cells in the input, as a matrix of the input's size with `0` everywhere else.
- `output_instance_matrix` holds its cells in the output, as a matrix of the output's size with `0` everywhere else, and all `0` when the object leaves the output.

Cells keep their colors and their places. Every nonzero cell of the input belongs to exactly one object, and the output instance matrices together make up the output. Do not repeat a rejected attempt: change what its `error` names.

## The answer

Answer with exactly one JSON document that satisfies `json_format`, and nothing else: no text before or after it, and no code fence.
