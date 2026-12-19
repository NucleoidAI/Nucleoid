import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import { ConfigError, messageOf } from "../core/errors.ts";
import { parse } from "../core/validation.ts";
import { ConfigSchema, type Config } from "./schema.ts";

/** The project directory, which the paths of a configuration start from. */
export const root: string = resolve(import.meta.dirname, "..", "..");

/** The configuration a run reads when it is given no other. */
export const defaultConfigFile: string = resolve(root, "arc.config.json");

function isMissing(error: unknown): boolean {
  return error instanceof Error && "code" in error && error.code === "ENOENT";
}

async function read(file: string, required: boolean): Promise<unknown> {
  let source: string;
  try {
    source = await readFile(file, "utf8");
  } catch (error) {
    if (!required && isMissing(error)) {
      return {};
    }
    throw new ConfigError(
      `The configuration ${file} cannot be read: ${messageOf(error)}`,
    );
  }
  try {
    return JSON.parse(source) as unknown;
  } catch (error) {
    throw new ConfigError(
      `The configuration ${file} is not JSON: ${messageOf(error)}`,
    );
  }
}

/**
 * Loads a configuration file, by default `arc.config.json` in the project
 * directory, and fills in every setting it leaves out. A file named on the
 * command line must exist; the default one may be absent.
 */
export async function loadConfig(file?: string): Promise<Config> {
  const path: string = file ? resolve(file) : defaultConfigFile;
  return parse(
    ConfigSchema,
    await read(path, file !== undefined),
    `The configuration ${path}`,
    (message: string) => new ConfigError(message),
  );
}
