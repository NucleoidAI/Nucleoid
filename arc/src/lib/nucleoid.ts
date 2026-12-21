import { execFile } from "node:child_process";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";

function programDiagnostic(detail: string) {
  const kind = /^(SyntaxError|TypeError|ReferenceError):/.exec(detail)?.[1];
  const at = /\(line (\d+), column (\d+)\)$/.exec(detail);
  if (!kind && !at) return;

  const expected = /^SyntaxError: Expected '([()[\]{},.:=])'/.exec(detail);
  const token =
    /(?:Unexpected|but found) (?:'([()[\]{},.:=+*-])'|(identifier|end of input))/.exec(
      detail
    );
  const argument =
    /^TypeError: Duplicate constructor argument '(grid|x|y|width|height|orientation|volume)'/.exec(
      detail
    );
  return {
    kind: kind ?? "Thrown",
    ...(at && { line: Number(at[1]), column: Number(at[2]) }),
    expected_token: expected?.[1],
    unexpected_token: token?.[1] ?? token?.[2]?.replaceAll(" ", "_"),
    duplicate_argument: argument?.[1],
  };
}

export class ProgramError extends Error {
  constructor(
    message: string,
    cause: Error,
    readonly diagnostic: ReturnType<typeof programDiagnostic>
  ) {
    super(message, { cause });
  }
}

async function execute(args) {
  const executable: string =
    process.env.NUCLEOID_EXECUTABLE ??
    String.raw`C:\Users\canmi\dev\Nucleoid\target\debug\nucleoid.exe`;
  const stdout: string = await new Promise((resolve, reject) => {
    execFile(
      executable,
      args,
      { encoding: "utf8", windowsHide: true },
      (error, stdout: string, stderr: string) => {
        if (error) {
          const detail: string = stderr.trim();
          const message: string = `Nucleoid execution failed: ${
            detail || error.message
          }`;
          const problem = error.code === 1 && programDiagnostic(detail);
          reject(
            problem
              ? new ProgramError(message, error, problem)
              : new Error(message, { cause: error })
          );
        } else {
          resolve(stdout);
        }
      }
    );
  });

  return stdout;
}

export async function version() {
  const stdout: string = await execute(["--version"]);
  const match = /^nucleoid\s+(\S+)\s*$/.exec(stdout);
  if (!match) {
    throw new Error("Nucleoid returned invalid version output");
  }
  return match[1];
}

export async function run(source: string) {
  const directory: string = await mkdtemp(join(tmpdir(), "nuc-arc-"));

  try {
    const file: string = join(directory, "program.nuc");
    await writeFile(file, source, "utf8");
    const stdout: string = await execute(["--json", file]);

    try {
      const result = JSON.parse(stdout);
      return result;
    } catch (error) {
      throw new Error("Nucleoid returned invalid JSON", { cause: error });
    }
  } finally {
    await rm(directory, { recursive: true });
  }
}
