import { readdir, readFile } from "node:fs/promises";
import { join } from "node:path";
import { memoize } from "../core/decorators/index.ts";
import { verify } from "../core/validation.ts";
import {
  InstructionDatasetSchema,
  type InstructionDataset,
} from "../domain/schema.ts";

/**
 * Which instruction datasets a run shows the model: all of them, or the
 * genesis datasets with the running puzzle's own.
 */
export const FEW_SHOT_SCOPES = ["all", "puzzle"] as const;

export type FewShotScope = (typeof FEW_SHOT_SCOPES)[number];

/** The annotated puzzles that prompts show the model as few-shot examples. */
export interface InstructionLibrary {
  datasets(): Promise<readonly InstructionDataset[]>;
}

/**
 * Each non-genesis puzzle's dataset is named after its eight-digit hexadecimal
 * ARC puzzle ID; the genesis datasets have topic names, such as `core`.
 */
function isGenesis(name: string): boolean {
  return !/^dataset\.[0-9a-f]{8}\.json$/.test(name);
}

/** One instruction dataset and the file it was read from. */
export interface DatasetFile {
  readonly file: string;
  readonly dataset: InstructionDataset;
}

/** Instruction datasets as the JSON files of one directory, in name order. */
export class DatasetDirectory implements InstructionLibrary {
  /**
   * With a puzzle ID, the library narrows to the genesis datasets and that
   * puzzle's own; without one it holds every dataset.
   */
  constructor(
    private readonly directory: string,
    private readonly only?: string,
  ) {}

  async datasets(): Promise<readonly InstructionDataset[]> {
    return (await this.files()).map(({ dataset }: DatasetFile) => dataset);
  }

  /** Reads the datasets once; a run sees the files as they were at first use. */
  @memoize
  async files(): Promise<readonly DatasetFile[]> {
    const own: string | undefined =
      this.only === undefined
        ? undefined
        : `dataset.${this.only}.json`.toLowerCase();
    const files: string[] = (
      await readdir(this.directory, { withFileTypes: true })
    )
      .filter((file) => {
        const name: string = file.name.toLowerCase();
        return (
          file.isFile() &&
          name.endsWith(".json") &&
          !name.startsWith(".env") &&
          (own === undefined || isGenesis(name) || name === own)
        );
      })
      .map((file) => file.name)
      .sort();

    return Promise.all(
      files.map(async (file: string) => ({
        file,
        dataset: verify(
          InstructionDatasetSchema,
          JSON.parse(await readFile(join(this.directory, file), "utf8")),
          `The instruction dataset ${file}`,
        ),
      })),
    );
  }
}
