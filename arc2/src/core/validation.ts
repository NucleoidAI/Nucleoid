import * as z from "zod";

/** Where a value departs from its schema: an error code and a field path. */
export interface Issue {
  readonly code: string;
  readonly path: readonly (string | number)[];
}

/**
 * Data from outside the solver, such as a model response or a Nucleoid
 * result, does not have the shape it must have. The message is one JSON
 * document of error codes and field paths, because a rejected attempt's
 * message goes back to the model.
 */
export class InvalidDataError extends Error {
  static {
    this.prototype.name = "InvalidDataError";
  }

  constructor(
    readonly code: string,
    readonly issues: readonly Issue[],
  ) {
    super(JSON.stringify({ error: code, issues }));
  }
}

type Fail = (message: string) => Error;

const error: Fail = (message: string) => new Error(message);

/**
 * Checks a value a program produced, such as a model response or a Nucleoid
 * result, and returns the value itself rather than the schema's output, so
 * its keys keep the order they arrived in and keys the schema does not name
 * stay. Prompts and the run log serialize these values, and their bytes
 * follow that order. The schema must therefore describe the value as it is,
 * without defaults or transforms. A failure is an `InvalidDataError` under
 * the given code.
 */
export function conform<T>(
  schema: z.ZodType<T>,
  value: unknown,
  code: string,
): T {
  const result = schema.safeParse(value);
  if (!result.success) {
    throw new InvalidDataError(code, issuesOf(result.error));
  }
  return value as T;
}

/**
 * The issues of a failed check as codes and paths, each once. A schema's own
 * rule reports the code it was given as its message, such as
 * `not_rectangular`.
 */
function issuesOf(error: z.ZodError): Issue[] {
  const issues = new Map<string, Issue>();
  for (const { code, message, path } of error.issues) {
    const issue: Issue = {
      code: code === "custom" && /^[a-z_]+$/.test(message) ? message : code,
      path: path.map((key: PropertyKey) =>
        typeof key === "symbol" ? String(key) : key,
      ),
    };
    issues.set(JSON.stringify(issue), issue);
  }
  return [...issues.values()];
}

/**
 * Checks a value read from a file a person keeps, such as a puzzle or an
 * instruction dataset, and returns the value itself, as `conform` does. A
 * failure names the source and lists every problem with its path.
 */
export function verify<T>(
  schema: z.ZodType<T>,
  value: unknown,
  source: string,
  fail: Fail = error,
): T {
  const result = schema.safeParse(value);
  if (!result.success) {
    throw fail(`${source} is invalid:\n${z.prettifyError(result.error)}`);
  }
  return value as T;
}

/**
 * Parses a value a person wrote, such as a configuration file, and returns
 * the schema's output, with its defaults filled in. A failure names the
 * source and lists every problem with its path.
 */
export function parse<T>(
  schema: z.ZodType<T>,
  value: unknown,
  source: string,
  fail: Fail = error,
): T {
  const result = schema.safeParse(value);
  if (!result.success) {
    throw fail(`${source} is invalid:\n${z.prettifyError(result.error)}`);
  }
  return result.data;
}
