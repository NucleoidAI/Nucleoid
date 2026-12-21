import { resolve } from "node:path";
import { config } from "dotenv";

/**
 * Reads environment files into `process.env`, in order, leaving every
 * variable that is already set as it is. `DOTENV_CONFIG_PATH` names the one
 * file to read instead, as it does for `dotenv/config`. A file that does not
 * exist is skipped.
 */
export function loadEnvironment(root: string, files: readonly string[]): void {
  const path: string[] = process.env.DOTENV_CONFIG_PATH
    ? [process.env.DOTENV_CONFIG_PATH]
    : files.map((file: string) => resolve(root, file));
  config({ path, quiet: true });
}
