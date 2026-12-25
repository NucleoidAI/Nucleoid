import { join } from "node:path";
import { conductors, type ConductorContext } from "./conductor.ts";
import { HarnessConductor, HarnessOptions } from "./harness.ts";

@conductors.register("qwen-code", HarnessOptions)
export class QwenCode extends HarnessConductor {
  constructor(context: ConductorContext, options: HarnessOptions) {
    super(
      {
        conductor: "qwen-code",
        name: "Qwen Code",
        worker: new URL("./qwen-code-worker.ts", import.meta.url),
        reportsUsage: "before_calls",
        environment: (home) => ({
          HOME: home,
          USERPROFILE: home,
          QWEN_HOME: home,
          QWEN_CODE_SYSTEM_DEFAULTS_PATH: join(home, "system-defaults.json"),
          QWEN_CODE_NO_RELAUNCH: "true",
        }),
      },
      context,
      options,
    );
  }
}
