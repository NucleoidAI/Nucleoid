import { readdir, readFile, stat } from "node:fs/promises";
import { join } from "node:path";
import type {
  Grid,
  PuzzleDetail,
  PuzzleObject,
  PuzzlePair,
  PuzzleSet,
  PuzzleSummary,
  WorldModel,
} from "./model.ts";
import { isGrid, isRecord, isStrings } from "./shapes.ts";

type Annotated = Omit<PuzzlePair, "role" | "number">;

type Brief = Pick<PuzzleSummary, "train" | "test" | "cover">;

interface Dataset extends WorldModel {
  pairs: [Annotated, ...Annotated[]];
}

interface Sides {
  input: Grid;
  output: Grid;
}

interface Puzzle {
  train: [Sides, ...Sides[]];
  test: Sides[];
}

interface Split {
  train: number;
  test: number;
}

interface Entry<T> {
  stamp: string;
  value: T | undefined;
}

const prefix = "dataset.";
const suffix = ".json";
const datasetFile = /^dataset\.[0-9a-f]{8}\.json$/;
const puzzleFile = /^[0-9a-f]{8}\.json$/;
const puzzleId = /^[0-9a-f]{8}$/;
const sets: readonly PuzzleSet[] = ["training", "evaluation"];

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

function isDataset(source: string): true {
  parseDataset(source);
  return true;
}

function parseSides(value: unknown, place: string): Sides {
  if (!isRecord(value) || !isGrid(value.input) || !isGrid(value.output)) {
    throw new Error(`${place} lacks a grid`);
  }
  return { input: value.input, output: value.output };
}

function parsePuzzle(source: string): Puzzle {
  const data: unknown = JSON.parse(source);
  if (
    !isRecord(data) ||
    !Array.isArray(data.train) ||
    !Array.isArray(data.test)
  ) {
    throw new Error("it lacks train or test");
  }
  const [first, ...rest] = data.train.map((pair: unknown, index: number) =>
    parseSides(pair, `training pair ${index + 1}`),
  );
  if (first === undefined) {
    throw new Error("it has no training pairs");
  }
  return {
    train: [first, ...rest],
    test: data.test.map((pair: unknown, index: number) =>
      parseSides(pair, `test pair ${index + 1}`),
    ),
  };
}

function briefOf(source: string): Brief {
  const { train, test } = parsePuzzle(source);
  return { train: train.length, test: test.length, cover: train[0].input };
}

async function load<T>(
  file: string,
  parse: (source: string) => T,
): Promise<T | undefined> {
  let source: string;
  try {
    source = await readFile(file, "utf8");
  } catch (error) {
    if (isMissing(error)) {
      return undefined;
    }
    throw error;
  }
  try {
    return parse(source);
  } catch {
    return undefined;
  }
}

function place(
  index: number,
  split: Split,
): Pick<PuzzlePair, "role" | "number"> {
  if (index < split.train) {
    return { role: "train", number: index + 1 };
  }
  if (index < split.train + split.test) {
    return { role: "test", number: index - split.train + 1 };
  }
  return { role: "case", number: index - split.train - split.test + 1 };
}

class Folder<T> {
  private readonly directory: string;
  private readonly pattern: RegExp;
  private readonly parse: (source: string) => T;
  private readonly entries = new Map<string, Entry<T>>();

  constructor(
    directory: string,
    pattern: RegExp,
    parse: (source: string) => T,
  ) {
    this.directory = directory;
    this.pattern = pattern;
    this.parse = parse;
  }

  file(name: string): string {
    return join(this.directory, name);
  }

  async names(): Promise<string[]> {
    let found: string[];
    try {
      found = await readdir(this.directory);
    } catch (error) {
      if (!isMissing(error)) {
        throw error;
      }
      found = [];
    }
    const names: string[] = found
      .filter((name: string) => this.pattern.test(name))
      .sort();
    const kept = new Set<string>(names);
    for (const name of [...this.entries.keys()]) {
      if (!kept.has(name)) {
        this.entries.delete(name);
      }
    }
    return names;
  }

  async read(name: string): Promise<T | undefined> {
    const file: string = this.file(name);
    try {
      const { mtimeMs, size } = await stat(file);
      const stamp = `${mtimeMs}:${size}`;
      const known: Entry<T> | undefined = this.entries.get(name);
      if (known?.stamp === stamp) {
        return known.value;
      }
      const source: string = await readFile(file, "utf8");
      let value: T | undefined;
      try {
        value = this.parse(source);
      } catch (error) {
        console.warn(`Skipping ${file}: ${messageOf(error)}`);
      }
      this.entries.set(name, { stamp, value });
      return value;
    } catch (error) {
      if (isMissing(error)) {
        this.entries.delete(name);
        return undefined;
      }
      throw error;
    }
  }
}

export class Catalog {
  private readonly datasets: Folder<true>;
  private readonly puzzles: Readonly<Record<PuzzleSet, Folder<Brief>>>;

  constructor(datasets: string, puzzles: Readonly<Record<PuzzleSet, string>>) {
    this.datasets = new Folder<true>(datasets, datasetFile, isDataset);
    this.puzzles = {
      training: new Folder<Brief>(puzzles.training, puzzleFile, briefOf),
      evaluation: new Folder<Brief>(puzzles.evaluation, puzzleFile, briefOf),
    };
  }

  async list(set: PuzzleSet): Promise<PuzzleSummary[]> {
    const folder: Folder<Brief> = this.puzzles[set];
    const [names, solved] = await Promise.all([folder.names(), this.solved()]);
    const briefs = await Promise.all(
      names.map((name: string) => folder.read(name)),
    );
    return names.flatMap((name: string, index: number): PuzzleSummary[] => {
      const brief: Brief | undefined = briefs[index];
      const id: string = name.slice(0, -suffix.length);
      return brief === undefined
        ? []
        : [{ id, set, ...brief, solved: solved.has(id) }];
    });
  }

  async find(puzzle_id: string): Promise<PuzzleSet | undefined> {
    if (!puzzleId.test(puzzle_id)) {
      return undefined;
    }
    for (const set of sets) {
      const brief: Brief | undefined = await this.puzzles[set].read(
        `${puzzle_id}${suffix}`,
      );
      if (brief !== undefined) {
        return set;
      }
    }
    return undefined;
  }

  async detail(puzzle_id: string): Promise<PuzzleDetail | undefined> {
    const set: PuzzleSet | undefined = await this.find(puzzle_id);
    if (set === undefined) {
      return undefined;
    }
    const [puzzle, dataset] = await Promise.all([
      load(this.puzzles[set].file(`${puzzle_id}${suffix}`), parsePuzzle),
      load(this.datasets.file(`${prefix}${puzzle_id}${suffix}`), parseDataset),
    ]);
    if (puzzle === undefined) {
      return undefined;
    }
    const split: Split = {
      train: puzzle.train.length,
      test: puzzle.test.length,
    };
    if (dataset === undefined) {
      return {
        id: puzzle_id,
        set,
        model: null,
        pairs: [...puzzle.train, ...puzzle.test].map(
          (pair: Sides, index: number) => ({
            ...place(index, split),
            ...pair,
            objects: [],
          }),
        ),
      };
    }
    const { pairs, ...model } = dataset;
    return {
      id: puzzle_id,
      set,
      model,
      pairs: pairs.map((pair: Annotated, index: number) => ({
        ...place(index, split),
        ...pair,
      })),
    };
  }

  private async solved(): Promise<Set<string>> {
    const names: string[] = await this.datasets.names();
    const checked = await Promise.all(
      names.map((name: string) => this.datasets.read(name)),
    );
    return new Set<string>(
      names
        .filter((_name: string, index: number) => checked[index] === true)
        .map((name: string) => name.slice(prefix.length, -suffix.length)),
    );
  }
}
