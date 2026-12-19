import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { verify } from "../core/validation.ts";
import type { Puzzle } from "../domain/model.ts";
import { PuzzleFileSchema } from "../domain/schema.ts";

export interface PuzzleSource {
  load(puzzle_id: string): Promise<Puzzle>;
}

/** ARC puzzles as one JSON file each, named after the puzzle ID. */
export class PuzzleDirectory implements PuzzleSource {
  constructor(private readonly directory: string) {}

  async load(puzzle_id: string): Promise<Puzzle> {
    const file: string = join(this.directory, `${puzzle_id}.json`);
    const { train, test } = verify(
      PuzzleFileSchema,
      JSON.parse(await readFile(file, "utf8")),
      `The puzzle file ${file}`,
    );
    return { train, test: test[0] };
  }
}
