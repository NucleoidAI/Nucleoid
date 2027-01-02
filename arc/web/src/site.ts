import {
  createServer,
  type IncomingMessage,
  type Server,
  type ServerResponse,
} from "node:http";
import type { Asset, Assets } from "./assets.ts";
import type { Catalog } from "./catalog.ts";
import type { PuzzleDetail, PuzzleSet, Refused, RunEvent } from "./model.ts";
import { Busy, type Runner } from "./runner.ts";

export interface Site {
  catalog: Catalog;
  runner: Runner;
  assets: Assets;
}

class Refusal extends Error {
  readonly status: number;
  readonly code: string;

  constructor(status: number, code: string, message: string) {
    super(message);
    this.name = "Refusal";
    this.status = status;
    this.code = code;
  }
}

const bodyLimit = 4096;
const heartbeat = 15000;
const httpPort = 80;
const entry = "index.html";
const puzzleRoute = /^\/api\/puzzles\/([0-9a-f]{8})$/;
const puzzleId = /^[0-9a-f]{8}$/;
const sets: readonly PuzzleSet[] = ["training", "evaluation"];

const policy: string = [
  "default-src 'self'",
  "img-src 'self' data:",
  "base-uri 'none'",
  "form-action 'none'",
  "frame-ancestors 'none'",
].join("; ");

const headers: Readonly<Record<string, string>> = {
  "Cache-Control": "no-store",
  "Content-Security-Policy": policy,
  "Cross-Origin-Resource-Policy": "same-origin",
  "Referrer-Policy": "no-referrer",
  "X-Content-Type-Options": "nosniff",
};

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function hosts(request: IncomingMessage): string[] {
  const port: number | undefined = request.socket.localPort;
  const names: readonly string[] = ["127.0.0.1", "localhost"];
  return [
    ...names.map((name: string) => `${name}:${port}`),
    ...(port === httpPort ? names : []),
  ];
}

function isLocal(request: IncomingMessage): boolean {
  const { host } = request.headers;
  return host !== undefined && hosts(request).includes(host);
}

function isOwnPage(request: IncomingMessage): boolean {
  const { origin } = request.headers;
  if (origin === undefined) {
    const site: string | string[] | undefined =
      request.headers["sec-fetch-site"];
    return site === undefined || site === "same-origin" || site === "none";
  }
  return hosts(request).some((host: string) => origin === `http://${host}`);
}

function send(
  response: ServerResponse,
  status: number,
  type: string,
  body: string,
): void {
  response.writeHead(status, { ...headers, "Content-Type": type });
  response.end(body);
}

function json(response: ServerResponse, status: number, value: unknown): void {
  send(
    response,
    status,
    "application/json; charset=utf-8",
    JSON.stringify(value),
  );
}

function refuse(response: ServerResponse, refusal: Refusal): void {
  const body: Refused = { error: refusal.code, message: refusal.message };
  json(response, refusal.status, body);
}

async function bodyOf(request: IncomingMessage): Promise<unknown> {
  if (!request.headers["content-type"]?.startsWith("application/json")) {
    throw new Refusal(
      415,
      "json_required",
      "Send the request as application/json",
    );
  }
  const chunks: Buffer[] = [];
  let size = 0;
  for await (const chunk of request as AsyncIterable<Buffer>) {
    size += chunk.length;
    if (size > bodyLimit) {
      throw new Refusal(413, "body_too_large", "The request is too large");
    }
    chunks.push(chunk);
  }
  try {
    return JSON.parse(Buffer.concat(chunks).toString("utf8")) as unknown;
  } catch {
    throw new Refusal(400, "invalid_json", "The request is not valid JSON");
  }
}

function payload(event: RunEvent): unknown {
  switch (event.type) {
    case "output":
      return event.text;
    case "trace":
      return event.trace;
    case "step":
      return event.step;
    default:
      return event.state;
  }
}

function stream(response: ServerResponse, runner: Runner): void {
  response.writeHead(200, {
    ...headers,
    "Content-Type": "text/event-stream; charset=utf-8",
    "X-Accel-Buffering": "no",
  });
  response.write("retry: 1000\n\n");
  const unsubscribe = runner.subscribe((event: RunEvent) => {
    response.write(
      `event: ${event.type}\ndata: ${JSON.stringify(payload(event))}\n\n`,
    );
  });
  const pulse = setInterval(() => {
    response.write(": keep-alive\n\n");
  }, heartbeat);
  response.on("close", () => {
    clearInterval(pulse);
    unsubscribe();
  });
}

function setOf(name: string | null): PuzzleSet {
  const set: PuzzleSet | undefined = sets.find(
    (known: PuzzleSet) => known === (name ?? sets[0]),
  );
  if (set === undefined) {
    throw new Refusal(
      400,
      "invalid_set",
      `set must be one of: ${sets.join(", ")}`,
    );
  }
  return set;
}

async function read(
  { catalog, runner, assets }: Site,
  { pathname: path, searchParams }: URL,
  response: ServerResponse,
): Promise<void> {
  if (path === "/api/puzzles") {
    json(response, 200, await catalog.list(setOf(searchParams.get("set"))));
    return;
  }
  const puzzle: RegExpExecArray | null = puzzleRoute.exec(path);
  if (puzzle) {
    const detail: PuzzleDetail | undefined = await catalog.detail(puzzle[1]);
    if (!detail) {
      throw new Refusal(404, "unknown_puzzle", `No puzzle ${puzzle[1]}`);
    }
    json(response, 200, detail);
    return;
  }
  if (path === "/api/run") {
    json(response, 200, runner.state);
    return;
  }
  if (path === "/api/events") {
    stream(response, runner);
    return;
  }
  const asset: Asset | undefined = await assets.get(
    path === "/" ? entry : path.slice(1),
  );
  if (!asset) {
    throw new Refusal(404, "not_found", `Nothing at ${path}`);
  }
  send(response, 200, asset.type, asset.body);
}

async function write(
  { catalog, runner }: Site,
  path: string,
  request: IncomingMessage,
  response: ServerResponse,
): Promise<void> {
  if (!isOwnPage(request)) {
    throw new Refusal(
      403,
      "foreign_origin",
      "Only the website's own page may change a run",
    );
  }
  if (path === "/api/run") {
    const body: unknown = await bodyOf(request);
    const puzzle_id: unknown = isRecord(body) ? body.puzzle_id : undefined;
    if (typeof puzzle_id !== "string" || !puzzleId.test(puzzle_id)) {
      throw new Refusal(
        400,
        "invalid_puzzle_id",
        "puzzle_id must be eight hexadecimal digits",
      );
    }
    const set: PuzzleSet | undefined = await catalog.find(puzzle_id);
    if (set === undefined) {
      throw new Refusal(404, "unknown_puzzle", `No puzzle ${puzzle_id}`);
    }
    try {
      json(response, 201, runner.start(puzzle_id, set));
    } catch (error) {
      if (error instanceof Busy) {
        throw new Refusal(409, "run_in_progress", error.message);
      }
      throw error;
    }
    return;
  }
  if (path === "/api/run/stop") {
    if (!runner.stop()) {
      throw new Refusal(409, "no_run", "No run is under way");
    }
    json(response, 200, runner.state);
    return;
  }
  throw new Refusal(404, "not_found", `Nothing at ${path}`);
}

async function route(
  site: Site,
  request: IncomingMessage,
  response: ServerResponse,
): Promise<void> {
  if (!isLocal(request)) {
    throw new Refusal(
      403,
      "foreign_host",
      "The website answers on this computer only",
    );
  }
  const url = new URL(request.url ?? "/", "http://localhost");
  if (request.method === "GET") {
    await read(site, url, response);
    return;
  }
  if (request.method === "POST") {
    await write(site, url.pathname, request, response);
    return;
  }
  throw new Refusal(405, "method_not_allowed", "Use GET or POST");
}

export function createSite(site: Site): Server {
  return createServer((request: IncomingMessage, response: ServerResponse) => {
    route(site, request, response).catch((error: unknown) => {
      if (response.headersSent) {
        response.destroy();
        return;
      }
      if (error instanceof Refusal) {
        refuse(response, error);
        return;
      }
      console.error(error);
      refuse(
        response,
        new Refusal(500, "failed", "The website could not answer"),
      );
    });
  });
}
