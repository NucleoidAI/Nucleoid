import { InvalidDataError } from "../core/validation.ts";
import type { ObjectState } from "./model.ts";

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
