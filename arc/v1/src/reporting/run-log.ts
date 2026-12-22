import { randomUUID } from "node:crypto";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  renameSync,
  writeFileSync,
} from "node:fs";
import { rm } from "node:fs/promises";
import { join } from "node:path";

export function exceptionOf(error: unknown): {
  name?: string;
  message: string;
  stack?: string | undefined;
} {
  if (error instanceof Error) {
    const { name, message, stack } = error;
    return { name, message, stack };
  }
  const message =
    error && typeof error === "object" && "message" in error
      ? String(error.message)
      : String(error);
  return { message };
}

function redact(key: string, value: unknown): unknown {
  if (
    /^(authorization|api[_-]?key|access[_-]?token|openrouter_api_key|arc_workbench_token)$/i.test(
      key,
    )
  ) {
    return "[redacted]";
  }
  return typeof value === "string"
    ? value.replace(/\bBearer\s+[\w.+/=-]+|\bsk-or-[\w-]+/gi, "[redacted]")
    : value;
}

export class RunLog {
  private readonly started_at = new Date().toISOString();
  private readonly fields = {};
  private readonly events: object[] = [];
  protected stage = "startup";
  private closed = false;
  private first = true;

  constructor(
    private readonly solver: "ref" | "v1" | "v2" | "v3",
    private readonly puzzle_id: string,
    private readonly directory: string,
  ) {
    if (!/^[a-z0-9_-][a-z0-9_.-]*$/i.test(puzzle_id)) {
      throw new Error("Invalid puzzle ID");
    }
    this.checkpoint("startup");
  }

  checkpoint(stage: string, fields: object = {}): void {
    if (this.closed) return;
    this.stage = stage;
    Object.assign(this.fields, fields);
    this.write("running");
  }

  event(type: string, detail: object, fields: object = {}): void {
    if (this.closed) return;
    this.events.push({
      ...structuredClone(detail),
      type,
      at: new Date().toISOString(),
    });
    const stage =
      type === "usage" || type === "plugin_failed" ? this.stage : type;
    this.checkpoint(stage, fields);
  }

  complete(result: object): void {
    if (this.closed) return;
    this.write("completed", result);
    this.closed = true;
  }

  fail(error: unknown): void {
    if (this.closed) return;
    const exception = exceptionOf(error);
    this.write("failed", {
      error: exception.message,
      exception,
      outcome: { error: exception.message },
    });
    this.closed = true;
  }

  private write(status: string, result: object = {}): void {
    const { directory, puzzle_id, solver, stage, started_at, events } = this;
    const file = join(directory, `${puzzle_id}.log.json`);
    const temporary = `${file}.${randomUUID()}.tmp`;
    try {
      const record = {
        solver,
        puzzle_id,
        started_at,
        updated_at: new Date().toISOString(),
        status,
        stage,
        ...this.fields,
        events,
        ...result,
      };
      if (this.first) {
        mkdirSync(directory, { recursive: true });
        if (existsSync(file)) {
          const history = join(directory, "history", puzzle_id);
          mkdirSync(history, { recursive: true });
          copyFileSync(file, join(history, `${randomUUID()}.log.json`));
        }
        this.first = false;
      }
      writeFileSync(
        temporary,
        JSON.stringify(record, redact, status === "running" ? 0 : 2),
        {
          mode: 0o600,
        },
      );
      renameSync(temporary, file);
    } catch (error) {
      void rm(temporary, { force: true }).catch(() => undefined);
      if (status === "completed") throw error;
      if (status === "failed") {
        process.emitWarning(
          `Could not save ARC run log: ${exceptionOf(error).message}`,
        );
      }
    }
  }
}
