import type { WorldModel } from "../domain/model.ts";
import {
  Attempts,
  sameDeclaration,
  sameInstances,
  type Attempt,
  type Failure,
} from "./attempts.ts";
import type { Failed, Kept } from "./events.ts";
import { replay, type Finding } from "./findings.ts";
import {
  pathOf,
  pathOfSynthesized,
  type PairSlot,
  type Progress,
  type Slot,
  type Snapshot,
  type Steering,
  type SynthesizedPair,
  type WorkbenchRecord,
} from "./progress.ts";
import { Rejection, type Body } from "./tool.ts";

export interface Limits {
  readonly instancesFirst: boolean;
  readonly retries: number;
  readonly minimum: number;
}

type Standing = "unmade" | "unstated" | "undrawn" | "kept" | "failed";

interface Candidate {
  readonly pair: number;
  readonly variation: number;
  readonly standing: Standing;
}

interface Best extends Snapshot {
  readonly misses: number;
}

export class Loop implements Steering {
  private readonly attempts: Attempts;
  private readonly skips = new Set<string>();
  private redefinitions: number | undefined;
  private best: Best | undefined;
  private settled = false;

  constructor(
    readonly progress: Progress,
    private readonly limits: Limits,
  ) {
    this.attempts = new Attempts(limits.retries);
  }

  refusal(
    code: string,
    issues: readonly Finding[],
    detail: Body = {},
    failed?: Failed,
  ): Rejection {
    const kept: Kept | undefined = this.conclude();
    return new Rejection(
      code,
      issues,
      {
        ...detail,
        ...(kept ? { kept: kept.model } : {}),
        remaining: this.remaining(),
      },
      failed,
      kept,
    );
  }

  requireAnotherModel(model: WorldModel): void {
    const { progress, attempts, limits } = this;
    if (!progress.model) {
      return;
    }
    const training: Slot[] = this.failingPairs();
    const failing: Slot[] =
      training.length === 0 && this.failing(progress.test)
        ? [progress.test]
        : training;

    if (this.instancesFirst(failing)) {
      this.repeat(failing);
    }
    const repeated: Finding[] = progress
      .slots()
      .some((slot) => attempts.failedUnder(model, slot, slot.instances))
      ? [{ code: "already_failed", path: ["declarations"] }]
      : [];
    if (this.instancesFirst(failing)) {
      throw this.refusal(
        repeated.length > 0 ? "already_failed" : "instances_first",
        [
          ...repeated,
          ...failing.map((slot): Finding => ({
            code: "tries_left",
            path: pathOf(slot),
            expected: 0,
            actual: attempts.left(slot),
          })),
        ],
      );
    }

    const untested = !failing.includes(progress.test);
    if (
      this.settled &&
      untested &&
      sameDeclaration(progress.model, model) &&
      progress.model.output_canvas !== model.output_canvas
    ) {
      return;
    }
    if (untested && (this.settled || this.declaredOut())) {
      throw this.refusal("declarations_used_up", [
        {
          code: "declarations_used_up",
          path: ["declarations"],
          expected: { maximum: limits.retries },
        },
      ]);
    }
    if (repeated.length > 0) {
      this.countDeclaration();
      throw this.refusal("already_failed", repeated);
    }
  }

  requireDifferentInstances(slot: Slot, instances: readonly Attempt[]): void {
    const { attempts } = this;
    if (
      (this.settled && slot.scope === "train") ||
      (this.failing(slot) && attempts.left(slot) === 0)
    ) {
      throw this.refusal("tries_used_up", [
        {
          code: "tries_used_up",
          path: pathOf(slot),
          expected: { maximum: this.limits.retries },
        },
      ]);
    }
    if (attempts.failure(slot, instances)) {
      this.repeat([slot]);
      throw this.refusal("already_failed", [
        { code: "already_failed", path: ["instances"] },
      ]);
    }
  }

  requireUntried(slots: readonly Slot[]): void {
    const { progress } = this;
    const failed: Slot[] = slots.filter(
      (slot) => this.failure(slot) && !(this.settled && slot.scope === "train"),
    );
    if (
      failed.length > 0 &&
      slots.every((slot) => failed.includes(slot) || progress.executed(slot))
    ) {
      this.repeat(failed);
      throw this.refusal(
        "already_failed",
        failed.map((slot): Finding => ({
          code: "already_failed",
          path: pathOf(slot),
        })),
      );
    }
  }

  requireTrained(): void {
    this.requireNothing(this.untrained());
  }

  requireSynthesized(): void {
    this.requireNothing([...this.untrained(), ...this.unsynthesized()]);
  }

  requireVariation(pair: number, variation: number, stated: boolean): void {
    this.requireUnskipped(pair, variation);
    const standing: Standing = this.standing(pair, variation);
    if (stated && standing !== "unstated") {
      const code: string =
        standing === "unmade" ? "copies_undefined" : "already_executed";
      throw this.refusal(code, [
        { code, path: ["synthesized", pair, variation] },
      ]);
    }
  }

  requireUnskipped(pair: number, variation: number): void {
    if (this.standing(pair, variation) === "failed") {
      throw this.refusal("synthesis_skipped", [
        { code: "synthesis_skipped", path: ["synthesized", pair, variation] },
      ]);
    }
  }

  requireUndrawn(synthesized: SynthesizedPair, instance_name: string): void {
    const { undrawn } = this.progress.outcome(synthesized);
    if (!undrawn.includes(instance_name)) {
      throw this.refusal("already_drawn", [
        {
          code: "already_drawn",
          path: [...pathOfSynthesized(synthesized), instance_name],
        },
      ]);
    }
  }

  skip(
    pair: number,
    variation: number,
    { code, issues, detail }: Rejection,
  ): Rejection {
    this.skips.add(`${pair}.${variation}`);
    return this.refusal(
      code,
      issues,
      { ...detail, skipped: true },
      { scope: "synthesized", pair, variation },
    );
  }

  judge(synthesized: SynthesizedPair): boolean {
    const skipped: boolean = this.skipped(synthesized);
    if (skipped) {
      this.skips.add(`${synthesized.pair}.${synthesized.variation}`);
    }
    return skipped;
  }

  skipped({ pair, variation }: SynthesizedPair): boolean {
    return this.standing(pair, variation) === "failed";
  }

  private standing(pair: number, variation: number): Standing {
    const { progress, skips } = this;
    if (skips.has(`${pair}.${variation}`)) {
      return "failed";
    }
    const synthesized = progress.variation(pair, variation);
    if (!synthesized) {
      return "unmade";
    }
    if (!progress.applied(synthesized)) {
      return "unstated";
    }
    const { undrawn, kept } = progress.outcome(synthesized);
    return undrawn.length > 0 ? "undrawn" : kept ? "kept" : "failed";
  }

  private requireNothing(missing: readonly Finding[]): void {
    if (missing.length > 0) {
      throw this.refusal("incomplete", missing);
    }
  }

  define(model: WorldModel): void {
    const { progress, attempts } = this;
    if (this.redefinitions !== undefined && !this.settled) {
      if (!progress.model || !sameDeclaration(progress.model, model)) {
        this.countDeclaration();
      }
    } else if (this.failing(progress.test)) {
      this.redefinitions = undefined;
      this.best = undefined;
      this.settled = false;
    }
    progress.define(model);
    attempts.declare(model);
  }

  private countDeclaration(): void {
    if (this.redefinitions !== undefined) {
      this.redefinitions += 1;
    }
  }

  fail(slot: Slot, instances: readonly Attempt[], failure: Failure): void {
    this.attempts.fail(slot, instances, failure);
    if (slot.scope === "train" && !this.settled) {
      this.redefinitions ??= 0;
    }
  }

  pass(slot: Slot, instances: readonly Attempt[]): void {
    this.attempts.pass(slot, instances);
  }

  failure(slot: Slot): Failure | undefined {
    return this.attempts.failure(slot, slot.instances);
  }

  failed(slot: Slot): Failed {
    const tries_left: number = this.attempts.left(slot);
    return slot.scope === "train"
      ? { scope: "train", pair: slot.pair, tries_left }
      : { scope: "test", tries_left };
  }

  private failing(slot: Slot): boolean {
    const { progress, attempts } = this;
    return (
      attempts.left(slot) < attempts.limit &&
      !(progress.executed(slot) && !this.failure(slot))
    );
  }

  private failingPairs(): PairSlot[] {
    return this.settled
      ? []
      : this.progress.train.filter((slot) => this.failing(slot));
  }

  private instancesFirst(failing: readonly Slot[]): boolean {
    return (
      this.limits.instancesFirst &&
      failing.length > 0 &&
      failing.every((slot) => this.attempts.left(slot) > 0)
    );
  }

  private repeat(slots: readonly Slot[]): void {
    for (const slot of slots) {
      this.attempts.repeat(slot);
    }
  }

  private declaredOut(): boolean {
    const { best, limits, redefinitions } = this;
    return (
      best !== undefined &&
      redefinitions !== undefined &&
      redefinitions >= limits.retries
    );
  }

  conclude(): Kept | undefined {
    this.remember();
    const { progress, attempts, best } = this;
    const failing: PairSlot[] = this.failingPairs();
    if (
      !best ||
      failing.length === 0 ||
      !this.declaredOut() ||
      this.instancesFirst(failing)
    ) {
      return undefined;
    }

    this.settled = true;
    if (!this.standsAs(best)) {
      progress.restore(best);
      attempts.declare(best.model);
    }
    return {
      revision: progress.revision,
      from: best.revision,
      model: best.model,
    };
  }

  private remember(): void {
    const snapshot: Snapshot | undefined = this.progress.snapshot();
    if (!snapshot) {
      return;
    }
    const misses: number = snapshot.pairs.reduce(
      (count: number, { instances }) => count + replay(instances, []).length,
      0,
    );
    if (misses === 0) {
      this.redefinitions = undefined;
    }
    if (!this.best || misses < this.best.misses) {
      this.best = { ...snapshot, misses };
    }
  }

  private standsAs({ revision, pairs }: Snapshot): boolean {
    const { progress } = this;
    return (
      revision === progress.revision &&
      progress.train.every(
        (slot, index) =>
          slot.instances &&
          progress.executed(slot) &&
          sameInstances(slot, slot.instances, pairs[index].instances),
      )
    );
  }

  missing(): Finding[] {
    return [
      ...this.untrained(),
      ...this.unsynthesized(),
      ...this.unpredicted(),
    ];
  }

  private untrained(): Finding[] {
    return this.progress.train.flatMap((slot: PairSlot): Finding[] =>
      this.failure(slot) && !this.settled
        ? [{ code: "training_failed", path: pathOf(slot) }]
        : this.unexecuted(slot),
    );
  }

  private unsynthesized(): Finding[] {
    const { minimum } = this.limits;
    const candidates: Candidate[] = this.candidates();
    const kept: number = candidates.filter(
      ({ standing }) => standing === "kept",
    ).length;
    return kept < minimum &&
      candidates.some(
        ({ standing }) => standing !== "kept" && standing !== "failed",
      )
      ? [
          {
            code: "not_synthesized",
            path: ["synthesized"],
            expected: { minimum },
            actual: kept,
          },
        ]
      : [];
  }

  private unpredicted(): Finding[] {
    const { progress } = this;
    return [
      ...this.unexecuted(progress.test),
      ...progress.undrawn().map((instance_name: string): Finding => ({
        code: "not_rendered",
        path: ["test", instance_name],
      })),
    ];
  }

  private unexecuted(slot: Slot): Finding[] {
    if (!slot.instances) {
      return [{ code: "instances_undefined", path: pathOf(slot) }];
    }
    return this.progress.executed(slot)
      ? []
      : [{ code: "not_executed", path: pathOf(slot) }];
  }

  private candidates(): Candidate[] {
    const { progress } = this;
    const variations: number[] = Array.from(
      { length: progress.routines },
      (_, index: number) => index + 1,
    );
    return variations.flatMap((variation: number) =>
      progress.train
        .filter(({ instances }) => instances?.length !== 0)
        .map(({ pair }) => ({
          pair,
          variation,
          standing: this.standing(pair, variation),
        })),
    );
  }

  remaining(): Body[] {
    const { progress } = this;
    if (progress.prediction) {
      return [];
    }
    if (!progress.model) {
      return [{ operation: "define" }];
    }
    const trained: boolean = this.untrained().length === 0;
    const steps: Body[] = [
      ...this.trainingSteps(),
      ...(trained ? this.synthesisSteps() : []),
      ...this.predictionSteps(trained && this.unsynthesized().length === 0),
    ];
    return steps.some(({ optional }) => optional !== true)
      ? steps
      : [...steps, { operation: "submit" }];
  }

  private trainingSteps(): Body[] {
    const { progress } = this;
    const pairsOf = (slots: readonly PairSlot[]): number[] =>
      slots.map(({ pair }) => pair);
    const failed: PairSlot[] = this.settled
      ? []
      : progress.train.filter((slot) => this.failure(slot));
    const open: PairSlot[] = progress.train.filter(
      (slot) => !failed.includes(slot) && !progress.executed(slot),
    );
    const unset: PairSlot[] = open.filter(({ instances }) => !instances);
    const unexecuted: PairSlot[] = open.filter(({ instances }) => instances);

    return [
      ...(unset.length > 0
        ? [{ operation: "instances", scope: "train", pairs: pairsOf(unset) }]
        : []),
      ...this.retrySteps(failed),
      ...(unexecuted.length > 0
        ? [
            {
              operation: "execute",
              scope: "train",
              pairs: pairsOf(unexecuted),
            },
          ]
        : []),
    ];
  }

  private retrySteps(failed: readonly Slot[]): Body[] {
    const { attempts, limits } = this;
    const place = (slots: readonly Slot[]): Body => {
      const pairs: number[] = slots.flatMap((slot) =>
        slot.scope === "train" ? [slot.pair] : [],
      );
      return pairs.length > 0 ? { scope: "train", pairs } : { scope: "test" };
    };

    const groups = Map.groupBy(failed, (slot) => attempts.left(slot));
    const used: Slot[] | undefined = groups.get(0);
    if (used) {
      const declarations_left: number =
        limits.retries - (this.redefinitions ?? 0);
      return [
        {
          operation: "define",
          ...place(used),
          reason: "tries_used_up",
          ...(used[0].scope === "train" && declarations_left > 0
            ? { declarations_left }
            : {}),
        },
      ];
    }
    return [...groups].map(([tries_left, slots]) => ({
      operation: "instances",
      ...place(slots),
      reason: "failed",
      tries_left,
      ...(limits.instancesFirst ? { afterwards: "define" } : { or: "define" }),
    }));
  }

  private synthesisSteps(): Body[] {
    const { minimum } = this.limits;
    const { routines } = this.progress;
    const candidates: Candidate[] = this.candidates();
    const kept: Candidate[] = candidates.filter(
      ({ standing }) => standing === "kept",
    );
    const started: Candidate[] = candidates.filter(
      ({ standing }) => standing === "unstated" || standing === "undrawn",
    );
    const needed: number = minimum - kept.length;

    const steps: Body[] = started.map(
      ({ pair, variation, standing }, index: number) => ({
        operation: standing === "undrawn" ? "render" : "synthesize",
        pair,
        variation,
        instances: this.waiting(pair, variation),
        ...(index < needed ? {} : { optional: true }),
      }),
    );
    let short: number = needed - started.length;
    for (let variation = 1; variation <= routines; variation += 1) {
      const pairs: number[] = candidates
        .filter(
          (candidate) =>
            candidate.variation === variation &&
            candidate.standing === "unmade",
        )
        .map(({ pair }) => pair);
      if (pairs.length > 0) {
        steps.push({
          operation: "synthesize",
          variation,
          pairs,
          ...(short > 0
            ? { required: Math.min(short, pairs.length) }
            : { optional: true }),
        });
        short -= pairs.length;
      }
    }
    return steps;
  }

  private waiting(pair: number, variation: number): string[] {
    const { progress } = this;
    const synthesized = progress.variation(pair, variation);
    if (!synthesized) {
      return [];
    }
    return progress.applied(synthesized)
      ? progress.outcome(synthesized).undrawn
      : synthesized.instances.map(({ instance_name }) => instance_name);
  }

  private predictionSteps(ready: boolean): Body[] {
    const { progress } = this;
    const { test } = progress;
    if (this.failure(test)) {
      return this.retrySteps([test]);
    }
    if (!test.instances) {
      return [{ operation: "instances", scope: "test" }];
    }
    if (!ready) {
      return [];
    }
    if (!progress.executed(test)) {
      return [{ operation: "execute", scope: "test" }];
    }
    const undrawn: string[] = progress.undrawn();
    return undrawn.length > 0
      ? [{ operation: "render", instances: undrawn }]
      : [];
  }

  status(): Body {
    return this.progress.status(this);
  }

  record(): WorkbenchRecord {
    return this.progress.record(this);
  }

  failedStatus(slot: Slot): Body {
    if (!this.failure(slot)) {
      return {};
    }
    return this.settled && slot.scope === "train"
      ? { failed: true }
      : { failed: true, tries_left: this.attempts.left(slot) };
  }
}
