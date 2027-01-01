import type { Grid } from "./model.ts";

const colors = 10;

export function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function isGrid(value: unknown): value is Grid {
  return (
    Array.isArray(value) &&
    value.every(
      (row: unknown) =>
        Array.isArray(row) &&
        row.every(
          (cell: unknown) =>
            typeof cell === "number" &&
            Number.isInteger(cell) &&
            cell >= 0 &&
            cell < colors,
        ),
    )
  );
}

export function isStrings(value: unknown): value is string[] {
  return (
    Array.isArray(value) &&
    value.every((item: unknown) => typeof item === "string")
  );
}

export function textOf(value: unknown): string | null {
  return typeof value === "string" ? value : null;
}

export function numberOf(value: unknown): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

export function gridOf(value: unknown): Grid | null {
  return isGrid(value) ? value : null;
}
