import { execFile } from "node:child_process";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { extname, join, resolve } from "node:path";
import * as z from "zod";
import { NucleoidError } from "../core/errors.ts";
import {
  runtimes,
  type NucleoidRuntime,
  type RuntimeContext,
} from "./runtime.ts";

const Options = z.strictObject({
  /**
   * The Nucleoid executable, from the project directory unless absolute.
   * Windows adds `.exe` to a path without an extension. The
   * `NUCLEOID_EXECUTABLE` environment variable takes precedence.
   */
  executable: z.string().default("../../target/debug/nucleoid"),
  /**
   * How many seconds one program may run. The agent writes the programs, so
   * one that does not end must not hold the run.
   */
  timeout: z.number().positive().default(60),
});

type Options = z.infer<typeof Options>;

/** The most a program may print: object states carry their grids. */
const outputLimit: number = 16 * 1024 * 1024;

/** Runs each program in a new process of the Nucleoid executable. */
@runtimes.register("process", Options)
export class NucleoidProcess implements NucleoidRuntime {
  private readonly executable: string;

  constructor(
    context: RuntimeContext,
    private readonly options: Options,
  ) {
    this.executable =
      process.env.NUCLEOID_EXECUTABLE ??
      resolve(context.root, platformExecutable(options.executable));
  }

  async version(): Promise<string> {
    const stdout: string = await this.execute(["--version"]);
    const match = /^nucleoid\s+(\S+)\s*$/.exec(stdout);
    if (!match) {
      throw new NucleoidError("Nucleoid returned invalid version output");
    }
    return match[1];
  }

  async run(source: string): Promise<unknown> {
    const directory: string = await mkdtemp(join(tmpdir(), "nuc-arc-"));

    try {
      const file: string = join(directory, "program.nuc");
      await writeFile(file, source, "utf8");
      const stdout: string = await this.execute(["--json", file], source);

      try {
        return JSON.parse(stdout) as unknown;
      } catch (error) {
        throw new NucleoidError(
          "Nucleoid returned invalid JSON",
          { program: source },
          { cause: error },
        );
      }
    } finally {
      await rm(directory, { recursive: true });
    }
  }

  private execute(args: string[], program?: string): Promise<string> {
    return new Promise((resolve, reject) => {
      execFile(
        this.executable,
        args,
        {
          encoding: "utf8",
          windowsHide: true,
          timeout: this.options.timeout * 1000,
          maxBuffer: outputLimit,
        },
        (error, stdout: string, stderr: string) => {
          if (!error) {
            resolve(stdout);
            return;
          }
          const diagnostic: string = error.killed
            ? `timed out after ${this.options.timeout} seconds`
            : stderr.trim() || error.message;
          reject(
            new NucleoidError(
              `Nucleoid execution failed: ${diagnostic}`,
              { diagnostic, program },
              { cause: error },
            ),
          );
        },
      );
    });
  }
}

function platformExecutable(path: string): string {
  return process.platform === "win32" && extname(path) === ""
    ? `${path}.exe`
    : path;
}
