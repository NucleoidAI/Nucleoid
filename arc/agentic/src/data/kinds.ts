import { randomInt } from "node:crypto";

type Reviver = (key: string, value: unknown) => unknown;

const kindCode = /\bl\d{4}\b/g;

function randomCode(): string {
  return `l${randomInt(1000, 10_000)}`;
}

export class KindNames {
  private readonly drawn = new Set<string>();

  reviver(): Reviver {
    const names = new Map<string, string>();
    const rename = (code: string): string => {
      const name: string = names.get(code) ?? this.draw();
      names.set(code, name);
      return name;
    };
    return (_key, value) =>
      typeof value === "string" ? value.replace(kindCode, rename) : value;
  }

  private draw(): string {
    let name: string = randomCode();
    while (this.drawn.has(name)) name = randomCode();
    this.drawn.add(name);
    return name;
  }
}
