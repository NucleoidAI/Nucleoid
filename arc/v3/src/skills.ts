import { readFileSync } from "node:fs";
import { Plugin, Skill } from "@opencode/plugin";
import type { Operation } from "../../v2/src/queries.ts";

export const skills: Record<Operation, string> = {
  induce: "learning-induce",
  segment_train: "learning-segment",
  orientation: "object-orientation",
  implementation: "object-implementation",
  segment_test: "prediction-segment",
  render: "prediction-render",
};

function load(id: string) {
  const file = new URL(`../skills/${id}/SKILL.md`, import.meta.url);
  return Skill.Info.make({
    id: Skill.ID.make(id),
    name: Skill.Name.make(id),
    path: Skill.Info.fields.path.make(`skill://${id}/SKILL.md`),
    content: readFileSync(file, "utf8").replace(
      /^---\r?\n[\s\S]*?\r?\n---\r?\n/,
      "",
    ),
  });
}

export const plugin = Plugin.define({
  id: "nuc.arc.v3",
  async setup(ctx) {
    await ctx.skill.transform((editor) => {
      for (const id of Object.values(skills)) editor.add(load(id));
    });
    await ctx.session.hook("context", (request) => {
      if (request.messages.length > 1) {
        throw new Error("A skill run takes one answer");
      }
      request.system = [];
      delete request.options.maxTokens;
    });
    await ctx.session.hook("model.request", (request) => {
      delete request.headers["x-opencode-project"];
    });
  },
});
