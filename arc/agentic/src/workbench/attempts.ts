import type { Grid } from "../domain/matrix.ts";
import type { WorldModel } from "../domain/model.ts";
import type { Slot } from "./progress.ts";

export interface Attempt {
  readonly input_instance_matrix: Grid;
  readonly output_instance_matrix?: Grid | undefined;
  readonly implementation: string;
}

export type Failure = "refused" | "mismatched";

interface Tries {
  readonly failed: Map<string, Failure>;
  repeats: number;
}

type Failures = Map<Slot, Tries>;

function withoutComments(code: string): string {
  return code
    .split("\n")
    .map((line: string) => line.replace(/#.*$/, "").trimEnd())
    .filter((line: string) => line !== "")
    .join("\n");
}

function declarationOf({
  class_declaration,
  declarations,
}: WorldModel): string {
  return JSON.stringify(
    [class_declaration, ...declarations].map(withoutComments),
  );
}

function instancesOf({ scope }: Slot, instances: readonly Attempt[]): string {
  return JSON.stringify(
    instances.map((instance: Attempt) => [
      instance.input_instance_matrix,
      scope === "train" ? instance.output_instance_matrix : undefined,
      instance.implementation.trim(),
    ]),
  );
}

export function sameDeclaration(
  first: WorldModel,
  second: WorldModel,
): boolean {
  return declarationOf(first) === declarationOf(second);
}

export function sameInstances(
  slot: Slot,
  first: readonly Attempt[],
  second: readonly Attempt[],
): boolean {
  return instancesOf(slot, first) === instancesOf(slot, second);
}

export class Attempts {
  private readonly declarations = new Map<string, Failures>();
  private failures: Failures = new Map();

  constructor(private readonly retries: number) {}

  get limit(): number {
    return this.retries + 1;
  }

  declare(model: WorldModel): void {
    const declaration: string = declarationOf(model);
    this.failures =
      this.declarations.get(declaration) ?? new Map<Slot, Tries>();
    this.declarations.set(declaration, this.failures);
  }

  fail(slot: Slot, instances: readonly Attempt[], failure: Failure): void {
    this.triesOf(slot).failed.set(instancesOf(slot, instances), failure);
  }

  pass(slot: Slot, instances: readonly Attempt[]): void {
    this.failures.get(slot)?.failed.delete(instancesOf(slot, instances));
  }

  repeat(slot: Slot): void {
    this.triesOf(slot).repeats += 1;
  }

  failure(
    slot: Slot,
    instances: readonly Attempt[] | undefined,
  ): Failure | undefined {
    const failed = this.failures.get(slot)?.failed;
    return instances
      ? failed?.get(instancesOf(slot, instances))
      : failed && "refused";
  }

  failedUnder(
    model: WorldModel,
    slot: Slot,
    instances: readonly Attempt[] | undefined,
  ): boolean {
    const tries = this.declarations.get(declarationOf(model))?.get(slot);
    if (!tries) {
      return false;
    }
    return instances
      ? tries.failed.has(instancesOf(slot, instances))
      : this.unused(tries) === 0;
  }

  left(slot: Slot): number {
    const tries = this.failures.get(slot);
    return tries ? this.unused(tries) : this.limit;
  }

  private unused({ failed, repeats }: Tries): number {
    return Math.max(0, this.limit - failed.size - repeats);
  }

  private triesOf(slot: Slot): Tries {
    const tries: Tries = this.failures.get(slot) ?? {
      failed: new Map<string, Failure>(),
      repeats: 0,
    };
    this.failures.set(slot, tries);
    return tries;
  }
}
