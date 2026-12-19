import { measure } from "../../domain/matrix.ts";
import type { InducedTrainingSet, Orientation } from "../../domain/model.ts";
import type { Encodable, Implementer, Orienter } from "../contracts.ts";

/**
 * Encodes an object as the Nucleoid statement that constructs it: where its
 * cells are and how many, which way it points, and then its implementation.
 */
export class Encoder {
  constructor(
    private readonly orienter: Orienter,
    private readonly implementer: Implementer,
  ) {}

  async encode({
    train,
    instance,
    few_shot,
  }: {
    train: InducedTrainingSet;
    instance: Encodable;
    few_shot: boolean;
  }): Promise<string> {
    const { x, y, width, height, volume } = measure(
      instance.input_instance_matrix,
    );

    const orientation: Orientation = await this.orienter.orient({
      train,
      instance,
    });

    return this.implementer.implement({
      few_shot,
      train,
      instance,
      measurement: { x, y, width, height, volume },
      orientation,
    });
  }
}
