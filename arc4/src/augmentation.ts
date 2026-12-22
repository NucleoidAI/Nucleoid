import * as Matrix from "../../arc/src/lib/Matrix.ts";
import type { Draft, Grid, Instance, Pair, Rules } from "./types.ts";

export function copies(pair: Pair): Draft[] {
  const moved = (pair.instances ?? []).map((instance) => ({
    instance_name: `${instance.instance_name}s0`,
    matrix: Matrix.rotate_instance(
      Matrix.move_instance(instance.input_instance_matrix, 1, 1),
      90,
    ),
  }));
  const canvases = [pair.input_matrix, ...moved.map(({ matrix }) => matrix)];
  const height = Math.max(...canvases.map((matrix) => matrix.length));
  const width = Math.max(...canvases.map((matrix) => matrix[0].length));
  return moved.map(({ instance_name, matrix }) => ({
    instance_name,
    input_instance_matrix: Matrix.pad(matrix, height, width, 0, 0),
  }));
}

export type Drawing = Instance & { output_instance_matrix: Grid };

export function validate({ output_instance_matrix, output_value }: Drawing) {
  const { x, y, width, height, volume } = Matrix.measure(
    output_instance_matrix,
  );
  const output_measurement = { x, y, width, height, volume };
  const validated = Object.entries(output_measurement).every(
    ([key, value]) => output_value[key] === value,
  );
  return { validated, output_measurement };
}

export function compose(instances: Drawing[], rules: Rules): Pair {
  return {
    input_matrix: Matrix.merge(
      ...instances.map((item) => item.input_instance_matrix),
    ),
    output_matrix: Matrix.canvas(
      Matrix.merge(...instances.map((item) => item.output_instance_matrix)),
      rules.output_canvas,
    ),
    instances,
  };
}
