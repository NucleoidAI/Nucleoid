import * as z from "zod";
import * as Matrix from "./lib/Matrix.ts";
import * as augmentation from "./augmentation.ts";
import type {
  Display,
  Drawn,
  Fault,
  Issue,
  Scope,
  Snapshot,
} from "./events.ts";
import * as nucleoid from "./nucleoid.ts";
import {
  messageOf,
  type Draft,
  type Grid,
  type Pair,
  type Problem,
  type Rules,
  type Solution,
  type State,
} from "./types.ts";

const maxCanvasSide = 1_000;
const cellLimit = 8;

interface Entry extends Draft {
  implementation?: string;
  input_value?: State;
  output_value?: State;
  validated?: boolean;
}

interface Trained extends Entry {
  output_instance_matrix: Grid;
}

interface Synthesis {
  copies: Entry[];
  executed: boolean;
  pair?: Pair;
}

interface TrainingPair {
  readonly input_matrix: Grid;
  readonly output_matrix: Grid;
  objects?: Trained[];
  synthesis?: Synthesis;
}

interface Group {
  readonly input_matrix: Grid;
  objects?: Entry[];
}

interface TestInput {
  readonly input_matrix: Grid;
  groups?: Group[];
  rejections: number;
  prediction?: Grid;
}

type Located =
  | { role: "train"; number: number; pair: TrainingPair; entry: Trained }
  | { role: "copy"; number: number; synthesis: Synthesis; entry: Entry }
  | { role: "test"; number: number; test: TestInput; entry: Entry };

export interface Carried {
  result: Record<string, unknown>;
  display: Display[];
  checks?: Issue[];
  scope: Scope;
  failed?: Fault;
  cause?: unknown;
}

export class Refusal extends Error {
  constructor(
    readonly fault: Fault,
    readonly scope?: Scope,
  ) {
    super(fault.error);
  }
}

class PlacementError extends Error {}

function refuse(
  code: string,
  path: Issue["path"],
  scope?: Scope,
  expected?: unknown,
): Refusal {
  return new Refusal(
    { error: code, issues: [{ code, path, expected }] },
    scope,
  );
}

function recoverable(error: unknown): boolean {
  return (
    error instanceof nucleoid.NucleoidError ||
    error instanceof nucleoid.StateError ||
    error instanceof PlacementError ||
    error instanceof z.ZodError
  );
}

function faultOf(error: unknown, path: Issue["path"]): Fault {
  if (error instanceof nucleoid.NucleoidError) {
    const { diagnostic } = error;
    return {
      error: "nucleoid_error",
      issues: [{ code: "nucleoid_error", path }],
      diagnostic,
    };
  }
  if (error instanceof nucleoid.StateError) {
    const { code, expected } = error;
    return { error: code, issues: [{ code, path, expected }] };
  }
  if (error instanceof PlacementError) {
    const code = error.message;
    return { error: code, issues: [{ code, path }] };
  }
  if (error instanceof z.ZodError) {
    return {
      error: "invalid_state",
      issues: error.issues.map((issue) => ({
        code: issue.code === "custom" ? issue.message : issue.code,
        path: [...path, ...issue.path.map(String)],
        expected: "expected" in issue ? issue.expected : undefined,
      })),
    };
  }
  const code = "execution_failed";
  return { error: code, issues: [{ code, path }] };
}

function wordingOf(failed: Fault, cause: unknown): string {
  if (failed.diagnostic !== undefined) return failed.diagnostic;
  return recoverable(cause) || cause === undefined
    ? failed.error
    : messageOf(cause);
}

function sized(matrix: Grid, canvas: Grid, path: Issue["path"]): Issue[] {
  const width = canvas[0].length;
  const height = canvas.length;
  return matrix.length === height && (matrix[0]?.length ?? 0) === width
    ? []
    : [{ code: "size_mismatch", path, expected: { width, height } }];
}

function foreign(
  instances: readonly { input_instance_matrix: Grid }[],
  grid: Grid,
): Issue[] {
  return instances.flatMap(({ input_instance_matrix }, index) =>
    input_instance_matrix
      .flatMap((row, y) =>
        row.map((actual, x) => ({
          code: "cell_mismatch",
          path: ["instances", index, "input_instance_matrix", y, x],
          expected: grid[y][x],
          actual,
        })),
      )
      .filter(({ expected, actual }) => actual !== 0 && actual !== expected)
      .slice(0, cellLimit),
  );
}

function uncovered(
  grid: Grid,
  objects: readonly Entry[],
  path: Issue["path"],
): Issue[] {
  const cells = grid.flatMap((row, y) =>
    row.flatMap((cell, x) =>
      cell === 0 ||
      objects.some((entry) => entry.input_instance_matrix[y][x] !== 0)
        ? []
        : [[x, y]],
    ),
  );
  const actual = { count: cells.length, cells: cells.slice(0, cellLimit) };
  return cells.length > 0
    ? [{ code: "uncovered_cells", path, expected: 0, actual }]
    : [];
}

function replayed(
  { input_matrix, objects = [] }: TrainingPair,
  number: number,
): Issue[] {
  const path = ["train", number];
  return [
    ...uncovered(input_matrix, objects, [...path, "input_matrix"]),
    ...objects.flatMap(
      ({ instance_name, output_instance_matrix, output_value }) => {
        if (!output_value) return [];
        return augmentation
          .disagreements(output_instance_matrix, output_value)
          .map(({ property, measured }) => ({
            code: "state_mismatch",
            path: [...path, instance_name, "output_value", property],
            expected: measured,
            actual: output_value[property],
          }));
      },
    ),
  ];
}

function misdrawn(
  { instance_name, output_instance_matrix, output_value }: Drawn,
  number: number,
): Issue[] {
  return augmentation
    .disagreements(output_instance_matrix, output_value)
    .map(({ property, measured }) => ({
      code: "drawing_mismatch",
      path: ["test", number, instance_name, "output_measurement", property],
      expected: output_value[property],
      actual: measured,
    }));
}

function described({ instance_name, input_instance_matrix }: Draft) {
  const input_crop_matrix: Grid = Matrix.crop(input_instance_matrix);
  const input_silhouette_matrix: (string | number)[][] =
    Matrix.silhouette(input_crop_matrix);
  return {
    instance_name,
    input_measurement: augmentation.measure(input_instance_matrix),
    input_crop_matrix,
    input_silhouette_matrix,
  };
}

function place(drawing: Grid, canvas: Grid, { x, y }: State): Grid {
  const crop: Grid = Matrix.crop(drawing);
  if (x < 0 || y < 0) throw new PlacementError("negative_output_position");
  const rows = Math.max(canvas.length, y + crop.length);
  const columns = Math.max(canvas[0].length, x + (crop[0]?.length ?? 0));
  if (Math.max(rows, columns) > maxCanvasSide) {
    throw new PlacementError("output_canvas_too_large");
  }
  return Matrix.pad(crop, canvas.length, canvas[0].length, x, y);
}

function attach(objects: readonly Entry[], states: readonly State[]): void {
  const byName = new Map(states.map((state) => [state.id, state]));
  for (const entry of objects) {
    entry.output_value = byName.get(entry.instance_name);
  }
}

function unexecuted(objects: readonly Entry[]): void {
  for (const entry of objects) {
    delete entry.output_value;
  }
}

function unconstructed(objects: readonly Entry[]): void {
  for (const entry of objects) {
    delete entry.implementation;
    delete entry.input_value;
    delete entry.output_value;
  }
}

function drawn(entry: Entry): entry is Entry & Drawn {
  return Boolean(entry.output_value && entry.output_instance_matrix);
}

function namesOf(entries: readonly Entry[]): string[] {
  return entries.map((entry) => entry.instance_name);
}

function statesOf(entries: readonly Entry[]) {
  return entries.map(({ instance_name, output_value }) => ({
    instance_name,
    output_value,
  }));
}

export class Steps {
  private rules?: Rules;
  private index = 0;
  private training_rejections = 0;
  private readonly pairs: TrainingPair[];
  private readonly tests: TestInput[];
  private readonly synthesized: Pair[] = [];
  private readonly dropped = new Set<string>();

  constructor(problem: Problem) {
    this.pairs = problem.train.map(({ input, output }) => ({
      input_matrix: input,
      output_matrix: output,
    }));
    this.tests = problem.test.map(({ input }) => ({
      input_matrix: input,
      rejections: 0,
    }));
  }

  private name(): string {
    return `o${String(this.index++).padStart(12, "0")}`;
  }

  private pair(number: number, scope: Scope): TrainingPair {
    const pair: TrainingPair | undefined = this.pairs[number - 1];
    if (!pair) {
      const expected = { minimum: 1, maximum: this.pairs.length };
      throw refuse("unknown_pair", ["pair"], scope, expected);
    }
    return pair;
  }

  private test(number: number, scope: Scope): TestInput {
    const test: TestInput | undefined = this.tests[number - 1];
    if (!test) {
      const expected = { minimum: 1, maximum: this.tests.length };
      throw refuse("unknown_test", ["test"], scope, expected);
    }
    return test;
  }

  private model(scope: Scope): Rules {
    if (!this.rules) {
      const expected = { skill: "learning-induce" };
      throw refuse("missing_world_model", [], scope, expected);
    }
    return this.rules;
  }

  private objects(test: TestInput): Entry[] {
    return (test.groups ?? []).flatMap((group) => group.objects ?? []);
  }

  private locate(name: string): Located {
    const named = (entry: Entry) => entry.instance_name === name;
    for (const [index, pair] of this.pairs.entries()) {
      const number = index + 1;
      const { synthesis } = pair;
      const object = pair.objects?.find(named);
      if (object) return { role: "train", number, pair, entry: object };
      const copy = synthesis?.copies.find(named);
      if (synthesis && copy) {
        return { role: "copy", number, synthesis, entry: copy };
      }
    }
    for (const [index, test] of this.tests.entries()) {
      const entry = this.objects(test).find(named);
      if (entry) return { role: "test", number: index + 1, test, entry };
    }
    throw refuse(
      this.dropped.has(name) ? "dropped_instance" : "unknown_instance",
      ["instance_name"],
    );
  }

  private segmented(test: TestInput, number: number, scope: Scope): Entry[] {
    if (!test.groups) {
      const expected = { skill: "prediction-separate", tests: [number] };
      throw refuse("missing_groups", ["test"], scope, expected);
    }
    const groups = test.groups.flatMap((group, index) =>
      group.objects ? [] : [{ test: number, group: index + 1 }],
    );
    if (groups.length > 0) {
      const expected = { skill: "prediction-segment", groups };
      throw refuse("missing_objects", ["test"], scope, expected);
    }
    return this.objects(test);
  }

  private encoded(objects: readonly Entry[], scope: Scope) {
    const encoded = objects.flatMap(({ instance_name, implementation }) =>
      implementation === undefined ? [] : [{ instance_name, implementation }],
    );
    if (encoded.length < objects.length) {
      const instances = namesOf(
        objects.filter((entry) => entry.implementation === undefined),
      );
      const expected = { skill: "object-implementation", instances };
      throw refuse("missing_implementation", [], scope, expected);
    }
    return encoded;
  }

  private abandon(pair: TrainingPair): void {
    const { synthesis } = pair;
    if (!synthesis) return;
    for (const name of namesOf(synthesis.copies)) {
      this.dropped.add(name);
    }
    if (synthesis.pair) {
      this.synthesized.splice(this.synthesized.indexOf(synthesis.pair), 1);
    }
    pair.synthesis = { copies: [], executed: synthesis.executed };
  }

  private undrawn(test: TestInput): void {
    for (const entry of this.objects(test)) {
      delete entry.output_instance_matrix;
    }
    test.prediction = undefined;
  }

  private settle(synthesis: Synthesis) {
    const { copies } = synthesis;
    if (
      !this.rules ||
      synthesis.pair ||
      copies.length === 0 ||
      !copies.every((copy) => copy.validated) ||
      !copies.every(drawn)
    ) {
      return { result: {}, display: [] };
    }
    synthesis.pair = augmentation.compose(copies, this.rules);
    this.synthesized.push(synthesis.pair);
    const { input_matrix, output_matrix } = synthesis.pair;
    const number = this.synthesized.length;
    const display: Display[] = [
      {
        kind: "synthesized_pair",
        pair_number: number,
        input_matrix,
        output_matrix,
      },
    ];
    const result = { synthesized: { number, input_matrix, output_matrix } };
    return { result, display };
  }

  private unmade(
    entry: Entry,
    rendered: boolean,
    failed: Fault,
    cause: unknown,
  ): Display {
    return {
      kind: "copy",
      outcome: "failed",
      rendered,
      pair_number: this.synthesized.length + 1,
      instance_name: entry.instance_name,
      input_instance_matrix: entry.input_instance_matrix,
      output_value: entry.output_value,
      error: wordingOf(failed, cause),
    };
  }

  private drop(
    synthesis: Synthesis,
    entry: Entry,
    failed: Fault,
    scope: Scope,
    shown: Display,
    cause?: unknown,
  ): Carried {
    const { instance_name } = entry;
    this.dropped.add(instance_name);
    synthesis.copies = synthesis.copies.filter((copy) => copy !== entry);
    const composed = this.settle(synthesis);
    return {
      result: {
        dropped: { instances: [instance_name], ...failed },
        ...composed.result,
      },
      display: [shown, ...composed.display],
      scope,
      failed,
      cause,
    };
  }

  private forsake(
    synthesis: Synthesis,
    failed: Fault,
    scope: Scope,
    cause: unknown,
    display: Display[] = [],
  ): Carried {
    const instances = namesOf(synthesis.copies);
    for (const name of instances) {
      this.dropped.add(name);
    }
    synthesis.copies = [];
    const error = wordingOf(failed, cause);
    const pair_number = scope.pair_number ?? 0;
    return {
      result: { dropped: { instances, ...failed } },
      display: [...display, { kind: "synthesis_failed", pair_number, error }],
      scope,
      failed,
      cause,
    };
  }

  reject(scope: Scope | undefined): void {
    if (scope?.stage === "learning") this.training_rejections += 1;
    if (scope?.stage !== "prediction" || scope.test_number === undefined) {
      return;
    }
    const test: TestInput | undefined = this.tests[scope.test_number - 1];
    if (test) test.rejections += 1;
  }

  async induce(rules: Rules): Promise<Carried> {
    const scope: Scope = { stage: "learning" };
    try {
      await nucleoid.execute(this.pairs[0].input_matrix, rules, []);
    } catch (error) {
      if (!recoverable(error)) throw error;
      throw new Refusal(faultOf(error, []), scope);
    }
    this.rules = rules;
    for (const pair of this.pairs) {
      unconstructed(pair.objects ?? []);
      this.abandon(pair);
    }
    for (const test of this.tests) {
      unconstructed(this.objects(test));
      this.undrawn(test);
    }
    return { result: {}, display: [{ kind: "declarations", rules }], scope };
  }

  segment(input: {
    pair: number;
    instances: { input_instance_matrix: Grid; output_instance_matrix: Grid }[];
  }): Carried {
    const scope: Scope = { stage: "learning", pair_number: input.pair };
    const pair = this.pair(input.pair, scope);
    const { input_matrix, output_matrix } = pair;
    const issues = input.instances.flatMap((instance, index) => [
      ...sized(instance.input_instance_matrix, input_matrix, [
        "instances",
        index,
        "input_instance_matrix",
      ]),
      ...sized(instance.output_instance_matrix, output_matrix, [
        "instances",
        index,
        "output_instance_matrix",
      ]),
    ]);
    if (issues.length > 0) {
      throw new Refusal({ error: "size_mismatch", issues }, scope);
    }
    const cells = foreign(input.instances, input_matrix);
    if (cells.length > 0) {
      throw new Refusal({ error: "cell_mismatch", issues: cells }, scope);
    }
    const objects = input.instances.map((mask) => ({
      instance_name: this.name(),
      ...mask,
    }));
    pair.objects = objects;
    this.abandon(pair);
    return {
      result: { pair: input.pair, instances: objects.map(described) },
      display: [
        {
          kind: "training_objects",
          pair_number: input.pair,
          attempt_number: this.training_rejections + 1,
          input_matrix,
          output_matrix,
          instances: objects,
        },
      ],
      checks: replayed(pair, input.pair),
      scope,
    };
  }

  async implement(input: {
    instance_name: string;
    implementation: string;
  }): Promise<Carried> {
    const { instance_name, implementation } = input;
    const located = this.locate(instance_name);
    const { entry, number } = located;
    if (located.role === "copy") {
      const scope: Scope = { stage: "synthesis", pair_number: number };
      const rules = this.model(scope);
      if (entry.input_value) {
        throw refuse("already_implemented", ["instance_name"], scope);
      }
      let input_value: State;
      try {
        input_value = await nucleoid.instantiate(
          entry.input_instance_matrix,
          rules,
          instance_name,
          implementation,
          true,
        );
      } catch (error) {
        const failed = faultOf(error, ["implementation"]);
        const shown = this.unmade(entry, false, failed, error);
        return this.drop(located.synthesis, entry, failed, scope, shown, error);
      }
      entry.implementation = implementation;
      entry.input_value = input_value;
      return { result: { instance_name, input_value }, display: [], scope };
    }
    const scope: Scope =
      located.role === "train"
        ? { stage: "learning", pair_number: number }
        : { stage: "prediction", test_number: number };
    const rules = this.model(scope);
    const canvas =
      located.role === "train"
        ? located.pair.input_matrix
        : located.test.input_matrix;
    let input_value: State;
    try {
      input_value = await nucleoid.instantiate(
        canvas,
        rules,
        instance_name,
        implementation,
        false,
      );
    } catch (error) {
      if (!recoverable(error)) throw error;
      throw new Refusal(faultOf(error, ["implementation"]), scope);
    }
    entry.implementation = implementation;
    entry.input_value = input_value;
    if (located.role === "train") {
      unexecuted(located.pair.objects ?? []);
    } else {
      unexecuted(this.objects(located.test));
      this.undrawn(located.test);
    }
    const shown = {
      kind: "instance",
      instance_name,
      input_instance_matrix: entry.input_instance_matrix,
      implementation,
      input_value,
    } as const;
    const display: Display =
      located.role === "train"
        ? {
            ...shown,
            phase: "train",
            output_instance_matrix: located.entry.output_instance_matrix,
          }
        : { ...shown, phase: "test" };
    return {
      result: { instance_name, input_value },
      display: [display],
      scope,
    };
  }

  execute(input: {
    pair?: number;
    synthesized?: boolean;
    test?: number;
  }): Promise<Carried> {
    if (input.test !== undefined) return this.executeTest(input.test);
    const pair = input.pair ?? 0;
    return input.synthesized
      ? this.executeCopies(pair)
      : this.executePair(pair);
  }

  private async executePair(number: number): Promise<Carried> {
    const scope: Scope = { stage: "learning", pair_number: number };
    const pair = this.pair(number, scope);
    const rules = this.model(scope);
    if (!pair.objects) {
      const expected = { skill: "learning-segment", pairs: [number] };
      throw refuse("missing_objects", ["pair"], scope, expected);
    }
    const { objects } = pair;
    const encoded = this.encoded(objects, scope);
    let states: State[];
    try {
      states = await nucleoid.execute(pair.input_matrix, rules, encoded);
    } catch (error) {
      if (!recoverable(error)) throw error;
      throw new Refusal(faultOf(error, []), scope);
    }
    attach(objects, states);
    return {
      result: { pair: number, instances: statesOf(objects) },
      display: [
        {
          kind: "states",
          phase: "learning",
          attempt_number: this.training_rejections + 1,
          objects: states,
        },
      ],
      checks: replayed(pair, number),
      scope,
    };
  }

  private async executeCopies(number: number): Promise<Carried> {
    const scope: Scope = { stage: "synthesis", pair_number: number };
    const { synthesis } = this.pair(number, scope);
    const rules = this.model(scope);
    if (!synthesis) {
      const expected = { skill: "augmentation-synthesize", pairs: [number] };
      throw refuse("missing_copies", ["pair"], scope, expected);
    }
    if (synthesis.executed) throw refuse("already_executed", ["pair"], scope);
    const { copies } = synthesis;
    if (copies.length === 0) throw refuse("dropped_copies", ["pair"], scope);
    const encoded = this.encoded(copies, scope);
    synthesis.executed = true;
    let states: State[];
    try {
      const canvas = copies[0].input_instance_matrix;
      states = await nucleoid.execute(canvas, rules, encoded);
    } catch (error) {
      return this.forsake(synthesis, faultOf(error, []), scope, error);
    }
    attach(copies, states);
    return {
      result: { pair: number, synthesized: true, instances: statesOf(copies) },
      display: [],
      scope,
    };
  }

  private async executeTest(number: number): Promise<Carried> {
    const scope: Scope = { stage: "prediction", test_number: number };
    const test = this.test(number, scope);
    const rules = this.model(scope);
    const objects = this.segmented(test, number, scope);
    const encoded = this.encoded(objects, scope);
    let states: State[];
    try {
      states = await nucleoid.execute(test.input_matrix, rules, encoded);
    } catch (error) {
      if (!recoverable(error)) throw error;
      throw new Refusal(faultOf(error, []), scope);
    }
    attach(objects, states);
    this.undrawn(test);
    return {
      result: { test: number, instances: statesOf(objects) },
      display: [
        {
          kind: "states",
          phase: "prediction",
          attempt_number: test.rejections + 1,
          objects: states,
        },
      ],
      scope,
    };
  }

  synthesize(input: { pair: number }): Carried {
    const scope: Scope = { stage: "synthesis", pair_number: input.pair };
    const pair = this.pair(input.pair, scope);
    if (pair.synthesis) throw refuse("already_synthesized", ["pair"], scope);
    if (!pair.objects) {
      const expected = { skill: "learning-segment", pairs: [input.pair] };
      throw refuse("missing_objects", ["pair"], scope, expected);
    }
    const synthesis: Synthesis = { copies: [], executed: false };
    pair.synthesis = synthesis;
    const display: Display[] = [{ kind: "synthesis" }];
    try {
      synthesis.copies = augmentation.copies(pair.input_matrix, pair.objects);
    } catch (error) {
      const failed = faultOf(error, ["pair"]);
      return this.forsake(synthesis, failed, scope, error, display);
    }
    const [first] = synthesis.copies;
    const canvas = first?.input_instance_matrix ?? pair.input_matrix;
    return {
      result: {
        pair: input.pair,
        canvas_width: canvas[0].length,
        canvas_height: canvas.length,
        instances: synthesis.copies.map(described),
      },
      display,
      scope,
    };
  }

  render(input: {
    instance_name: string;
    output_instance_matrix: Grid;
  }): Carried {
    const { instance_name } = input;
    const located = this.locate(instance_name);
    const { entry, number } = located;
    if (located.role === "train") {
      const scope: Scope = { stage: "learning", pair_number: number };
      throw refuse("training_instance", ["instance_name"], scope);
    }
    const scope: Scope =
      located.role === "copy"
        ? { stage: "synthesis", pair_number: number }
        : { stage: "prediction", test_number: number };
    const { output_value } = entry;
    if (!output_value) {
      const target = located.role === "copy" ? "synthesized" : "tests";
      const expected = { skill: "object-execute", [target]: [number] };
      throw refuse("missing_output_state", ["instance_name"], scope, expected);
    }
    if (located.role === "test") {
      const { test } = located;
      let output_instance_matrix: Grid;
      try {
        output_instance_matrix = place(
          input.output_instance_matrix,
          test.input_matrix,
          output_value,
        );
      } catch (error) {
        if (!recoverable(error)) throw error;
        throw new Refusal(faultOf(error, ["output_instance_matrix"]), scope);
      }
      entry.output_instance_matrix = output_instance_matrix;
      test.prediction = undefined;
      const instance = { ...entry, output_instance_matrix, output_value };
      return {
        result: {
          instance_name,
          output_measurement: augmentation.measure(output_instance_matrix),
        },
        display: [{ kind: "drawing", instance }],
        checks: misdrawn(instance, number),
        scope,
      };
    }
    const { synthesis } = located;
    if (entry.validated) {
      throw refuse("already_rendered", ["instance_name"], scope);
    }
    let output_instance_matrix: Grid;
    try {
      output_instance_matrix = place(
        input.output_instance_matrix,
        entry.input_instance_matrix,
        output_value,
      );
    } catch (error) {
      const failed = faultOf(error, ["output_instance_matrix"]);
      const shown = this.unmade(entry, true, failed, error);
      return this.drop(synthesis, entry, failed, scope, shown, error);
    }
    entry.output_instance_matrix = output_instance_matrix;
    const { validated, output_measurement, mismatches } = augmentation.validate(
      output_instance_matrix,
      output_value,
    );
    const checked = { instance_name, validated, output_measurement };
    const shown = {
      kind: "copy",
      pair_number: this.synthesized.length + 1,
      instance_name,
      input_instance_matrix: entry.input_instance_matrix,
      output_instance_matrix,
      output_value,
      output_measurement,
    } as const;
    if (!validated) {
      const code = "output_state_mismatch";
      const issues = mismatches.map(({ property, measured }) => ({
        code,
        path: ["output_value", property],
        expected: measured,
      }));
      const carried = this.drop(
        synthesis,
        entry,
        { error: code, issues },
        scope,
        { ...shown, outcome: "rejected" },
      );
      return { ...carried, result: { ...checked, ...carried.result } };
    }
    entry.validated = true;
    const composed = this.settle(synthesis);
    return {
      result: { ...checked, ...composed.result },
      display: [{ ...shown, outcome: "validated" }, ...composed.display],
      scope,
    };
  }

  separate(input: { test: number }): Carried {
    const scope: Scope = { stage: "prediction", test_number: input.test };
    const test = this.test(input.test, scope);
    const partial_matrices: Grid[] = Matrix.separate(
      test.input_matrix,
      8,
      false,
      0,
    );
    test.groups = partial_matrices.map((input_matrix) => ({ input_matrix }));
    test.prediction = undefined;
    return {
      result: {
        test: input.test,
        groups: partial_matrices.map((input_matrix, index) => ({
          group: index + 1,
          input_measurement: augmentation.measure(input_matrix),
          input_matrix,
        })),
      },
      display: [
        {
          kind: "groups",
          attempt_number: test.rejections + 1,
          test_input_matrix: test.input_matrix,
          partial_matrices,
        },
      ],
      scope,
    };
  }

  segmentGroup(input: {
    test: number;
    group: number;
    instances: { input_instance_matrix: Grid }[];
  }): Carried {
    const scope: Scope = { stage: "prediction", test_number: input.test };
    const test = this.test(input.test, scope);
    if (!test.groups) {
      const expected = { skill: "prediction-separate", tests: [input.test] };
      throw refuse("missing_groups", ["test"], scope, expected);
    }
    const group: Group | undefined = test.groups[input.group - 1];
    if (!group) {
      const expected = { minimum: 1, maximum: test.groups.length };
      throw refuse("unknown_group", ["group"], scope, expected);
    }
    const issues = input.instances.flatMap((instance, index) =>
      sized(instance.input_instance_matrix, test.input_matrix, [
        "instances",
        index,
        "input_instance_matrix",
      ]),
    );
    if (issues.length > 0) {
      throw new Refusal({ error: "size_mismatch", issues }, scope);
    }
    const cells = foreign(input.instances, test.input_matrix);
    if (cells.length > 0) {
      throw new Refusal({ error: "cell_mismatch", issues: cells }, scope);
    }
    const objects = input.instances.map((mask) => ({
      instance_name: this.name(),
      ...mask,
    }));
    group.objects = objects;
    unexecuted(this.objects(test));
    this.undrawn(test);
    return {
      result: {
        test: input.test,
        group: input.group,
        instances: objects.map(described),
      },
      display: [
        {
          kind: "test_objects",
          group_number: input.group,
          partial_matrix: group.input_matrix,
          instances: objects,
        },
      ],
      checks: uncovered(group.input_matrix, this.objects(test), [
        "test",
        input.test,
        "group",
        input.group,
      ]),
      scope,
    };
  }

  compose(input: { test: number; override?: boolean }): Carried {
    const scope: Scope = { stage: "prediction", test_number: input.test };
    const test = this.test(input.test, scope);
    const rules = this.model(scope);
    const objects = this.segmented(test, input.test, scope);
    if (!objects.every((entry) => entry.output_value)) {
      const expected = { skill: "object-execute", tests: [input.test] };
      throw refuse("missing_output_state", ["test"], scope, expected);
    }
    const instances = objects.filter(drawn);
    if (instances.length < objects.length) {
      const undrawn = namesOf(objects.filter((entry) => !drawn(entry)));
      const expected = { skill: "prediction-render", instances: undrawn };
      throw refuse("missing_drawing", ["test"], scope, expected);
    }
    const checks: Issue[] = [
      ...this.pairs.flatMap((pair, index) => {
        const number = index + 1;
        if (pair.objects?.every((entry) => entry.output_value)) {
          return replayed(pair, number);
        }
        const code = "missing_output_state";
        const expected = { skill: "object-execute", pairs: [number] };
        return [{ code, path: ["train", number], expected }];
      }),
      ...(test.groups ?? []).flatMap((group, index) =>
        uncovered(group.input_matrix, objects, [
          "test",
          input.test,
          "group",
          index + 1,
        ]),
      ),
      ...instances.flatMap((instance) => misdrawn(instance, input.test)),
    ];
    if (checks.length > 0 && !input.override) {
      throw new Refusal(
        { error: "checks_open", issues: checks, override: "available" },
        scope,
      );
    }
    const { input_matrix } = test;
    let result: Grid = Matrix.pad(
      [],
      input_matrix.length,
      input_matrix[0].length,
      0,
      0,
    );
    for (const { output_instance_matrix } of instances) {
      result = Matrix.merge(result, output_instance_matrix);
    }
    const output_matrix: Grid = Matrix.canvas(result, rules.output_canvas);
    test.prediction = output_matrix;
    const frozen = this.solution() !== undefined;
    return {
      result: { test: input.test, output_matrix, frozen },
      display: [{ kind: "prediction", instances, output_matrix }],
      checks,
      scope,
    };
  }

  solution(): Solution | undefined {
    const test = this.tests.flatMap(({ prediction }) =>
      prediction ? [{ output: prediction }] : [],
    );
    return test.length === this.tests.length ? { test } : undefined;
  }

  open(): Record<string, unknown> {
    if (this.solution()) return {};
    const train = this.pairs.map((pair, index) => ({
      pair,
      number: index + 1,
    }));
    const tests = this.tests.map((test, index) => ({
      test,
      number: index + 1,
    }));
    const copies = this.pairs.flatMap((pair) => pair.synthesis?.copies ?? []);
    const testObjects = this.tests.flatMap((test) => this.objects(test));
    const lists: Record<string, Record<string, unknown[]>> = {
      "learning-segment": {
        pairs: train.flatMap(({ pair, number }) =>
          pair.objects ? [] : [number],
        ),
      },
      "object-implementation": {
        instances: namesOf(
          [
            ...this.pairs.flatMap((pair) => pair.objects ?? []),
            ...copies,
            ...testObjects,
          ].filter((entry) => !entry.input_value),
        ),
      },
      "object-execute": {
        pairs: train.flatMap(({ pair, number }) =>
          pair.objects?.every((entry) => entry.output_value) ? [] : [number],
        ),
        synthesized: train.flatMap(({ pair, number }) =>
          pair.synthesis?.copies.length && !pair.synthesis.executed
            ? [number]
            : [],
        ),
        tests: tests.flatMap(({ test, number }) =>
          test.groups?.every((group) => group.objects) &&
          this.objects(test).every((entry) => entry.output_value)
            ? []
            : [number],
        ),
      },
      "augmentation-synthesize": {
        pairs: train.flatMap(({ pair, number }) =>
          pair.synthesis ? [] : [number],
        ),
      },
      "prediction-render": {
        instances: namesOf([
          ...copies.filter((entry) => !entry.validated),
          ...testObjects.filter((entry) => !entry.output_instance_matrix),
        ]),
      },
      "prediction-separate": {
        tests: tests.flatMap(({ test, number }) =>
          test.groups ? [] : [number],
        ),
      },
      "prediction-segment": {
        groups: tests.flatMap(({ test, number }) =>
          (test.groups ?? []).flatMap((group, index) =>
            group.objects ? [] : [{ test: number, group: index + 1 }],
          ),
        ),
      },
      "prediction-compose": {
        tests: tests.flatMap(({ test, number }) =>
          test.prediction ? [] : [number],
        ),
      },
    };
    const open: [string, unknown][] = Object.entries(lists).flatMap(
      ([skill, targets]) => {
        const waiting = Object.entries(targets).filter(
          ([, values]) => values.length > 0,
        );
        return waiting.length > 0 ? [[skill, Object.fromEntries(waiting)]] : [];
      },
    );
    return Object.fromEntries(
      this.rules ? open : [["learning-induce", { world_model: true }], ...open],
    );
  }

  snapshot(): Snapshot {
    return {
      train: {
        ...this.rules,
        dataset: this.pairs.map((pair) => ({
          input_matrix: pair.input_matrix,
          output_matrix: pair.output_matrix,
          instances: pair.objects,
          copies: pair.synthesis?.copies,
        })),
      },
      synthesized: this.synthesized,
      tests: this.tests.map((test) => ({
        test_input_matrix: test.input_matrix,
        partial_matrices: test.groups?.map((group) => group.input_matrix),
        test_instances: this.objects(test),
        result_matrix: test.prediction,
      })),
    };
  }
}
