import * as z from "zod";
import { AgentError } from "../core/errors.ts";
import {
  conductors,
  type AgentIdentity,
  type Conductor,
  type ConductorContext,
  type Mission,
} from "./conductor.ts";

const Options = z.strictObject({
  /** What the run's header and log call the agent that attaches. */
  agent: z.string().min(1).default("external"),
  /** What they call its model, which the run cannot know. */
  model: z.string().min(1).default("unknown"),
  /** How many seconds the agent may take. */
  timeout: z.number().positive().default(3600),
});

type Options = z.infer<typeof Options>;

/**
 * Leaves the flow to an agent that is started elsewhere: any client that
 * speaks the Model Context Protocol over HTTP, such as another coding agent
 * or a protocol inspector. The run announces where its workbench listens,
 * with the token a request must carry, and waits until that agent has
 * submitted a prediction.
 */
@conductors.register("attach", Options)
export class Attach implements Conductor {
  readonly identity: AgentIdentity;

  constructor(
    _context: ConductorContext,
    private readonly options: Options,
  ) {
    this.identity = {
      conductor: "attach",
      agent: options.agent,
      model: options.model,
    };
  }

  async conduct(mission: Mission): Promise<void> {
    const { timeout } = this.options;
    const deadline: AbortSignal = AbortSignal.timeout(timeout * 1000);
    const signal: AbortSignal = AbortSignal.any([mission.signal, deadline]);
    const stopped = Promise.withResolvers<never>();
    const stop = (): void => {
      stopped.reject(
        new AgentError(
          deadline.aborted
            ? `No agent submitted a prediction within ${timeout} seconds`
            : "The run was stopped before an agent finished",
        ),
      );
    };

    mission.observe({ type: "awaiting", endpoint: mission.endpoint });
    mission.observe({ type: "turn", turn_number: 1 });

    if (signal.aborted) {
      stop();
    } else {
      signal.addEventListener("abort", stop, { once: true });
    }
    try {
      await Promise.race([mission.whenFinished(), stopped.promise]);
    } finally {
      signal.removeEventListener("abort", stop);
    }
  }
}
