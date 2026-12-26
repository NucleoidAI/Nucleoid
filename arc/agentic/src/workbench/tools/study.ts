import { requires } from "../../core/decorators/index.ts";
import type { Grammar } from "../../data/grammar.ts";
import type { ExampleLibrary } from "../../data/library.ts";
import type { RelatedExample } from "../../data/search.ts";
import { countChanges } from "../../domain/change.ts";
import { measure, separate, type Grid } from "../../domain/matrix.ts";
import type { Loop } from "../loop.ts";
import type { Progress, Slot } from "../progress.ts";
import {
  ComponentsInput,
  ExamplesInput,
  GrammarInput,
  PuzzleInput,
  StatusInput,
} from "../schema.ts";
import { Rejection, tool, type Answer } from "../tool.ts";
import { open, Toolset } from "../toolset.ts";

function sizeOf(matrix: Grid): { width: number; height: number } {
  return { width: matrix[0]?.length ?? 0, height: matrix.length };
}

function colorsOf(matrix: Grid): number[] {
  return [...new Set(matrix.flat())]
    .filter((color: number) => color !== 0)
    .sort((first: number, second: number) => first - second);
}

/**
 * What the agent reads: the puzzle, the solved examples it learns the
 * language from, the grammar of that language, the connected components of a
 * grid, and how far its own work has come. None of these changes anything.
 */
export class StudyTools extends Toolset {
  constructor(
    progress: Progress,
    loop: Loop | undefined,
    private readonly sources: {
      readonly library: ExampleLibrary;
      readonly grammar: Grammar;
      readonly related: readonly RelatedExample[];
    },
  ) {
    super(progress, loop);
  }

  @tool({
    name: "puzzle",
    description:
      "Returns the puzzle: every training pair's input and output, and the test input.",
    input: PuzzleInput,
  })
  @requires(open)
  puzzle(): Promise<Answer> {
    const { task, train, test } = this.progress;
    return Promise.resolve({
      result: {
        puzzle_id: task.puzzle_id,
        train: train.map(({ pair, input_matrix, output_matrix }) => ({
          pair,
          input_matrix,
          output_matrix,
        })),
        test: { input_matrix: test.input_matrix },
      },
      display: { kind: "puzzle_read" },
    });
  }

  @tool({
    name: "examples",
    description:
      "Without `id`, lists the solved example puzzles; `changes` counts what becomes of the objects of each. The examples that a search found closest to this puzzle come first, ranked by `related`. With `id`, returns that example: its world model and, unless `view` is `model`, its annotated pairs.",
    input: ExamplesInput,
  })
  @requires(open)
  async examples({ id, view }: ExamplesInput): Promise<Answer> {
    const examples = await this.sources.library.examples();

    if (id === undefined) {
      const ranks = new Map(
        this.sources.related.map(({ id: found }, index): [string, number] => [
          found,
          index + 1,
        ]),
      );
      const last = examples.length + 1;
      const listed = examples.toSorted(
        (first, second) =>
          (ranks.get(first.id) ?? last) - (ranks.get(second.id) ?? last),
      );
      return {
        result: {
          examples: listed.map(({ id: example_id, dataset }) => {
            const [first] = dataset.dataset;
            const instances = dataset.dataset.flatMap((pair) => pair.instances);
            return {
              id: example_id,
              ...(ranks.has(example_id)
                ? { related: ranks.get(example_id) }
                : {}),
              changes: countChanges(instances),
              pairs: dataset.dataset.length,
              instances: instances.length,
              declarations: dataset.declarations.length,
              output_canvas: dataset.output_canvas,
              ...(first
                ? {
                    input_size: sizeOf(first.input_matrix),
                    output_size: sizeOf(first.output_matrix),
                  }
                : {}),
            };
          }),
        },
        display: { kind: "examples_listed", count: examples.length },
      };
    }

    const example = examples.find((candidate) => candidate.id === id);
    if (!example) {
      throw new Rejection("unknown_example", [
        { code: "unknown_example", path: ["id"] },
      ]);
    }
    const { class_declaration, declarations, output_canvas } = example.dataset;
    return {
      result: {
        id,
        example:
          view === "model"
            ? { class_declaration, declarations, output_canvas }
            : example.dataset,
      },
      display: { kind: "example_read", id, view },
    };
  }

  @tool({
    name: "grammar",
    description:
      "Returns the grammar of the Nucleoid code that the examples use.",
    input: GrammarInput,
  })
  @requires(open)
  async grammar(): Promise<Answer> {
    const { grammar } = this.sources;
    return {
      result: { notation: grammar.notation, grammar: await grammar.text() },
      display: { kind: "grammar_read" },
    };
  }

  @tool({
    name: "components",
    description:
      "Separates the nonzero cells of a training input, a training output or the test input into connected components and measures each.",
    input: ComponentsInput,
  })
  @requires(open)
  components({
    scope,
    pair,
    side,
    connectivity,
    same_color,
    gap,
  }: ComponentsInput): Promise<Answer> {
    const slot: Slot = this.progress.slot(scope, pair);
    if (slot.scope === "test" && side === "output") {
      // The expected test output is not here to be separated.
      throw new Rejection("unknown_grid", [
        { code: "unknown_grid", path: ["side"] },
      ]);
    }
    const matrix: Grid =
      slot.scope === "train" && side === "output"
        ? slot.output_matrix
        : slot.input_matrix;
    const components: Grid[] = separate(matrix, {
      connectivity,
      same_color,
      gap,
    });

    return Promise.resolve({
      result: {
        scope,
        ...(slot.scope === "train" ? { pair: slot.pair } : {}),
        side,
        components: components.map((component: Grid, index: number) => {
          const { x, y, width, height, volume } = measure(component);
          return {
            component: index + 1,
            x,
            y,
            width,
            height,
            volume,
            colors: colorsOf(component),
            matrix: component,
          };
        }),
      },
      display: {
        kind: "components_separated",
        scope,
        pair: slot.scope === "train" ? slot.pair : undefined,
        side,
        matrix,
        components,
      },
    });
  }

  @tool({
    name: "status",
    description:
      "Returns what is done, what remains to do and every open check.",
    input: StatusInput,
  })
  status(): Answer {
    return {
      result: this.work.status(),
      display: { kind: "status_read" },
    };
  }
}
