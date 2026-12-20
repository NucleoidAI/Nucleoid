import { parentPort, workerData } from "node:worker_threads";
import { Model, OpenCode } from "@opencode/sdk";
import { messageOf } from "../core/errors.ts";
import { describe, EventReader, PROGRESS_EVENTS } from "./opencode-events.ts";
import type {
  Ending,
  HostReport,
  HostRequest,
  HostSettings,
} from "./opencode-host.ts";

/**
 * The thread that hosts OpenCode for `OpenCodeHost`: one OpenCode, one
 * session at a time, and one message after another.
 */

/** An OpenCode session, with the reader that follows its events. */
interface Session {
  readonly id: string;
  readonly reader: EventReader;
}

/** Every session's title; with a title given, OpenCode asks no model for one. */
const title = "arc";

/** The name `opencode.jsonc` gives the workbench, which its tools start with. */
const workbench = "arc";

/** How many seconds OpenCode may take to reach the workbench. */
const connectLimit = 30;

if (!parentPort) {
  throw new Error("This module runs in a worker thread");
}
const run = parentPort;
const { config, directory, database, agent, model, repeats } =
  workerData as HostSettings;
const location = { directory };

const opencode = await OpenCode.create({
  // Only the agent's directory configures OpenCode: neither the working
  // directory nor Claude Code's files do.
  config: { directory: config, project: false, claude: false },
  instructions: { claude: false },
  database: { path: database },
  // The configuration names the model, and the agent has no files to watch.
  models: { fetch: false },
  fs: { filewatcher: false },
  fetch: inOrder(process.env.ARC_WORKBENCH_URL),
});

let session: Session = await open();
let connected = false;

run.on("message", (request: HostRequest) => {
  void (request.type === "prompt"
    ? answer(request.text, request.fresh)
    : close());
});

async function answer(text: string, fresh: boolean): Promise<void> {
  try {
    if (fresh) {
      session = await open();
    }
    if (!connected) {
      await connect();
      connected = true;
    }
    report({ type: "ended", ending: await converse(text) });
  } catch (error) {
    report({ type: "failed", error: messageOf(error) });
  }
}

async function close(): Promise<void> {
  await opencode.close();
  run.close();
}

/** Opens a session: the agent under its instructions, with nothing said yet. */
async function open(): Promise<Session> {
  const { id: modelID, providerID, variant } = Model.Ref.parse(model);
  const { id } = await opencode.sessions.create({
    title,
    agent,
    model: {
      id: modelID,
      providerID,
      ...(variant === undefined ? {} : { variant }),
    },
    location,
  });
  report({ type: "event", event: { type: "session", session: id } });
  return { id, reader: new EventReader(repeats) };
}

/**
 * Waits until OpenCode has the workbench's tools. Left to itself it waits two
 * seconds and then asks the model without them.
 */
async function connect(): Promise<void> {
  const changes = opencode.events.subscribe({
    types: ["mcp.status.changed"],
    signal: AbortSignal.timeout(connectLimit * 1000),
  });

  // The first event only tells that the subscription stands.
  for await (const _change of changes) {
    const { data: servers } = await opencode.mcp.list({ location });
    const status = servers.find(({ name }) => name === workbench)?.status;
    switch (status?.status) {
      case "connected":
        return;
      case "failed":
      case "needs_auth":
        throw new Error(`it cannot reach the workbench: ${status.error}`);
      case "disabled":
        throw new Error("its configuration disables the workbench");
    }
  }
  throw new Error(
    `it did not reach the workbench, the server "${workbench}" of its configuration, within ${connectLimit} seconds`,
  );
}

/**
 * Gives the agent one message and follows it until it stops, or stops it when
 * it repeats a call that is refused or changes nothing.
 */
async function converse(text: string): Promise<Ending> {
  const { id: sessionID, reader } = session;
  let ending: Ending = "stopped";
  const events = opencode.events.subscribe({
    types: [
      ...PROGRESS_EVENTS,
      "permission.asked",
      "session.execution.succeeded",
      "session.execution.failed",
      "session.execution.interrupted",
    ],
  });

  for await (const event of events) {
    if (event.type === "server.connected") {
      // The subscription stands, so no event of the answer is missed.
      await opencode.sessions.prompt({ sessionID, text });
      continue;
    }
    if (event.data.sessionID !== sessionID) {
      continue;
    }
    switch (event.type) {
      case "session.execution.succeeded":
        return ending;
      case "session.execution.failed":
        throw new Error(describe(event.data.error));
      case "session.execution.interrupted":
        if (ending === "repeated") {
          return ending;
        }
        throw new Error(
          `the conversation was interrupted: ${event.data.reason}`,
        );
      case "permission.asked":
        // A call that the agent's permissions leave to a person would wait for
        // an answer that nobody gives.
        await opencode.permission.reply({
          sessionID,
          requestID: event.data.id,
          decision: "reject",
          message: "permission_not_granted",
        });
        break;
      default:
        for (const progress of reader.read(event)) {
          report({ type: "event", event: progress });
          if (progress.type === "repeated") {
            ending = "repeated";
            await opencode.sessions.interrupt({ sessionID });
          }
        }
    }
  }
  throw new Error("it ended the conversation's events early");
}

/**
 * A `fetch` that sends the requests to one address one after another. Node
 * opens a connection for each request under way, so the calls the model makes
 * together would otherwise reach the workbench in any order.
 */
function inOrder(address: string | undefined): typeof fetch {
  let last: Promise<unknown> = Promise.resolve();

  return (input, init) => {
    const url: string = input instanceof Request ? input.url : String(input);
    if (url !== address) {
      return fetch(input, init);
    }
    const response: Promise<Response> = last.then(() => fetch(input, init));
    last = response.catch(() => undefined);
    return response;
  };
}

function report(message: HostReport): void {
  run.postMessage(message);
}
