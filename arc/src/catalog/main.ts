import { writeFile } from "node:fs/promises";
import { resolve } from "node:path";
import { parseArgs } from "node:util";
import { loadConfig, root } from "../config/load.ts";
import { verify } from "../core/validation.ts";
import { DatasetDirectory, type Example } from "../data/library.ts";
import { buildCatalog, type Catalog } from "./catalog.ts";
import { CatalogDatasetSchema, type CatalogEntry } from "./schema.ts";
import { plural } from "./text.ts";

/**
 * Writes the dataset catalog, a PDF of every instruction dataset:
 *
 *     main.ts [--config <file>] [--output <file>]
 *
 * It reads the datasets the solver reads, in the same order, and writes to
 * the configured catalog path unless an output is named.
 */
const { values } = parseArgs({
  args: process.argv.slice(2),
  options: {
    config: { type: "string" },
    output: { type: "string" },
  },
});

const { paths } = await loadConfig(values.config);
const output: string = values.output
  ? resolve(values.output)
  : resolve(root, paths.catalog);

const examples: readonly Example[] = await new DatasetDirectory(
  resolve(root, paths.datasets),
).examples();
const entries: CatalogEntry[] = examples.map(({ id, dataset }: Example) => {
  const file = `dataset.${id}.json`;
  return {
    file,
    dataset: verify(
      CatalogDatasetSchema,
      dataset,
      `The instruction dataset ${file}`,
    ),
  };
});

const catalog: Catalog = buildCatalog(entries);
await writeFile(output, catalog.bytes);
console.log(
  `Wrote ${output}: ${plural(catalog.pages, "page")}, ` +
    `${plural(entries.length, "dataset")}, ${catalog.bytes.length} bytes`,
);
