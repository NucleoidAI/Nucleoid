import { readdir, readFile, stat } from "node:fs/promises";
import { join } from "node:path";
import type {
  Grid,
  PuzzleDetail,
  PuzzleObject,
  PuzzlePair,
  PuzzleSummary,
} from "./model.ts";

type Annotated = Omit<PuzzlePair, "role" | "number">;

interface Dataset {
  class_declaration: string;
  declarations: string[];
  output_canvas: string;
  pairs: [Annotated, ...Annotated[]];
}

interface Split {
  train: number;
  test: number;
}

interface Entry {
  stamp: string;
  summary: PuzzleSummary | undefined;
}

const prefix = "dataset.";
const suffix = ".json";
const datasetFile = /^dataset\.[0-9a-f]{8}\.json$/;
const puzzleId = /^[0-9a-f]{8}$/;
const colors = 10;

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isGrid(value: unknown): value is Grid {
  return (
    Array.isArray(value) &&
    value.every(
      (row: unknown) =>
        Array.isArray(row) &&
        row.every(
          (cell: unknown) =>
            typeof cell === "number" &&
            Number.isInteger(cell) &&
            cell >= 0 &&
            cell < colors,
        ),
    )
  );
}

function isStrings(value: unknown): value is string[] {
  return (
    Array.isArray(value) &&
    value.every((item: unknown) => typeof item === "string")
  );
}

function isMissing(error: unknown): boolean {
  return error instanceof Error && "code" in error && error.code === "ENOENT";
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function parseObject(value: unknown, place: string): PuzzleObject {
  if (
    !isRecord(value) ||
    typeof value.instance_name !== "string" ||
    typeof value.implementation !== "string" ||
    !isGrid(value.input_instance_matrix) ||
    !isGrid(value.output_instance_matrix)
  ) {
    throw new Error(`${place} lacks a name, an implementation or a grid`);
  }
  return {
    name: value.instance_name,
    input: value.input_instance_matrix,
    output: value.output_instance_matrix,
    implementation: value.implementation,
    input_value: value.input_value,
    output_value: value.output_value,
  };
}

function parsePair(value: unknown, place: string): Annotated {
  if (
    !isRecord(value) ||
    !isGrid(value.input_matrix) ||
    !isGrid(value.output_matrix) ||
    !Array.isArray(value.instances)
  ) {
    throw new Error(`${place} lacks a grid or its instances`);
  }
  return {
    input: value.input_matrix,
    output: value.output_matrix,
    objects: value.instances.map((instance: unknown, index: number) =>
      parseObject(instance, `${place}, instance ${index + 1}`),
    ),
  };
}

function parseDataset(source: string): Dataset {
  const data: unknown = JSON.parse(source);
  if (!isRecord(data)) {
    throw new Error("it is not an object");
  }
  const { class_declaration, declarations, output_canvas, dataset } = data;
  if (
    typeof class_declaration !== "string" ||
    !isStrings(declarations) ||
    typeof output_canvas !== "string" ||
    !Array.isArray(dataset)
  ) {
    throw new Error(
      "it lacks class_declaration, declarations, output_canvas or dataset",
    );
  }
  const [first, ...rest] = dataset.map((pair: unknown, index: number) =>
    parsePair(pair, `pair ${index + 1}`),
  );
  if (first === undefined) {
    throw new Error("it has no pairs");
  }
  return {
    class_declaration,
    declarations,
    output_canvas,
    pairs: [first, ...rest],
  };
}

async function splitOf(file: string): Promise<Split | undefined> {
  try {
    const data: unknown = JSON.parse(await readFile(file, "utf8"));
    return isRecord(data) &&
      Array.isArray(data.train) &&
      Array.isArray(data.test)
      ? { train: data.train.length, test: data.test.length }
      : undefined;
  } catch {
    return undefined;
  }
}

function place(
  index: number,
  split: Split | undefined,
): Pick<PuzzlePair, "role" | "number"> {
  if (!split || index < split.train) {
    return { role: "train", number: index + 1 };
  }
  if (index < split.train + split.test) {
    return { role: "test", number: index - split.train + 1 };
  }
  return { role: "case", number: index - split.train - split.test + 1 };
}

export class Catalog {
  private readonly datasets: string;
  private readonly puzzles: string;
  private readonly entries = new Map<string, Entry>();

  constructor(datasets: string, puzzles: string) {
    this.datasets = datasets;
    this.puzzles = puzzles;
  }

  async list(): Promise<PuzzleSummary[]> {
    const names: string[] = (await readdir(this.datasets))
      .filter((name: string) => datasetFile.test(name))
      .sort();
    const summaries = await Promise.all(
      names.map((name: string) => this.summary(name)),
    );
    for (const name of [...this.entries.keys()]) {
      if (!names.includes(name)) {
        this.entries.delete(name);
      }
    }
    return summaries.filter((summary) => summary !== undefined);
  }

  async has(puzzle_id: string): Promise<boolean> {
    return (await this.list()).some(({ id }) => id === puzzle_id);
  }

  async detail(puzzle_id: string): Promise<PuzzleDetail | undefined> {
    if (!puzzleId.test(puzzle_id)) {
      return undefined;
    }
    let source: string;
    try {
      source = await readFile(
        join(this.datasets, `${prefix}${puzzle_id}${suffix}`),
        "utf8",
      );
    } catch (error) {
      if (isMissing(error)) {
        return undefined;
      }
      throw error;
    }
    const { pairs, ...model } = parseDataset(source);
    const split: Split | undefined = await splitOf(
      join(this.puzzles, `${puzzle_id}${suffix}`),
    );
    return {
      id: puzzle_id,
      ...model,
      pairs: pairs.map((pair: Annotated, index: number) => ({
        ...place(index, split),
        ...pair,
      })),
    };
  }

  private async summary(name: string): Promise<PuzzleSummary | undefined> {
    const file: string = join(this.datasets, name);
    try {
      const { mtimeMs, size } = await stat(file);
      const stamp = `${mtimeMs}:${size}`;
      const known: Entry | undefined = this.entries.get(name);
      if (known?.stamp === stamp) {
        return known.summary;
      }
      let summary: PuzzleSummary | undefined;
      try {
        const { pairs } = parseDataset(await readFile(file, "utf8"));
        summary = {
          id: name.slice(prefix.length, -suffix.length),
          pairs: pairs.length,
          cover: pairs[0].input,
        };
      } catch (error) {
        console.warn(`Skipping ${file}: ${messageOf(error)}`);
      }
      this.entries.set(name, { stamp, summary });
      return summary;
    } catch (error) {
      if (isMissing(error)) {
        return undefined;
      }
      throw error;
    }
  }
}
