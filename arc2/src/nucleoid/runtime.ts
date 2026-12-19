import { Registry } from "../core/registry.ts";

/** Runs Nucleoid programs. */
export interface NucleoidRuntime {
  /** The version the runtime reports for itself. */
  version(): Promise<string>;
  /** Runs a program and returns the JSON value of its last statement. */
  run(source: string): Promise<unknown>;
}

export interface RuntimeContext {
  /** The project directory that relative paths in options start from. */
  readonly root: string;
}

export const runtimes = new Registry<NucleoidRuntime, RuntimeContext>(
  "Nucleoid runtime",
);
