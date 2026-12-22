import * as z from "zod";
import { ConfigError } from "./errors.ts";
import { parse } from "./validation.ts";

type RawOptions = Readonly<Record<string, unknown>>;

/** How a configuration picks one implementation: its name and its options. */
export interface Selection {
  readonly use: string;
  readonly options: RawOptions;
}

/** The options of an implementation that takes none. */
export type NoOptions = Record<string, never>;

type Implementation<Product, Context, Options> = new (
  context: Context,
  options: Options,
) => Product;

interface Entry<Product, Context> {
  /** Checks the options and fills in the ones left out. */
  readonly options: (raw: RawOptions) => RawOptions;
  readonly create: (context: Context, raw: RawOptions) => Product;
}

/**
 * The implementations of one kind of component, such as the language models
 * or the test-input separators, by the name a configuration selects them
 * with. A class joins through the `register` decorator, which also names the
 * schema its options must match:
 *
 *     @separators.register("connected_components", Options)
 *     class ConnectedComponents implements Separator { ... }
 *
 * Every implementation is built from the same context, the services its kind
 * may use, and from its own validated options.
 */
export class Registry<Product, Context = void> {
  private readonly entries = new Map<string, Entry<Product, Context>>();

  constructor(private readonly kind: string) {}

  register<Options extends RawOptions = NoOptions>(
    name: string,
    options?: z.ZodType<Options>,
  ) {
    const schema: z.ZodType<Options> =
      options ?? (z.strictObject({}) as unknown as z.ZodType<Options>);
    const check = (raw: RawOptions): Options =>
      parse(
        schema,
        raw,
        `The configuration of the ${this.kind} "${name}"`,
        (message: string) => new ConfigError(message),
      );

    return <Class extends Implementation<Product, Context, Options>>(
      implementation: Class,
      _context: ClassDecoratorContext<Class>,
    ): void => {
      if (this.entries.has(name)) {
        throw new Error(`The ${this.kind} "${name}" is registered twice`);
      }
      this.entries.set(name, {
        options: check,
        create: (context: Context, raw: RawOptions) =>
          new implementation(context, check(raw)),
      });
    };
  }

  /** The selection with every option its implementation takes spelled out. */
  resolve(selection: Selection): Selection {
    return {
      use: selection.use,
      options: this.entry(selection).options(selection.options),
    };
  }

  create(selection: Selection, context: Context): Product {
    return this.entry(selection).create(context, selection.options);
  }

  get names(): string[] {
    return [...this.entries.keys()];
  }

  private entry({ use }: Selection): Entry<Product, Context> {
    const entry = this.entries.get(use);
    if (!entry) {
      throw new ConfigError(
        `Unknown ${this.kind} "${use}". Registered: ${this.names.join(", ")}`,
      );
    }
    return entry;
  }
}
