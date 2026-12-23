import * as Matrix from "./lib/Matrix.ts";
import type { Draft, Grid, Measurement, Pair, Rules, State } from "./types.ts";

export function copies(input_matrix: Grid, instances: readonly Draft[]) {
  const moved = instances.map((instance) => {
    const matrix: Grid = Matrix.rotate_instance(
      Matrix.move_instance(instance.input_instance_matrix, 1, 1),
      90,
    );
    return { instance_name: `${instance.instance_name}s0`, matrix };
  });
  const canvases = [input_matrix, ...moved.map(({ matrix }) => matrix)];
  const height = Math.max(...canvases.map((matrix) => matrix.length));
  const width = Math.max(...canvases.map((matrix) => matrix[0].length));
  return moved.map(({ instance_name, matrix }): Draft => ({
    instance_name,
    input_instance_matrix: Matrix.pad(matrix, height, width, 0, 0),
  }));
}

export function measure(matrix: Grid): Measurement {
  const { x, y, width, height, volume } = Matrix.measure(matrix);
  return { x, y, width, height, volume };
}

export function validate(output_instance_matrix: Grid, output_value: State) {
  const output_measurement = measure(output_instance_matrix);
  const mismatches = Object.entries(output_measurement).flatMap(
    ([property, measured]) =>
      output_value[property] === measured ? [] : [{ property, measured }],
  );
  return { validated: mismatches.length === 0, output_measurement, mismatches };
}

export function disagreements(matrix: Grid, state: State) {
  const { mismatches, output_measurement } = validate(matrix, state);
  return output_measurement.volume === 0
    ? mismatches.filter(({ property }) => property === "volume")
    : mismatches;
}

export function compose(
  instances: readonly (Draft & { output_instance_matrix: Grid })[],
  rules: Rules,
): Pair {
  return {
    input_matrix: Matrix.merge(
      ...instances.map((item) => item.input_instance_matrix),
    ),
    output_matrix: Matrix.canvas(
      Matrix.merge(...instances.map((item) => item.output_instance_matrix)),
      rules.output_canvas,
    ),
    instances: [...instances],
  };
}
