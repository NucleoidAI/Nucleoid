import type {
  Display,
  Execution,
  Finding,
  Outcome,
  Remaining,
  Routine,
  Scope,
  Search,
  Step,
  Synthesis,
  Trace,
} from "../src/model.ts";
import type { IconName } from "./icons.ts";
import { plural } from "./parts.ts";

export type StageName = "search" | "study" | "learn" | "predict" | "compare";
export type Tone = "plain" | "good" | "bad" | "warn" | "quiet";

export interface Stage {
  name: StageName;
  title: string;
  icon: IconName;
  hint: string;
}

export type Source =
  | { type: "step"; step: Step }
  | { type: "search"; search: Search }
  | {
      type: "outcome";
      outcome: Outcome | null;
      error: string | null;
      stopped: boolean;
    };

export interface Item {
  key: string;
  at: string;
  shape: "event" | "note" | "divider";
  icon: IconName;
  title: string;
  sub: string;
  tone: Tone;
  stage: StageName | null;
  number: number | null;
  duration: number | null;
  focus: boolean;
  source: Source;
}

interface Told {
  icon: IconName;
  title: string;
  sub: string;
  tone: Tone;
  stage: StageName | null;
  focus?: boolean;
}

export const stages: readonly Stage[] = [
  {
    name: "search",
    title: "Search",
    icon: "search",
    hint: "Find the solved puzzles most like this one",
  },
  {
    name: "study",
    title: "Study",
    icon: "study",
    hint: "Read the puzzle, the examples and the grammar",
  },
  {
    name: "learn",
    title: "Learn",
    icon: "learn",
    hint: "Generalize the world model and figure out the training objects",
  },
  {
    name: "predict",
    title: "Predict",
    icon: "predict",
    hint: "Apply the world model to the test input",
  },
  {
    name: "compare",
    title: "Compare",
    icon: "compare",
    hint: "Expected and predicted canvases",
  },
];

const percent = 100;

export function firstLine(text: string): string {
  return text.split("\n", 1)[0].trim();
}

export function spaced(code: string): string {
  return code.replaceAll("_", " ");
}

export function placeOf(scope: Scope, pair: number | null): string {
  return scope === "train" && pair !== null ? `Train ${pair}` : "Test";
}

export function routineText({ x, y, rotation }: Routine): string {
  const moves: string[] = [
    ...(x === 0 ? [] : [`${Math.abs(x)} ${x > 0 ? "right" : "left"}`]),
    ...(y === 0 ? [] : [`${Math.abs(y)} ${y > 0 ? "down" : "up"}`]),
  ];
  const told: string[] = [
    ...(moves.length > 0 ? [`moved ${moves.join(" and ")}`] : []),
    ...(rotation % 360 === 0 ? [] : [`turned ${rotation}°`]),
  ];
  return told.length > 0 ? told.join(", ") : "unchanged";
}

export function synthesizedTitle(pair: number, variation: number): string {
  const title = `Synthesized · Train ${pair}`;
  return variation === 1 ? title : `${title} · Variation ${variation}`;
}

export function shareText(share: number): string {
  return `${Math.round(share * percent)}%`;
}

function issues(findings: readonly Finding[]): string {
  return plural(findings.length, "issue", "issues");
}

function counted(count: number, findings: readonly Finding[]): string {
  const objects: string = plural(count, "object", "objects");
  return findings.length > 0 ? `${objects} · ${issues(findings)}` : objects;
}

function executed(executions: readonly Execution[]): Told {
  const findings: Finding[] = executions.flatMap((one) => one.findings);
  const failed: Execution | undefined = executions.find(
    (one) => one.tries_left !== null,
  );
  const places: string = executions
    .map(({ scope, pair }) => placeOf(scope, pair))
    .join(", ");
  const count: number = executions.reduce(
    (sum: number, { objects }) => sum + objects.length,
    0,
  );
  return {
    icon: "play",
    title: `${places === "" ? "Execution" : places} · Output states`,
    sub:
      failed?.tries_left === 0
        ? `${issues(findings)} · needs a different declaration`
        : counted(count, findings),
    tone: findings.length > 0 || failed ? "bad" : "good",
    stage: executions.some(({ scope }) => scope === "test")
      ? "predict"
      : "learn",
  };
}

function drawn(name: string, synthesis: Synthesis, skipped: boolean): Told {
  const total: number = synthesis.validated.length + synthesis.rejected.length;
  const done: boolean = synthesis.undrawn.length === 0;
  const rejected: boolean = synthesis.rejected.includes(name);
  const verdict: string = !done
    ? ""
    : synthesis.kept
      ? ` · ${synthesis.validated.length} of ${total} validated`
      : ` · kept no copy${skipped ? ", skipped" : ""}`;
  return {
    icon: "draw",
    title: "Rendering the output object",
    sub: `${name}${rejected ? " · rejected" : ""}${verdict}`,
    tone: rejected
      ? "bad"
      : done
        ? synthesis.kept
          ? "good"
          : "warn"
        : "plain",
    stage: "learn",
  };
}

function told(display: Display, tool: string): Told {
  switch (display.kind) {
    case "puzzle_read":
      return {
        icon: "objects",
        title: "Reading the puzzle",
        sub: "",
        tone: "plain",
        stage: "study",
      };
    case "examples_listed":
      return {
        icon: "list",
        title: "Listing the examples",
        sub: plural(display.count, "example", "examples"),
        tone: "plain",
        stage: "study",
        focus: false,
      };
    case "example_read":
      return {
        icon: "study",
        title:
          display.view === "world_model"
            ? `Reading the world model of example ${display.id}`
            : `Reading example ${display.id}`,
        sub: "",
        tone: "plain",
        stage: "study",
        focus: false,
      };
    case "grammar_read":
      return {
        icon: "grammar",
        title: "Reading the grammar",
        sub: "",
        tone: "plain",
        stage: "study",
        focus: false,
      };
    case "status_read":
      return {
        icon: "info",
        title: "Reading the status",
        sub: "",
        tone: "quiet",
        stage: null,
        focus: false,
      };
    case "components_separated":
      return {
        icon: "layers",
        title: `Separating ${
          display.scope === "train"
            ? `Train ${display.pair ?? ""} ${display.side}`
            : "Test input"
        }`,
        sub: plural(display.components.length, "component", "components"),
        tone: "plain",
        stage: display.scope === "test" ? "predict" : "learn",
      };
    case "model_defined":
      return {
        icon: "code",
        title: `World model · Revision ${display.revision}`,
        sub: `Output canvas ${display.output_canvas}`,
        tone: "plain",
        stage: "learn",
      };
    case "training_instances_set":
      return {
        icon: "objects",
        title: `Figuring out Train ${display.pair}`,
        sub: counted(display.objects.length, display.findings),
        tone: display.findings.length > 0 ? "bad" : "plain",
        stage: "learn",
      };
    case "test_instances_set":
      return {
        icon: "objects",
        title: "Figuring out the test input",
        sub: counted(display.objects.length, display.findings),
        tone: display.findings.length > 0 ? "bad" : "plain",
        stage: "predict",
      };
    case "executed":
      return executed(display.executions);
    case "copies_synthesized":
      return {
        icon: "copy",
        title: `Synthesizing Train ${display.pair}`,
        sub: `${plural(display.copies, "copy", "copies")} · ${routineText(display.routine)}`,
        tone: "plain",
        stage: "learn",
      };
    case "copies_executed":
      return {
        icon: "play",
        title: `Figuring out ${synthesizedTitle(display.pair, display.variation)}`,
        sub:
          display.findings.length > 0
            ? `${plural(display.objects.length, "copy", "copies")} · ${issues(display.findings)}`
            : plural(display.objects.length, "copy", "copies"),
        tone: display.findings.length > 0 ? "bad" : "plain",
        stage: "learn",
      };
    case "copy_rendered":
      return drawn(display.name, display.synthesis, display.skipped);
    case "output_rendered":
      return {
        icon: "draw",
        title: "Rendering the output object",
        sub:
          display.findings.length > 0
            ? `${display.name} · ${issues(display.findings)}`
            : display.name,
        tone: display.findings.length > 0 ? "bad" : "plain",
        stage: "predict",
      };
    case "submitted":
      return {
        icon: "flag",
        title: `Composing ${plural(display.objects.length, "output object", "output objects")}`,
        sub: display.overridden ? "Submitted although checks were open" : "",
        tone: display.overridden ? "warn" : "good",
        stage: "predict",
      };
    case "other":
      return {
        icon: "info",
        title: `Tool ${tool}`,
        sub: spaced(display.name),
        tone: "plain",
        stage: null,
      };
  }
}

export function itemOf(step: Step): Item {
  const base = {
    key: `step-${step.index}`,
    at: step.at,
    number: null,
    duration: null,
    source: { type: "step", step },
  } as const;
  switch (step.kind) {
    case "turn":
      return {
        ...base,
        shape: "divider",
        icon: "again",
        title: `Turn ${step.turn}`,
        sub: "",
        tone: "quiet",
        stage: null,
        focus: false,
      };
    case "remark":
      return {
        ...base,
        shape: "note",
        icon: "remark",
        title: step.text,
        sub: "",
        tone: "quiet",
        stage: null,
        focus: false,
      };
    case "reasoning":
      return {
        ...base,
        shape: "note",
        icon: "remark",
        title: step.text,
        sub: `Reasoning · step ${step.step}`,
        tone: "quiet",
        stage: null,
        focus: false,
      };
    case "retrying":
      return {
        ...base,
        shape: "event",
        icon: "again",
        title: `Retrying · attempt ${step.attempt}`,
        sub: firstLine(step.error),
        tone: "warn",
        stage: null,
        focus: false,
      };
    case "tool_failed":
      return {
        ...base,
        shape: "event",
        icon: "alert",
        title: `Tool ${step.tool} failed`,
        sub: firstLine(step.error),
        tone: "bad",
        stage: null,
        focus: true,
      };
    case "unfinished":
      return {
        ...base,
        shape: "event",
        icon: "again",
        title: step.stuck
          ? `Turn ${step.turn} went round in circles`
          : `Turn ${step.turn} ended without a prediction`,
        sub: step.stuck ? "Starting over" : "Continuing",
        tone: "warn",
        stage: null,
        focus: false,
      };
    case "fault":
      return {
        ...base,
        shape: "event",
        icon: "alert",
        title: "Nucleoid fault",
        sub: firstLine(step.error),
        tone: "bad",
        stage: null,
        focus: true,
      };
    case "refused":
      return {
        ...base,
        shape: "event",
        icon: "cross",
        title: `Refused ${step.tool}`,
        sub:
          step.scope === null
            ? spaced(step.error)
            : `${placeOf(step.scope, step.pair)} · ${spaced(step.error)}`,
        tone: "bad",
        stage: null,
        number: step.number,
        duration: step.duration,
        focus: true,
      };
    case "call":
      return {
        ...base,
        shape: "event",
        focus: true,
        ...told(step.display, step.tool),
        number: step.number,
        duration: step.duration,
      };
  }
}

export function searchItem(search: Search, at: string): Item {
  const base = {
    key: "search",
    at,
    shape: "event",
    icon: "search",
    stage: "search",
    number: null,
    duration: null,
    focus: true,
    source: { type: "search", search },
  } as const;
  if (search.error !== null) {
    return {
      ...base,
      title: "Search failed",
      sub: `${firstLine(search.error)} · continuing without it`,
      tone: "warn",
    };
  }
  if (search.related === null) {
    return {
      ...base,
      title: `Searching ${plural(search.examples, "dataset", "datasets")}`,
      sub: search.model,
      tone: "plain",
    };
  }
  const [closest] = search.related;
  return {
    ...base,
    title: "Related datasets",
    sub:
      closest === undefined
        ? "None found"
        : `${search.related.length} found · ${closest.id} ${shareText(closest.relevance)}`,
    tone: "plain",
  };
}

export function outcomeItem(
  outcome: Outcome | null,
  error: string | null,
  stopped: boolean,
  at: string,
): Item {
  const base = {
    key: "outcome",
    at,
    shape: "event",
    stage: "compare",
    number: null,
    duration: null,
    focus: true,
    source: { type: "outcome", outcome, error, stopped },
  } as const;
  if (outcome) {
    return outcome.difference === 0
      ? {
          ...base,
          icon: "check",
          title: "Exact match",
          sub: "The prediction equals the expected output",
          tone: "good",
        }
      : {
          ...base,
          icon: "compare",
          title: `${plural(outcome.difference, "cell differs", "cells differ")}`,
          sub: "The prediction is not the expected output",
          tone: "bad",
        };
  }
  return stopped
    ? {
        ...base,
        icon: "stop",
        title: "Run stopped",
        sub: "No prediction was submitted",
        tone: "warn",
      }
    : {
        ...base,
        icon: "alert",
        title: "Run failed",
        sub: firstLine(error ?? "The run ended without a result"),
        tone: "bad",
      };
}

export function workingText(trace: Trace): string {
  const { current, search } = trace;
  if (!current) {
    return search?.related === null && search.error === null
      ? `Searching ${plural(search.examples, "dataset", "datasets")}`
      : "The agent is thinking";
  }
  const place: string =
    current.scope === null
      ? ""
      : current.scope === "test"
        ? "the test input"
        : `Train ${current.pair ?? ""}`.trim();
  switch (current.tool) {
    case "puzzle":
      return "Reading the puzzle";
    case "examples":
      return current.name === null
        ? "Listing the examples"
        : `Reading example ${current.name}`;
    case "grammar":
      return "Reading the grammar";
    case "status":
      return "Reading the status";
    case "components":
      return `Separating ${place === "" ? "a grid" : place}`;
    case "define":
      return "Defining the world model";
    case "instances":
      return `Figuring out ${place === "" ? "the objects" : place}`;
    case "execute":
      return "Executing the world model";
    case "synthesize":
      return `Synthesizing ${current.pair === null ? "copies" : `Train ${current.pair}`}`;
    case "render":
      return `Rendering ${current.name ?? "an output object"}`;
    case "submit":
      return "Composing the output";
    default:
      return `Calling ${current.tool}`;
  }
}

function pairsText(pairs: readonly number[], pair: number | null): string {
  const all: number[] =
    pairs.length > 0 ? [...pairs] : pair === null ? [] : [pair];
  return all.length === 0 ? "" : ` · Train ${all.join(", ")}`;
}

export function remainingText(item: Remaining): string {
  const where: string =
    item.scope === "test" ? " · Test" : pairsText(item.pairs, item.pair);
  switch (item.operation) {
    case "define":
      return "World model";
    case "instances":
      return `Objects${where}`;
    case "execute":
      return `Execute${where}`;
    case "synthesize":
      return `Synthesize${where}`;
    case "render":
      return item.pair === null
        ? `Render · ${plural(item.instances.length, "object", "objects")}`
        : `Render copies · Train ${item.pair}`;
    case "submit":
      return "Submit";
    default:
      return spaced(item.operation);
  }
}
