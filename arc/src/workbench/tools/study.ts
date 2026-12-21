import { requires } from "../../core/decorators/index.ts";
import type { Grammar } from "../../data/grammar.ts";
import type { ExampleLibrary } from "../../data/library.ts";
import { countChanges } from "../../domain/change.ts";
import { crop, measure, separate, type Grid } from "../../domain/matrix.ts";
import type { Progress } from "../progress.ts";
import {
  ComponentsInput,
  ExamplesInput,
  GrammarInput,
  PuzzleInput,
  StatusInput,
} from "../schema.ts";
import { Rejection, tool, type Answer, type Body } from "../tool.ts";
import { open, Toolset } from "../toolset.ts";

function sizeOf(matrix: Grid): { width: number; height: number } {
  return { width: matrix[0]?.length ?? 0, height: matrix.length };
}

function colorsOf(matrix: Grid): number[] {
  return [...new Set(matrix.flat())]
    .filter((color: number) => color !== 0)
    .sort((first: number, second: number) => first - second);
}

/** What a component's cells measure: its number, its place and size, and its colors. */
function measuresOf(component: Grid, index: number): Body {
  const { x, y, width, height, volume } = measure(component);
  return {
    component: index + 1,
    x,
    y,
    width,
    height,
    volume,
    colors: colorsOf(component),
  };
}

/**
 * The components the test input comes with when the run separates it, with
 * their measures and cells cropped to their bounding boxes.
 */
function given(components: readonly Grid[] | undefined): Body {
  return components
    ? {
        input_components: components.map((component: Grid, index: number) => ({
          ...measuresOf(component, index),
          crop: crop(component),
        })),
      }
    : {};
}

/**
 * What the agent reads: the puzzle with test components and kept synthesis
 * pairs, the solved examples it learns the language from, the grammar of
 * that language, and how far its own work has come. None changes the work.
 */
export class StudyTools extends Toolset {
  constructor(
    progress: Progress,
    private readonly sources: {
      readonly library: ExampleLibrary;
      readonly grammar: Grammar;
    },
  ) {
    super(progress);
  }

  @tool({
    name: "puzzle",
    description:
      "Returns the original training pairs in `train`, the current kept synthesis pairs in `synthesized` (source `pair`, `variation`, input and model-produced output grids), and the test input. Read again before setting test instances for up-to-date prediction examples. When startup separation is enabled, only the test input includes `input_components`: its nonzero cells in connected groups, each with its place, size, volume, colors, and cells as `crop`.",
    input: PuzzleInput,
    reads: true,
  })
  @requires(open)
  puzzle(): Promise<Answer> {
    const { progress } = this;
    const { task, train, test, separation, synthesized } = progress;
    return Promise.resolve({
      result: {
        puzzle_id: task.puzzle_id,
        // How the components were made, for an agent that wants them another way.
        ...(separation ? { separation } : {}),
        train: train.map(({ pair, input_matrix, output_matrix }) => ({
          pair,
          input_matrix,
          output_matrix,
        })),
        synthesized: synthesized.flatMap((variant) => {
          const { kept } = progress.outcome(variant);
          const { pair, variation } = variant;
          return kept ? [{ pair, variation, ...kept }] : [];
        }),
        test: { input_matrix: test.input_matrix, ...given(test.components) },
      },
      display: { kind: "puzzle_read" },
    });
  }

  @tool({
    name: "examples",
    description:
      "Without `id`, lists the solved example puzzles; `changes` counts what becomes of the objects of each. With `id`, returns that example: its world model and, unless `view` is `model`, its annotated pairs.",
    input: ExamplesInput,
    reads: true,
  })
  @requires(open)
  async examples({ id, view }: ExamplesInput): Promise<Answer> {
    const examples = await this.sources.library.examples();

    if (id === undefined) {
      return {
        result: {
          examples: examples.map(({ id: example_id, dataset }) => {
            const [first] = dataset.dataset;
            const instances = dataset.dataset.flatMap((pair) => pair.instances);
            return {
              id: example_id,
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
    reads: true,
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
      "Separates only the test input's nonzero cells into connected components and measures each. Returns each component as a matrix of the test input's size.",
    input: ComponentsInput,
    reads: true,
  })
  @requires(open)
  components({ scope, side, ...options }: ComponentsInput): Promise<Answer> {
    const { input_matrix: matrix } = this.progress.test;
    const components: Grid[] = separate(matrix, options);

    return Promise.resolve({
      result: {
        scope,
        side,
        components: components.map((component: Grid, index: number) => ({
          ...measuresOf(component, index),
          matrix: component,
        })),
      },
      display: {
        kind: "components_separated",
        separation: { matrix, components },
      },
    });
  }

  @tool({
    name: "status",
    description:
      "Returns the work so far, what remains to do and every open check. The work is the world model and the statement of each object.",
    input: StatusInput,
    reads: true,
  })
  status(): Answer {
    return {
      result: this.progress.status(),
      display: { kind: "status_read" },
    };
  }
}
