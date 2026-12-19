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
  executable: z.string().default("../target/debug/nucleoid"),
});

type Options = z.infer<typeof Options>;

/** Runs each program in a new process of the Nucleoid executable. */
@runtimes.register("process", Options)
export class NucleoidProcess implements NucleoidRuntime {
  private readonly executable: string;

  constructor(context: RuntimeContext, options: Options) {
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
      const stdout: string = await this.execute(["--json", file]);

      try {
        return JSON.parse(stdout) as unknown;
      } catch (error) {
        throw new NucleoidError("Nucleoid returned invalid JSON", {
          cause: error,
        });
      }
    } finally {
      await rm(directory, { recursive: true });
    }
  }

  private execute(args: string[]): Promise<string> {
    return new Promise((resolve, reject) => {
      execFile(
        this.executable,
        args,
        { encoding: "utf8", windowsHide: true },
        (error, stdout: string, stderr: string) => {
          if (error) {
            reject(
              new NucleoidError(
                `Nucleoid execution failed: ${stderr.trim() || error.message}`,
                { cause: error },
              ),
            );
          } else {
            resolve(stdout);
          }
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
