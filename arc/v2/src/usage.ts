import { createParser } from "eventsource-parser";
import * as z from "zod";

const UsageSchema = z.object({
  prompt_tokens: z.int().nonnegative(),
  completion_tokens: z.int().nonnegative(),
  prompt_tokens_details: z
    .object({ cached_tokens: z.int().nonnegative().optional() })
    .nullish(),
});

export type Usage = z.infer<typeof UsageSchema>;

const usageChunk = z.object({ usage: UsageSchema });

export function completions(report: (usage?: Usage) => void): typeof fetch {
  return async (input, init) => {
    const url = input instanceof Request ? input.url : String(input);
    if (!new URL(url).pathname.endsWith("/chat/completions")) {
      throw new Error("The solver requests chat completions only");
    }
    const response = await fetch(input, init);
    if (!response.ok) return response;
    if (
      response.headers.get("x-openrouter-cache-status")?.toUpperCase() === "HIT"
    ) {
      await response.body?.cancel();
      throw new Error("OpenRouter returned a cached response");
    }
    if (!response.body) return response;

    const decoder = new TextDecoder();
    let usage: Usage | undefined;
    let reported = false;
    function finish() {
      if (!reported) report(usage);
      reported = true;
    }
    const parser = createParser({
      onEvent({ data }) {
        if (data === "[DONE]") return finish();
        if (!data.includes('"usage"')) return;
        const chunk = usageChunk.safeParse(JSON.parse(data));
        if (chunk.success) usage = chunk.data.usage;
      },
    });
    const stream = response.body.pipeThrough(
      new TransformStream<Uint8Array, Uint8Array>({
        transform(chunk, controller) {
          parser.feed(decoder.decode(chunk, { stream: true }));
          controller.enqueue(chunk);
        },
        flush: finish,
      }),
    );
    return new Response(stream, response);
  };
}
