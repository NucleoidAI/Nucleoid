import { readFileSync } from "node:fs";
import { Skill } from "@opencode/plugin";
import * as z from "zod";

export const task = "solve";

export const skills = [
  task,
  "learning-induce",
  "learning-segment",
  "object-orientation",
  "object-implementation",
  "object-execute",
  "augmentation-synthesize",
  "prediction-render",
  "prediction-separate",
  "prediction-segment",
  "prediction-compose",
] as const;

const frontMatter = /^---\r?\n([\s\S]*?)\r?\n---\r?\n/;

const ManifestSchema = z.object({
  name: z.string(),
  description: z.string().regex(/\S/),
});

export function load(id: (typeof skills)[number]) {
  const file = new URL(`../skills/${id}/SKILL.md`, import.meta.url);
  const source = readFileSync(file, "utf8");
  const header = frontMatter.exec(source);
  if (!header) throw new Error(`Skill ${id} has no front matter`);
  const fields = header[1].split(/\r?\n/).map((line) => {
    const colon = line.indexOf(":");
    return [line.slice(0, colon).trim(), line.slice(colon + 1).trim()];
  });
  const manifest = ManifestSchema.parse(Object.fromEntries(fields));
  if (manifest.name !== id) throw new Error(`Skill ${id} has another name`);
  return Skill.Info.make({
    id: Skill.ID.make(id),
    name: Skill.Name.make(id),
    description: manifest.description,
    path: Skill.Info.fields.path.make(`skill://${id}/SKILL.md`),
    content: source.slice(header[0].length),
  });
}
