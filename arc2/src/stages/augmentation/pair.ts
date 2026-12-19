import { frame } from "../../domain/canvas.ts";
import { measure, merge, type Measurement } from "../../domain/matrix.ts";
import type {
  LearnedPair,
  ObjectState,
  OutputCanvas,
  RenderedInstance,
} from "../../domain/model.ts";
import { outputState } from "../../domain/state.ts";

/**
 * Checks a synthesized instance: the output the model drew must lie where,
 * and be as large as, the output state the rules computed says.
 */
export function validate(instance: RenderedInstance): {
  validated: boolean;
  output_measurement: Measurement;
} {
  const { x, y, width, height, volume } = measure(
    instance.output_instance_matrix,
  );
  const state: ObjectState = outputState(instance);

  const validated: boolean =
    state.x === x &&
    state.y === y &&
    state.width === width &&
    state.height === height &&
    state.volume === volume;

  return { validated, output_measurement: { x, y, width, height, volume } };
}

/** Merges the validated instances of one variation into a training pair. */
export function compose({
  instances,
  output_canvas,
}: {
  instances: RenderedInstance[];
  output_canvas: OutputCanvas;
}): LearnedPair {
  return {
    input_matrix: merge(
      ...instances.map(({ input_instance_matrix }) => input_instance_matrix),
    ),
    output_matrix: frame(
      merge(
        ...instances.map(
          ({ output_instance_matrix }) => output_instance_matrix,
        ),
      ),
      output_canvas,
    ),
    instances,
  };
}
