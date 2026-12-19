import { statSync } from "node:fs";
import { delimiter, extname, join, resolve } from "node:path";

const windows: boolean = process.platform === "win32";

/** The extensions Windows tries for a command that names none. */
function extensions(): string[] {
  return (process.env.PATHEXT ?? ".COM;.EXE;.BAT;.CMD")
    .split(";")
    .filter((extension: string) => extension !== "");
}

function candidates(path: string): string[] {
  return windows && extname(path) === ""
    ? extensions().map((extension: string) => path + extension.toLowerCase())
    : [path];
}

function isFile(path: string): boolean {
  return statSync(path, { throwIfNoEntry: false })?.isFile() ?? false;
}

/**
 * Finds an executable: a path, from the given directory unless absolute, or
 * a command looked up along `PATH` as the shell would.
 */
export function locate(command: string, root: string): string | undefined {
  const paths: string[] = /[\\/]/.test(command)
    ? [resolve(root, command)]
    : (process.env.PATH ?? "")
        .split(delimiter)
        .filter((directory: string) => directory !== "")
        .map((directory: string) => join(directory, command));
  return paths.flatMap(candidates).find(isFile);
}

/** Whether Windows runs the file through its command interpreter. */
export function isScript(executable: string): boolean {
  return windows && /\.(cmd|bat)$/i.test(executable);
}
