import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import type { RunRecord } from "../domain/model.ts";

/** Keeps the record of each puzzle's latest run as `<puzzle_id>.log.json`. */
export class Journal {
  constructor(private readonly directory: string) {}

  async write(record: RunRecord): Promise<void> {
    await mkdir(this.directory, { recursive: true });
    await writeFile(
      join(this.directory, `${record.puzzle_id}.log.json`),
      JSON.stringify(record, null, 2),
    );
  }
}
