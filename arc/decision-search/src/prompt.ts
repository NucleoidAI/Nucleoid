import type { Json } from "./json.ts";

export interface Candidate {
  readonly number: number;
  readonly description: Json;
}

export interface Group {
  readonly path: readonly Json[];
  readonly candidates: readonly Candidate[];
}

export interface Prompt {
  context(query: Json, groups: readonly Group[]): Json;
  relevant(candidate: number): Json;
  best(): Json;
  option(candidate: number): Json;
}

function listed({ number, description }: Candidate): Json {
  return { candidate: number, description };
}

function alone(groups: readonly Group[]): boolean {
  const [only] = groups;
  return only !== undefined && groups.length === 1 && only.path.length === 0;
}

export const structured: Prompt = {
  context(query, groups) {
    const headers = !alone(groups);
    return {
      query,
      candidates: groups.flatMap(({ path, candidates }): Json[] => [
        ...(headers ? [{ under: path }] : []),
        ...candidates.map(listed),
      ]),
    };
  },
  relevant: (candidate) => ({
    operation: "is_relevant",
    candidate,
    to: "query",
  }),
  best: () => ({
    operation: "select_most_relevant",
    from: "candidates",
    to: "query",
  }),
  option: (candidate) => ({ candidate }),
};
