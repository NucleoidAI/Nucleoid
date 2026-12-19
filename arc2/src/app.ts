import { resolve } from "node:path";
import "./builtins.ts";
import type { Config } from "./config/schema.ts";
import type { Selection } from "./core/registry.ts";
import { DatasetDirectory } from "./data/library.ts";
import { PuzzleDirectory } from "./data/puzzles.ts";
import { Flow } from "./flow.ts";
import { Assistant } from "./llm/assistant.ts";
import { models, type LanguageModel } from "./llm/model.ts";
import { runtimes, type NucleoidRuntime } from "./nucleoid/runtime.ts";
import { World } from "./nucleoid/world.ts";
import { Journal } from "./reporting/journal.ts";
import { reporters, type Milestones } from "./reporting/milestones.ts";
import {
  implementers,
  inducers,
  orienters,
  renderers,
  separators,
  synthesizers,
  testSegmenters,
  trainingSegmenters,
  type StageServices,
} from "./stages/contracts.ts";
import { Encoder } from "./stages/encoding/encoder.ts";

/**
 * The configuration with every selection checked against its registry and
 * every option spelled out. An unknown name or a wrong option fails here,
 * before anything runs.
 */
export function resolveConfig(config: Config): Config {
  const { learning, encoding, augmentation, prediction } = config;
  return {
    ...config,
    reporter: reporters.resolve(config.reporter),
    nucleoid: runtimes.resolve(config.nucleoid),
    model: models.resolve(config.model),
    learning: {
      ...learning,
      inducer: inducers.resolve(learning.inducer),
      segmenter: trainingSegmenters.resolve(learning.segmenter),
    },
    encoding: {
      orienter: orienters.resolve(encoding.orienter),
      implementer: implementers.resolve(encoding.implementer),
    },
    augmentation: {
      synthesizer: synthesizers.resolve(augmentation.synthesizer),
    },
    prediction: {
      ...prediction,
      separator: separators.resolve(prediction.separator),
      segmenter: testSegmenters.resolve(prediction.segmenter),
      renderer: renderers.resolve(prediction.renderer),
    },
  };
}

/**
 * Builds a reporter, by default the terminal's. It is built on its own, ahead
 * of everything else, so that a failure while building the rest is shown.
 */
export function createReporter(
  selection: Selection = { use: "terminal", options: {} },
): Milestones {
  return reporters.create(selection, undefined);
}

/**
 * Builds a run from a configuration: every component the configuration
 * selects, each given the services it works with. This is the one place
 * where the parts of the solver are put together.
 */
export function createFlow(
  config: Config,
  root: string,
  milestones: Milestones,
): Flow {
  const { paths, learning, encoding, augmentation, prediction } = config;

  const runtime: NucleoidRuntime = runtimes.create(config.nucleoid, { root });
  const model: LanguageModel = models.create(config.model, { milestones });

  const services: StageServices = {
    assistant: new Assistant(
      model,
      new DatasetDirectory(
        resolve(root, paths.datasets),
        config.few_shot.scope === "puzzle" ? config.puzzle_id : undefined,
      ),
      resolve(root, paths.grammar),
    ),
    world: new World(runtime),
  };

  const encoder = new Encoder(
    orienters.create(encoding.orienter, services),
    implementers.create(encoding.implementer, services),
  );

  return new Flow(
    {
      puzzles: new PuzzleDirectory(resolve(root, paths.puzzles)),
      runtime,
      world: services.world,
      milestones,
      journal: new Journal(resolve(root, paths.logs)),
      inducer: inducers.create(learning.inducer, services),
      trainingSegmenter: trainingSegmenters.create(
        learning.segmenter,
        services,
      ),
      encoder,
      synthesizer: synthesizers.create(augmentation.synthesizer, {
        ...services,
        encoder,
      }),
      separator: separators.create(prediction.separator, services),
      testSegmenter: testSegmenters.create(prediction.segmenter, services),
      renderer: renderers.create(prediction.renderer, services),
    },
    { learning: learning.attempts, prediction: prediction.attempts },
  );
}
