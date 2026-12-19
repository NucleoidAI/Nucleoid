import { InvalidDataError } from "../core/validation.ts";
import type { ObjectState } from "./model.ts";

/** The output state of an instance, which the rules must have given it. */
export function outputState(instance: {
  instance_name: string;
  output_value?: ObjectState | undefined;
}): ObjectState {
  if (!instance.output_value) {
    throw new InvalidDataError("missing_object_state", [
      { code: "no_object", path: [instance.instance_name, "output_value"] },
    ]);
  }
  return instance.output_value;
}

/** A property of an object state that counts cells, such as `x` or `y`. */
export function cells(state: ObjectState, property: string): number {
  const value = state[property];
  if (typeof value !== "number" || !Number.isInteger(value)) {
    throw new InvalidDataError("invalid_object_state", [
      { code: "not_integer", path: [state.id, property] },
    ]);
  }
  return value;
}
