import { randomBytes, timingSafeEqual } from "node:crypto";
import {
  createServer,
  type IncomingMessage,
  type Server as HttpServer,
  type ServerResponse,
} from "node:http";
import type { AddressInfo } from "node:net";
import { Server } from "@modelcontextprotocol/sdk/server/index.js";
import { StreamableHTTPServerTransport } from "@modelcontextprotocol/sdk/server/streamableHttp.js";
import {
  CallToolRequestSchema,
  ListToolsRequestSchema,
} from "@modelcontextprotocol/sdk/types.js";
import * as z from "zod";
import manifest from "../../package.json" with { type: "json" };
import type { ToolDefinition } from "./tool.ts";
import type { Workbench } from "./workbench.ts";

/** Where an agent reaches the workbench, and the token that lets it in. */
export interface Endpoint {
  readonly url: string;
  readonly token: string;
}

/** A tool as the protocol lists it: its arguments as a JSON Schema. */
export interface ToolListing {
  name: string;
  description: string;
  inputSchema: { type: "object"; [keyword: string]: unknown };
}

/** The tools as an agent is told them. */
export function listing(tools: readonly ToolDefinition[]): ToolListing[] {
  return tools.map(({ name, description, input }) => ({
    name,
    description,
    // What the agent may send: an argument with a default may be left out.
    inputSchema: z.toJSONSchema(input, {
      io: "input",
    }) as ToolListing["inputSchema"],
  }));
}

/** The path the workbench answers on. */
const route = "/mcp";

/** The most a request may carry: instance matrices of a few thousand cells each. */
const bodyLimit: number = 16 * 1024 * 1024;

/** How many milliseconds a closing server waits for the answers still under way. */
const drainLimit = 5000;

/**
 * Offers the workbench to an agent as a Model Context Protocol server over
 * HTTP. It listens on this machine only, on a port the system picks, and
 * answers only requests that carry the run's token. Each request is served
 * on its own: the workbench holds the state, the protocol holds none.
 */
export class WorkbenchServer {
  private readonly token: string = randomBytes(32).toString("base64url");
  /** The requests whose answers are still under way. */
  private pending = 0;
  /** Called when the last pending answer is out, while the server closes. */
  private drained: (() => void) | undefined;
  private readonly http: HttpServer = createServer((request, response) => {
    this.pending += 1;
    response.once("close", () => {
      this.pending -= 1;
      if (this.pending === 0) {
        this.drained?.();
      }
    });
    this.serve(request, response).catch(() => {
      if (!response.headersSent) {
        reply(response, 500, { error: "internal_error" });
      } else {
        response.end();
      }
    });
  });

  constructor(
    private readonly workbench: Workbench,
    /**
     * What an agent is told as it connects, for its model to have from the
     * start: one JSON document, or nothing.
     */
    private readonly instructions: string | undefined,
  ) {}

  /** Starts listening and returns where the agent reaches the workbench. */
  async listen(): Promise<Endpoint> {
    await new Promise<void>((resolve, reject) => {
      this.http.once("error", reject);
      this.http.listen(0, "127.0.0.1", () => {
        this.http.off("error", reject);
        resolve();
      });
    });
    const { port } = this.http.address() as AddressInfo;
    return { url: `http://127.0.0.1:${port}${route}`, token: this.token };
  }

  /**
   * Stops listening. Answers that are under way still go out, so the agent
   * reads the answer to the call that ended the run; then every connection
   * is closed.
   */
  async close(): Promise<void> {
    if (!this.http.listening) {
      return;
    }
    const closed = new Promise<void>((resolve) => {
      this.http.close(() => {
        resolve();
      });
    });
    if (this.pending > 0) {
      await new Promise<void>((resolve) => {
        const timer = setTimeout(resolve, drainLimit);
        this.drained = (): void => {
          clearTimeout(timer);
          resolve();
        };
      });
    }
    this.http.closeAllConnections();
    await closed;
  }

  private async serve(
    request: IncomingMessage,
    response: ServerResponse,
  ): Promise<void> {
    // A browser names the page a request comes from; an agent does not. No
    // page has a reason to reach the workbench.
    if (request.headers.origin !== undefined) {
      reply(response, 403, { error: "forbidden" });
      return;
    }
    if (!this.authorized(request.headers.authorization)) {
      response.setHeader("WWW-Authenticate", "Bearer");
      reply(response, 401, { error: "unauthorized" });
      return;
    }
    if (new URL(request.url ?? "/", "http://127.0.0.1").pathname !== route) {
      reply(response, 404, { error: "not_found" });
      return;
    }
    // The workbench answers each request directly and opens no event stream.
    if (request.method !== "POST") {
      response.setHeader("Allow", "POST");
      reply(response, 405, { error: "method_not_allowed" });
      return;
    }

    let body: unknown;
    try {
      body = JSON.parse(await read(request));
    } catch {
      reply(response, 400, { error: "invalid_json" });
      return;
    }

    const protocol: Server = this.protocol();
    // Without a session ID generator the transport keeps no session: each
    // request stands alone, and the answer is one JSON document.
    const transport = new StreamableHTTPServerTransport({
      enableJsonResponse: true,
    });
    response.on("close", () => {
      void transport.close();
      void protocol.close();
    });
    await protocol.connect(transport);
    await transport.handleRequest(request, response, body);
  }

  private authorized(header: string | undefined): boolean {
    const expected: Buffer = Buffer.from(`Bearer ${this.token}`);
    const given: Buffer = Buffer.from(header ?? "");
    return given.length === expected.length && timingSafeEqual(given, expected);
  }

  /**
   * The protocol side of one request: what an agent is told as it connects,
   * the tool list, and tool calls.
   */
  private protocol(): Server {
    const { instructions } = this;
    const protocol = new Server(
      { name: manifest.name, version: manifest.version },
      {
        capabilities: { tools: {} },
        ...(instructions === undefined ? {} : { instructions }),
      },
    );

    protocol.setRequestHandler(ListToolsRequestSchema, () => ({
      tools: listing(this.workbench.tools),
    }));

    protocol.setRequestHandler(CallToolRequestSchema, async ({ params }) => ({
      content: [
        {
          type: "text",
          text: JSON.stringify(
            await this.workbench.call(params.name, params.arguments ?? {}),
          ),
        },
      ],
    }));

    return protocol;
  }
}

function reply(response: ServerResponse, status: number, body: object): void {
  response.writeHead(status, { "Content-Type": "application/json" });
  response.end(JSON.stringify(body));
}

async function read(request: IncomingMessage): Promise<string> {
  const chunks: Buffer[] = [];
  let size = 0;
  for await (const chunk of request as AsyncIterable<Buffer>) {
    size += chunk.length;
    if (size > bodyLimit) {
      throw new Error("The request is too large");
    }
    chunks.push(chunk);
  }
  return Buffer.concat(chunks).toString("utf8");
}
