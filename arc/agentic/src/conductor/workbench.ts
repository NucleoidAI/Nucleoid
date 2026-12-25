import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";
import type { Tool } from "@modelcontextprotocol/sdk/types.js";
import manifest from "../../package.json" with { type: "json" };
import { messageOf } from "../core/errors.ts";

export interface Connection {
  readonly client: Client;
  readonly tools: readonly Tool[];
}

export const callLimit = 3_600_000;

const timeout = 30_000;

export async function connect(): Promise<Connection> {
  const { ARC_WORKBENCH_URL = "", ARC_WORKBENCH_TOKEN = "" } = process.env;
  const client = new Client({
    name: manifest.name,
    version: manifest.version,
  });
  try {
    await client.connect(
      new StreamableHTTPClientTransport(new URL(ARC_WORKBENCH_URL), {
        requestInit: {
          headers: { Authorization: `Bearer ${ARC_WORKBENCH_TOKEN}` },
        },
      }),
      { timeout },
    );
    const { tools } = await client.listTools(undefined, { timeout });
    return { client, tools };
  } catch (error) {
    throw new Error(`it cannot reach the workbench: ${messageOf(error)}`, {
      cause: error,
    });
  }
}
