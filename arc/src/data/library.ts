import { readdir, readFile } from "node:fs/promises";
import { join } from "node:path";
import { memoize } from "../core/decorators/index.ts";
import { verify } from "../core/validation.ts";
import {
  InstructionDatasetSchema,
  type InstructionDataset,
} from "../domain/schema.ts";

/**
 * Which instruction datasets a run takes as examples: all of them, the
 * genesis datasets with the running puzzle's own, or none.
 */
export const FEW_SHOT_SCOPES = ["all", "puzzle", "none"] as const;

export type FewShotScope = (typeof FEW_SHOT_SCOPES)[number];

/**
 * How the examples reach the agent: all of them in the model's context from
 * the start, or through the `examples` tool, as the agent asks for them.
 */
export const FEW_SHOT_DELIVERIES = ["context", "tool"] as const;

export type FewShotDelivery = (typeof FEW_SHOT_DELIVERIES)[number];

export interface FewShotSettings {
  readonly scope: FewShotScope;
  readonly delivery: FewShotDelivery;
}

/** One annotated puzzle: an instruction dataset under the name it is read by. */
export interface Example {
  /** `core` for `dataset.core.json`, a puzzle ID for `dataset.<id>.json`. */
  readonly id: string;
  readonly dataset: InstructionDataset;
}

/** The annotated puzzles the agent gets as examples. */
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
  constructor(
    private readonly directory: string,
    private readonly scope: FewShotScope = "all",
    /** The running puzzle, whose own dataset the scope `puzzle` takes in. */
    private readonly puzzle_id?: string,
  ) {}

  /** Reads the datasets once; a run sees the files as they were at first use. */
  @memoize
  async examples(): Promise<readonly Example[]> {
    const files = (await readdir(this.directory, { withFileTypes: true }))
      .filter((file) => file.isFile())
      .flatMap((file) => {
        const id: string | undefined = datasetFile.exec(
          file.name.toLowerCase(),
        )?.[1];
        return id !== undefined && this.admits(id)
          ? [{ id, name: file.name }]
          : [];
      })
      .sort((first, second) =>
        first.name < second.name ? -1 : first.name > second.name ? 1 : 0,
      );

    return Promise.all(
      files.map(async ({ id, name }) => ({
        id,
        dataset: verify(
          InstructionDatasetSchema,
          JSON.parse(await readFile(join(this.directory, name), "utf8")),
          `The instruction dataset ${name}`,
        ),
      })),
    );
  }

  /** Whether the scope takes in the dataset of that name. */
  private admits(id: string): boolean {
    switch (this.scope) {
      case "all":
        return true;
      case "puzzle":
        return isGenesis(id) || id === this.puzzle_id?.toLowerCase();
      case "none":
        return false;
    }
  }
}
