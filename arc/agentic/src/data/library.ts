import { readdir, readFile } from "node:fs/promises";
import { join } from "node:path";
import { memoize } from "../core/decorators/index.ts";
import { verify } from "../core/validation.ts";
import {
  InstructionDatasetSchema,
  type InstructionDataset,
} from "../domain/schema.ts";
import { KindNames } from "./kinds.ts";

/**
 * Which instruction datasets a run offers the agent: all of them, or the
 * genesis datasets with the running puzzle's own.
 */
export const FEW_SHOT_SCOPES = ["all", "puzzle"] as const;

/** One annotated puzzle: an instruction dataset under the name it is read by. */
export interface Example {
  /** `core` for `dataset.core.json`, a puzzle ID for `dataset.<id>.json`. */
  readonly id: string;
  readonly dataset: InstructionDataset;
}

/** The annotated puzzles the agent may read as examples. */
export interface ExampleLibrary {
  examples(): Promise<readonly Example[]>;
}

const datasetFile = /^dataset\.(.+)\.json$/;

/**
 * Each non-genesis puzzle's dataset is named after its eight-digit hexadecimal
 * ARC puzzle ID; the genesis datasets have topic names, such as `core`.
 */
function isGenesis(id: string): boolean {
  return !/^[0-9a-f]{8}$/.test(id);
}

/** Instruction datasets as the `dataset.<id>.json` files of one directory, in name order. */
export class DatasetDirectory implements ExampleLibrary {
  /**
   * With a puzzle ID, the library narrows to the genesis datasets and that
   * puzzle's own; without one it holds every dataset.
   */
  constructor(
    private readonly directory: string,
    private readonly only?: string,
  ) {}

  /**
   * Reads the datasets once; a run sees the files as they were at first use,
   * with each kind under the random name it was given then.
   */
  @memoize
  async examples(): Promise<readonly Example[]> {
    const own: string | undefined = this.only?.toLowerCase();
    const files = (await readdir(this.directory, { withFileTypes: true }))
      .filter((file) => file.isFile())
      .flatMap((file) => {
        const id: string | undefined = datasetFile.exec(
          file.name.toLowerCase(),
        )?.[1];
        return id !== undefined &&
          (own === undefined || isGenesis(id) || id === own)
          ? [{ id, name: file.name }]
          : [];
      })
      .sort((first, second) =>
        first.name < second.name ? -1 : first.name > second.name ? 1 : 0,
      );

    const kinds = new KindNames();
    return Promise.all(
      files.map(async ({ id, name }) => ({
        id,
        dataset: verify(
          InstructionDatasetSchema,
          JSON.parse(
            await readFile(join(this.directory, name), "utf8"),
            kinds.reviver(),
          ),
          `The instruction dataset ${name}`,
        ),
      })),
    );
  }
}
