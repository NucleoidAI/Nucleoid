import { conductors, type ConductorContext } from "./conductor.ts";
import { HarnessConductor, HarnessOptions } from "./harness.ts";

@conductors.register("pi", HarnessOptions)
export class Pi extends HarnessConductor {
  constructor(context: ConductorContext, options: HarnessOptions) {
    super(
      {
        conductor: "pi",
        name: "Pi",
        worker: new URL("./pi-worker.ts", import.meta.url),
        reportsUsage: "before_calls",
        environment: (home) => ({
          HOME: home,
          USERPROFILE: home,
          PI_CODING_AGENT_DIR: home,
          PI_OFFLINE: "1",
        }),
      },
      context,
      options,
    );
  }
}
