/** Reads the message of whatever a `catch` clause received. */
export function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/**
 * Each error class names itself on its prototype rather than in a field, so
 * the name is already there when the stack trace is captured.
 */

/** The configuration file or a command-line argument is unusable. */
export class ConfigError extends Error {
  static {
    this.prototype.name = "ConfigError";
  }
}

/** The Nucleoid executable failed, or printed something that is not a result. */
export class NucleoidError extends Error {
  static {
    this.prototype.name = "NucleoidError";
  }
}

/** A language model request failed, or its response is unusable. */
export class ModelError extends Error {
  static {
    this.prototype.name = "ModelError";
  }
}

/** A language model request failed in a way that another request may not. */
export class TransientModelError extends ModelError {
  static {
    this.prototype.name = "TransientModelError";
  }
}
