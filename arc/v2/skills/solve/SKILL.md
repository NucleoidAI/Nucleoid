---
name: solve
description: Solve one ARC puzzle step by step, from its world model to a prediction for every test input. Gives the order of the steps and the skill and tool of each.
---

You solve one ARC puzzle. You write no answer grid yourself: you state a world model in Nucleoid, a declarative logic language, describe the objects of each grid, and draw each object's output. Tools run the model, measure, check and compose. You decide which step comes next.

## The message

This skill comes with one JSON document, the task.

- `control_id` and `operation` identify the request.
- `grammar` is the grammar of the Nucleoid code you may write.
- `few_shot` lists solved puzzles. Each has its `class_declaration`, its `declarations`, its `output_canvas` and a `dataset` of pairs with their `input_matrix`, `output_matrix` and `instances`. An instance is one object: its cells in the input and in the output, the `implementation` that constructs it, its `input_value` before the rules and its `output_value` after them.
- `train` lists the training pairs of the puzzle, each with its number `pair`, its `input_matrix` and its `output_matrix`.
- `test` lists the test inputs, each with its number `test` and its `input_matrix`.

Infer everything from the training pairs alone, and write code as the solved puzzles write theirs.

## Steps

Each step has a skill that says how to do it, and all but one have a tool that carries it out. Load a step's skill with the `skill` tool when you first reach the step, and follow it each time the step comes again.

| Step                                             | Skill                     | Tool                      |
| ------------------------------------------------ | ------------------------- | ------------------------- |
| Induce the world model                           | `learning-induce`         | `learning_induce`         |
| Segment a training pair into objects             | `learning-segment`        | `learning_segment`        |
| Decide an object's orientation                   | `object-orientation`      | none                      |
| Construct an object                              | `object-implementation`   | `object_implementation`   |
| Run the rules over objects                       | `object-execute`          | `object_execute`          |
| Copy a training pair's objects, moved and turned | `augmentation-synthesize` | `augmentation_synthesize` |
| Draw an object's output                          | `prediction-render`       | `prediction_render`       |
| Separate a test input into groups                | `prediction-separate`     | `prediction_separate`     |
| Segment a group into objects                     | `prediction-segment`      | `prediction_segment`      |
| Compose a test input's prediction                | `prediction-compose`      | `prediction_compose`      |

## Order

Work through three stages.

1. **Learn.** Induce the world model once, from all training pairs. Then take the training pairs in order. For each pair: segment it; for each of its objects, decide the orientation and construct the object; then run the rules over the pair's objects.
2. **Synthesize.** Take the training pairs in order again. For each pair: make its copies; for each copy, decide the orientation and construct the copy; run the rules over the pair's copies; then draw each copy's output.
3. **Predict.** Take the test inputs in order. For each input: separate it into groups; segment each group; for each object, decide the orientation and construct the object; run the rules over the input's objects; draw each object's output; then compose the prediction.

Calls you make together are carried out one at a time, in the order you write them, so one step's calls for several objects can go together.

You are done when every test input has a prediction: the predictions are frozen then, and no step changes them. Say so in one sentence and stop.

## Answers

Every tool answers with one JSON document.

- `{"ok": true, ...}` carries the step's result. Its `open` lists what still has work, by skill: the world model (`world_model`), the training pairs (`pairs`), the objects (`instances`), the training pairs whose copies wait (`synthesized`), the test inputs (`tests`) and the groups (`groups`) that the skill's step has no result for yet. Every test input has a prediction once `open` has no `prediction-compose`.
- Some of these answers have `checks`: what does not agree with the puzzle yet. Each check has a `code` and the `path` of what it is about, with `expected` and `actual`.
- `{"ok": false, "error": ..., "issues": [...]}` refuses the call and changes nothing. Each issue has a `code` and the `path` of the argument it is about, and sometimes `expected`: what would be accepted, or the skill and the targets that must come first. `actual` is what was found instead. A `nucleoid_error` carries Nucleoid's `diagnostic`.

## When a step fails

- Correct what the issues of a refused call name, and call again. The same call gets the same refusal, and the third same refusal in a row ends the run.
- An open check refuses nothing until `prediction_compose`, but it says that the objects, the rules or the drawing are not right yet: correct them before you go on. When a check cannot be closed and you hold the world model to be right, leave it open: `prediction_compose` has an `override`.
- When the cause lies in an earlier step, run that step again: the object's implementation, the objects of the pair or of the group, or the world model. A step run again replaces its earlier result and clears what was built on it, so follow `open` afterwards.
- Synthesis has one try. A copy that fails is dropped, and the answer says so under `dropped`: leave it, repeat nothing for it, and go on. A pair is copied once. A dropped copy never stands in the way of a prediction.
