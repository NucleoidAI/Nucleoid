import { readFile, stat } from "node:fs/promises";
import { stripTypeScriptTypes } from "node:module";
import { extname, join } from "node:path";

export interface Asset {
  type: string;
  body: string;
}

interface Entry {
  stamp: string;
  asset: Asset;
}

const types: Readonly<Record<string, string>> = {
  ".html": "text/html; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".ts": "text/javascript; charset=utf-8",
};

const assetName = /^[a-z][a-z0-9-]*\.(?:html|css|ts)$/;

function isMissing(error: unknown): boolean {
  return error instanceof Error && "code" in error && error.code === "ENOENT";
}

export class Assets {
  private readonly directory: string;
  private readonly entries = new Map<string, Entry>();

  constructor(directory: string) {
    this.directory = directory;
  }

  async get(name: string): Promise<Asset | undefined> {
    const type: string | undefined = types[extname(name)];
    if (!assetName.test(name) || type === undefined) {
      return undefined;
    }
    const file: string = join(this.directory, name);
    try {
      const { mtimeMs, size } = await stat(file);
      const stamp = `${mtimeMs}:${size}`;
      const known: Entry | undefined = this.entries.get(name);
      if (known?.stamp === stamp) {
        return known.asset;
      }
      const source: string = await readFile(file, "utf8");
      const asset: Asset = {
        type,
        body: name.endsWith(".ts")
          ? stripTypeScriptTypes(source, { mode: "strip" })
          : source,
      };
      this.entries.set(name, { stamp, asset });
      return asset;
    } catch (error) {
      if (isMissing(error)) {
        return undefined;
      }
      throw error;
    }
  }
}
