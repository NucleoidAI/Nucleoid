import { readFile } from "node:fs/promises";
import { memoize } from "../core/decorators/index.ts";

/** The grammar of the Nucleoid code that the instruction datasets use. */
export interface Grammar {
  /** The notation the grammar is written in. */
  readonly notation: string;
  text(): Promise<string>;
}

/** The grammar as one W3C EBNF file. */
export class GrammarFile implements Grammar {
  readonly notation = "W3C EBNF";

  constructor(private readonly file: string) {}

  /** Reads the grammar once; a run sees the file as it was at first use. */
  @memoize
  text(): Promise<string> {
    return readFile(this.file, "utf8");
  }
}
