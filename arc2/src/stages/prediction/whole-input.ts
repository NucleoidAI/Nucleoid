import { measure, type Grid, type ReadonlyGrid } from "../../domain/matrix.ts";
import { separators, type Separator } from "../contracts.ts";

/** One group holding the whole input, for the segmenter to split by itself. */
@separators.register("whole")
export class WholeInput implements Separator {
  separate(matrix: ReadonlyGrid): Grid[] {
    return measure(matrix).volume === 0 ? [] : [matrix.map((row) => [...row])];
  }
}
