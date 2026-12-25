import { join } from "node:path";
import * as z from "zod";
import { conductors, type ConductorContext } from "./conductor.ts";
import { defaultModel, HarnessConductor, HarnessOptions } from "./harness.ts";

const Options = HarnessOptions.extend({
  model: z
    .string()
    .regex(/^[^\s/#]+\/[^\s#]+(#[^\s#]+)?$/, {
      error: "The model must be <provider>/<model>",
    })
    .default(defaultModel),
});

type Options = z.infer<typeof Options>;

@conductors.register("opencode", Options)
export class OpenCode extends HarnessConductor {
  constructor(context: ConductorContext, options: Options) {
    super(
      {
        conductor: "opencode",
        name: "OpenCode",
        worker: new URL("./opencode-worker.ts", import.meta.url),
        reportsUsage: "after_calls",
        environment: (home) => ({
          XDG_DATA_HOME: join(home, "data"),
          XDG_CONFIG_HOME: join(home, "config"),
          XDG_CACHE_HOME: join(home, "cache"),
          XDG_STATE_HOME: join(home, "state"),
        }),
      },
      context,
      options,
    );
  }
}
