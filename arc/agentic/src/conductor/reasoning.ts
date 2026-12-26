import type { AgentEvent } from "./conductor.ts";

const blankLine = /\n\s*\n/;

export class ChainOfThought {
  private steps = 0;
  private rest = "";

  read(text: string): AgentEvent[] {
    const paragraphs: string[] = (this.rest + text).split(blankLine);
    this.rest = paragraphs.pop() ?? "";
    return paragraphs.flatMap((paragraph) => this.step(paragraph));
  }

  end(): AgentEvent[] {
    const last: AgentEvent[] = this.step(this.rest);
    this.rest = "";
    this.steps = 0;
    return last;
  }

  private step(text: string): AgentEvent[] {
    if (text.trim() === "") {
      return [];
    }
    this.steps += 1;
    return [{ type: "reasoning", step: this.steps, text }];
  }
}
