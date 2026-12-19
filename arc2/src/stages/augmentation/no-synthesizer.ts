import type { SynthesizedInstance } from "../../domain/model.ts";
import { synthesizers, type Synthesizer } from "../contracts.ts";

/** Synthesizes nothing: the run learns from the puzzle's own pairs alone. */
@synthesizers.register("none")
export class NoSynthesizer implements Synthesizer {
  readonly variations = 0;

  synthesize(): Promise<SynthesizedInstance[]> {
    return Promise.resolve([]);
  }
}
