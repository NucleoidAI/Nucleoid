import type {
  CurrentCall,
  Display,
  Execution,
  Finding,
  Grid,
  Outcome,
  Related,
  Remaining,
  Routine,
  Scope,
  Search,
  State,
  Step,
  Synthesis,
  Trace,
  TraceObject,
  Usage,
} from "./model.ts";
import {
  gridOf,
  isGrid,
  isRecord,
  isStrings,
  numberOf,
  textOf,
} from "./shapes.ts";

type Raw = Record<string, unknown>;

export interface Reading {
  trace: Trace;
  events: unknown[];
  calls: Raw[];
}

const statuses = ["running", "completed", "failed"] as const;
const textLimit = 8000;

function list(value: unknown): unknown[] {
  return Array.isArray(value) ? value : [];
}

function records(value: unknown): Raw[] {
  return list(value).filter(isRecord);
}

function strings(value: unknown): string[] {
  return list(value).filter((item: unknown) => typeof item === "string");
}

function numbers(value: unknown): number[] {
  return list(value).filter((item: unknown) => typeof item === "number");
}

function scopeOf(value: unknown): Scope | null {
  return value === "train" || value === "test" ? value : null;
}

function stateOf(value: unknown): State | null {
  return isRecord(value) ? value : null;
}

function shown(value: unknown): string {
  return typeof value === "string" ? value : (JSON.stringify(value) ?? "");
}

function clipped(value: unknown): string {
  return (textOf(value) ?? "").slice(0, textLimit);
}

function findingsOf(value: unknown): Finding[] {
  return records(value).flatMap((item: Raw): Finding[] =>
    typeof item.code === "string"
      ? [
          {
            code: item.code,
            path: list(item.path).filter(
              (part: unknown) =>
                typeof part === "string" || typeof part === "number",
            ),
            ...("expected" in item ? { expected: item.expected } : {}),
            ...("actual" in item ? { actual: item.actual } : {}),
          },
        ]
      : [],
  );
}

function objectsOf(value: unknown): TraceObject[] {
  return records(value).flatMap((item: Raw): TraceObject[] =>
    typeof item.instance_name === "string"
      ? [
          {
            name: item.instance_name,
            input: gridOf(item.input_instance_matrix),
            output: gridOf(item.output_instance_matrix),
            implementation: textOf(item.implementation),
            input_value: stateOf(item.input_value),
            output_value: stateOf(item.output_value),
          },
        ]
      : [],
  );
}

function executionsOf(value: unknown): Execution[] {
  return records(value).flatMap((item: Raw): Execution[] => {
    const scope: Scope | null = scopeOf(item.scope);
    return scope
      ? [
          {
            scope,
            pair: numberOf(item.pair),
            objects: records(item.objects),
            findings: findingsOf(item.findings),
            tries_left: isRecord(item.failed)
              ? numberOf(item.failed.tries_left)
              : null,
          },
        ]
      : [];
  });
}

function synthesisOf(value: unknown): Synthesis {
  const outcome: Raw = isRecord(value) ? value : {};
  const { kept } = outcome;
  return {
    validated: strings(outcome.validated),
    rejected: strings(outcome.rejected),
    undrawn: strings(outcome.undrawn),
    kept:
      isRecord(kept) && isGrid(kept.input_matrix) && isGrid(kept.output_matrix)
        ? { input: kept.input_matrix, output: kept.output_matrix }
        : null,
  };
}

function routineOf(value: unknown): Routine {
  const routine: Raw = isRecord(value) ? value : {};
  return {
    x: numberOf(routine.x) ?? 0,
    y: numberOf(routine.y) ?? 0,
    rotation: numberOf(routine.rotation) ?? 0,
  };
}

function variationOf(display: Raw): { pair: number; variation: number } | null {
  const pair: number | null = numberOf(display.pair);
  const variation: number | null = numberOf(display.variation);
  return pair === null || variation === null ? null : { pair, variation };
}

function drawingOf(
  display: Raw,
): { name: string; input: Grid; output: Grid; output_value: State } | null {
  const { instance_name, input_instance_matrix, output_instance_matrix } =
    display;
  return typeof instance_name === "string" &&
    isGrid(input_instance_matrix) &&
    isGrid(output_instance_matrix)
    ? {
        name: instance_name,
        input: input_instance_matrix,
        output: output_instance_matrix,
        output_value: stateOf(display.output_value) ?? {},
      }
    : null;
}

function known(display: Raw): Display | undefined {
  switch (display.kind) {
    case "puzzle_read":
      return { kind: "puzzle_read" };
    case "grammar_read":
      return { kind: "grammar_read" };
    case "status_read":
      return { kind: "status_read" };
    case "examples_listed": {
      const count: number | null = numberOf(display.count);
      return count === null ? undefined : { kind: "examples_listed", count };
    }
    case "example_read":
      return typeof display.id === "string"
        ? {
            kind: "example_read",
            id: display.id,
            view: textOf(display.view) ?? "full",
          }
        : undefined;
    case "components_separated": {
      const scope: Scope | null = scopeOf(display.scope);
      const { side, matrix } = display;
      return scope && (side === "input" || side === "output") && isGrid(matrix)
        ? {
            kind: "components_separated",
            scope,
            pair: numberOf(display.pair),
            side,
            matrix,
            components: list(display.components).filter(isGrid),
          }
        : undefined;
    }
    case "model_defined": {
      const revision: number | null = numberOf(display.revision);
      const { class_declaration, declarations } = display;
      return revision !== null &&
        typeof class_declaration === "string" &&
        isStrings(declarations)
        ? {
            kind: "model_defined",
            revision,
            class_declaration,
            declarations,
            output_canvas: shown(display.output_canvas),
          }
        : undefined;
    }
    case "training_instances_set": {
      const pair: number | null = numberOf(display.pair);
      const { input_matrix, output_matrix } = display;
      return pair !== null && isGrid(input_matrix) && isGrid(output_matrix)
        ? {
            kind: "training_instances_set",
            pair,
            input: input_matrix,
            output: output_matrix,
            objects: objectsOf(display.instances),
            findings: findingsOf(display.findings),
          }
        : undefined;
    }
    case "test_instances_set":
      return isGrid(display.input_matrix)
        ? {
            kind: "test_instances_set",
            input: display.input_matrix,
            objects: objectsOf(display.instances),
            findings: findingsOf(display.findings),
          }
        : undefined;
    case "executed": {
      const { kept } = display;
      const revision: number | null = isRecord(kept)
        ? numberOf(kept.revision)
        : null;
      const from: number | null = isRecord(kept) ? numberOf(kept.from) : null;
      return {
        kind: "executed",
        executions: executionsOf(display.executions),
        kept: revision === null || from === null ? null : { revision, from },
      };
    }
    case "copies_synthesized": {
      const place = variationOf(display);
      const { source_matrix, input_matrix } = display;
      return place && isGrid(source_matrix) && isGrid(input_matrix)
        ? {
            kind: "copies_synthesized",
            ...place,
            routine: routineOf(display.routine),
            source: source_matrix,
            input: input_matrix,
            copies: numberOf(display.copies) ?? 0,
          }
        : undefined;
    }
    case "copies_executed": {
      const place = variationOf(display);
      return place
        ? {
            kind: "copies_executed",
            ...place,
            objects: objectsOf(display.instances),
            states: records(display.objects),
            findings: findingsOf(display.findings),
            synthesis: synthesisOf(display.outcome),
            skipped: display.skipped === true,
          }
        : undefined;
    }
    case "copy_rendered": {
      const place = variationOf(display);
      const drawing = drawingOf(display);
      return place && drawing
        ? {
            kind: "copy_rendered",
            ...place,
            ...drawing,
            findings: findingsOf(display.findings),
            synthesis: synthesisOf(display.outcome),
            skipped: display.skipped === true,
          }
        : undefined;
    }
    case "output_rendered": {
      const drawing = drawingOf(display);
      return drawing
        ? {
            kind: "output_rendered",
            ...drawing,
            findings: findingsOf(display.findings),
          }
        : undefined;
    }
    case "submitted":
      return {
        kind: "submitted",
        objects: objectsOf(display.instances),
        overridden: display.overridden === true,
        findings: findingsOf(display.findings),
      };
    default:
      return undefined;
  }
}

function displayOf(value: unknown): Display {
  const display: Raw = isRecord(value) ? value : {};
  return (
    known(display) ?? { kind: "other", name: textOf(display.kind) ?? "unknown" }
  );
}

function callOf(calls: readonly Raw[], number: number): Raw | undefined {
  const placed: Raw | undefined = calls[number - 1];
  return placed?.number === number
    ? placed
    : calls.find((call: Raw) => call.number === number);
}

export function stepOf(
  event: unknown,
  index: number,
  calls: readonly Raw[],
): Step | undefined {
  if (!isRecord(event)) {
    return undefined;
  }
  const mark = { index, at: textOf(event.at) ?? "" };
  switch (event.type) {
    case "turn": {
      const turn: number | null = numberOf(event.turn_number);
      return turn === null ? undefined : { ...mark, kind: "turn", turn };
    }
    case "remark":
      return { ...mark, kind: "remark", text: clipped(event.text) };
    case "reasoning":
      return {
        ...mark,
        kind: "reasoning",
        step: numberOf(event.step) ?? 1,
        text: clipped(event.text),
      };
    case "retrying":
      return {
        ...mark,
        kind: "retrying",
        attempt: numberOf(event.attempt) ?? 1,
        error: clipped(event.error),
      };
    case "tool_failed":
      return {
        ...mark,
        kind: "tool_failed",
        tool: textOf(event.tool) ?? "tool",
        error: clipped(event.error),
      };
    case "unfinished":
      return {
        ...mark,
        kind: "unfinished",
        turn: numberOf(event.turn_number) ?? 0,
        stuck: event.stuck === true,
      };
    case "fault":
      return {
        ...mark,
        kind: "fault",
        error: isRecord(event.exception)
          ? clipped(event.exception.message)
          : "",
      };
    case "accepted":
    case "refused": {
      const number: number | null = numberOf(event.number);
      if (number === null) {
        return undefined;
      }
      const call: Raw | undefined = callOf(calls, number);
      const tool: string = textOf(event.tool) ?? "tool";
      const duration: number | null = numberOf(call?.duration);
      if (event.type === "accepted") {
        return {
          ...mark,
          kind: "call",
          number,
          tool,
          duration,
          display: displayOf(event.display),
        };
      }
      const result: Raw = isRecord(call?.result) ? call.result : {};
      const given: Raw = isRecord(call?.arguments) ? call.arguments : {};
      return {
        ...mark,
        kind: "refused",
        number,
        tool,
        scope: scopeOf(given.scope),
        pair: numberOf(given.pair),
        duration,
        error: textOf(result.error) ?? "refused",
        issues: findingsOf(result.issues),
        diagnostic: textOf(result.diagnostic),
      };
    }
    default:
      return undefined;
  }
}

function usageOf(value: unknown): Usage | null {
  if (!isRecord(value)) {
    return null;
  }
  return {
    input: numberOf(value.input) ?? 0,
    output: numberOf(value.output) ?? 0,
    reasoning: numberOf(value.reasoning) ?? 0,
    cached: numberOf(value.cache_read) ?? 0,
    cost: numberOf(value.cost) ?? 0,
  };
}

function relatedOf(value: unknown): Related[] | null {
  if (!Array.isArray(value)) {
    return null;
  }
  return records(value).flatMap((item: Raw): Related[] => {
    const relevance: number | null = numberOf(item.relevance);
    return typeof item.id === "string" && relevance !== null
      ? [
          {
            id: item.id,
            closest: numberOf(item.closest),
            relevance,
            changes: Object.fromEntries(
              Object.entries(isRecord(item.changes) ? item.changes : {}).filter(
                (entry: [string, unknown]): entry is [string, number] =>
                  typeof entry[1] === "number",
              ),
            ),
          },
        ]
      : [];
  });
}

function searchOf(value: unknown): Search | null {
  if (!isRecord(value) || typeof value.model !== "string") {
    return null;
  }
  const usage: Raw = isRecord(value.usage) ? value.usage : {};
  return {
    model: value.model,
    examples: list(value.examples).length,
    related: relatedOf(value.related),
    requests: numberOf(usage.requests),
    input: numberOf(usage.input),
    cost: numberOf(usage.cost),
    error: textOf(value.error),
  };
}

function currentOf(value: unknown): CurrentCall | null {
  if (!isRecord(value)) {
    return null;
  }
  const number: number | null = numberOf(value.number);
  if (number === null || typeof value.tool !== "string") {
    return null;
  }
  const given: Raw = isRecord(value.arguments) ? value.arguments : {};
  return {
    number,
    tool: value.tool,
    scope: scopeOf(given.scope),
    pair: numberOf(given.pair),
    variation: numberOf(given.variation),
    name: textOf(given.instance_name) ?? textOf(given.id),
  };
}

function remainingOf(
  calls: readonly Raw[],
  events: readonly unknown[],
): Remaining[] | null {
  let before = 0;
  let highest = 0;
  for (const event of events) {
    if (!isRecord(event)) {
      continue;
    }
    if (event.type === "accepted" || event.type === "refused") {
      highest = Math.max(highest, numberOf(event.number) ?? 0);
    } else if (event.type === "unfinished" && event.stuck === true) {
      before = highest;
    }
  }
  for (const call of calls.toReversed()) {
    if ((numberOf(call.number) ?? 0) <= before) {
      break;
    }
    const { result } = call;
    if (isRecord(result) && result.frozen === true) {
      return [];
    }
    if (isRecord(result) && Array.isArray(result.remaining)) {
      return records(result.remaining).flatMap((item: Raw): Remaining[] =>
        typeof item.operation === "string"
          ? [
              {
                operation: item.operation,
                scope: scopeOf(item.scope),
                pair: numberOf(item.pair),
                variation: numberOf(item.variation),
                pairs: numbers(item.pairs),
                instances: strings(item.instances),
                optional: item.optional === true,
              },
            ]
          : [],
      );
    }
  }
  return null;
}

function outcomeOf(value: unknown): Outcome | null {
  if (!isRecord(value)) {
    return null;
  }
  const difference: number | null = numberOf(value.difference);
  const { test_output_matrix, result_matrix } = value;
  return difference !== null &&
    isGrid(test_output_matrix) &&
    isGrid(result_matrix)
    ? {
        difference,
        expected: test_output_matrix,
        result: result_matrix,
        overridden: value.overridden === true,
        checks: findingsOf(value.checks),
      }
    : null;
}

export function readingOf(source: string): Reading | undefined {
  let data: unknown;
  try {
    data = JSON.parse(source);
  } catch {
    return undefined;
  }
  if (!isRecord(data)) {
    return undefined;
  }
  const status = statuses.find((name: string) => name === data.status);
  const started_at: string | null = textOf(data.started_at);
  const updated_at: string | null = textOf(data.updated_at);
  if (status === undefined || started_at === null || updated_at === null) {
    return undefined;
  }
  const agent: Raw = isRecord(data.agent) ? data.agent : {};
  const calls: Raw[] = records(data.calls);
  const events: unknown[] = list(data.events);
  return {
    trace: {
      status,
      started_at,
      updated_at,
      conductor: textOf(agent.conductor),
      agent: textOf(agent.agent),
      model: textOf(agent.model),
      reasoning: agent.reasoning === true,
      turns: numberOf(agent.turns) ?? 0,
      usage: usageOf(agent.usage),
      calls: calls.length,
      current: status === "running" ? currentOf(data.current_call) : null,
      remaining: remainingOf(calls, events),
      train: records(data.train).flatMap(({ input_matrix, output_matrix }) =>
        isGrid(input_matrix) && isGrid(output_matrix)
          ? [{ input: input_matrix, output: output_matrix }]
          : [],
      ),
      test_input: gridOf(data.test_input_matrix),
      search: searchOf(data.search),
      outcome: outcomeOf(data.outcome),
      error: status === "failed" ? textOf(data.error) : null,
    },
    events,
    calls,
  };
}
