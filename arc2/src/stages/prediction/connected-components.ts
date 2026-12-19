import * as z from "zod";
import { separate, type Grid, type ReadonlyGrid } from "../../domain/matrix.ts";
import {
  separators,
  type Separator,
  type StageServices,
} from "../contracts.ts";

const Options = z.strictObject({
  /** `4` joins cells that share a side; `8` also joins cells that share a corner. */
  connectivity: z.union([z.literal(4), z.literal(8)]).default(8),
  /** Whether joined cells must have the same color. */
  same_color: z.boolean().default(false),
  /** How many cells may lie between two cells that still join. */
  gap: z.int().min(0).default(0),
});

type Options = z.infer<typeof Options>;

/** One group per set of nonzero cells that touch each other. */
@separators.register("connected_components", Options)
export class ConnectedComponents implements Separator {
  constructor(
    _services: StageServices,
    private readonly options: Options,
  ) {}

  separate(matrix: ReadonlyGrid): Grid[] {
    return separate(matrix, this.options);
  }
}
