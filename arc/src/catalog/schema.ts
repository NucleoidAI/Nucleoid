import * as z from "zod";
import { GridSchema } from "../domain/schema.ts";

/** An instruction dataset as far as the catalog shows it. */
export const CatalogDatasetSchema = z.looseObject({
  class_declaration: z.string(),
  declarations: z.array(z.string()),
  output_canvas: z.string(),
  dataset: z.array(
    z.looseObject({
      input_matrix: GridSchema,
      output_matrix: GridSchema,
      instances: z.array(
        z.looseObject({
          instance_name: z.string(),
          implementation: z.string(),
          input_instance_matrix: GridSchema,
          output_instance_matrix: GridSchema,
        }),
      ),
    }),
  ),
});

export type CatalogDataset = z.infer<typeof CatalogDatasetSchema>;

export type CatalogPair = CatalogDataset["dataset"][number];

/** One dataset of the catalog, under the name of its file. */
export interface CatalogEntry {
  readonly file: string;
  readonly dataset: CatalogDataset;
}
