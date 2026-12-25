import { readFileSync } from "node:fs";
import { join } from "node:path";
import { messageOf } from "../core/errors.ts";

export interface AgentFile {
  readonly steps: number;
  readonly instructions: string;
}

export interface AgentModel {
  readonly provider: string;
  readonly id: string;
  readonly name: string;
}

const frontMatter = /^---\r?\n([\s\S]*?)\r?\n---\r?\n/;

const stepLimit = /^steps:[ \t]*(\d+)[ \t]*$/m;

export function readAgent(config: string, agent: string): AgentFile {
  const file: string = join(config, "agents", `${agent}.md`);
  let source: string;
  try {
    source = readFileSync(file, "utf8");
  } catch (error) {
    throw new Error(`it cannot read the agent: ${messageOf(error)}`, {
      cause: error,
    });
  }
  const header: string = frontMatter.exec(source)?.[1] ?? "";
  return {
    steps: Number(stepLimit.exec(header)?.[1] ?? Number.POSITIVE_INFINITY),
    instructions: source.replace(frontMatter, "").trim(),
  };
}

export function parseModel(model: string): { provider: string; id: string } {
  const at: number = model.indexOf("/");
  return { provider: model.slice(0, at), id: model.slice(at + 1) };
}

export function composePrompt(
  instructions: string,
  { provider, id, name }: AgentModel,
  directory: string,
): string {
  return `${instructions}

# Your Model
- Name: ${name}
- Provider ID: ${provider}
- Model ID: ${id}

Today's date: ${new Date().toDateString()}

Here is some useful information about the environment you are running in:
<env>
  Working directory: ${directory}
  Workspace root folder: ${directory}
  Is directory a git repo: no
  Platform: ${process.platform}
</env>`;
}
