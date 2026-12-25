import { DecisionSearchError, positiveInteger } from "./errors.ts";
import type { Json } from "./json.ts";
import { limiter } from "./limiter.ts";
import type { Node } from "./tree.ts";

export const DEFAULT_ITERATIONS = 25;
export const DEFAULT_SEED = 1;
export const DEFAULT_DESCRIPTIONS = 8;

const DEEPEST_SPLIT = 32;
const FEWEST = 2;

type Vector = Float64Array;

interface Part {
  readonly centre: Vector;
  readonly members: readonly Member[];
}

type Member = number | Part;

export type Describe<T = unknown> = (
  members: readonly Node<T>[],
) => Json | Promise<Json>;

export interface ClusterSettings<T = unknown> {
  readonly nodes: readonly Node<T>[];
  readonly vectors: readonly ArrayLike<number>[];
  readonly groups: number;
  readonly size?: number;
  readonly describe: Describe<T>;
  readonly seed?: number;
  readonly iterations?: number;
  readonly concurrency?: number;
}

function mulberry32(seed: number): () => number {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let mixed = Math.imul(state ^ (state >>> 15), state | 1);
    mixed ^= mixed + Math.imul(mixed ^ (mixed >>> 7), mixed | 61);
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
  };
}

function atLeastTwo(value: number, name: string): number {
  if (positiveInteger(value, name) < FEWEST) {
    throw new DecisionSearchError(
      "configuration",
      `${name} must be ${FEWEST} or more`,
    );
  }
  return value;
}

function vectorsOf(
  vectors: readonly ArrayLike<number>[],
  count: number,
): Vector[] {
  const converted = vectors.map((vector) => Float64Array.from(vector));
  const dimensions = converted[0]?.length ?? 0;
  const regular = converted.every(
    (vector) =>
      vector.length === dimensions &&
      vector.every((value) => Number.isFinite(value)),
  );
  if (converted.length !== count || dimensions === 0 || !regular) {
    throw new DecisionSearchError(
      "configuration",
      "Clustering needs one vector of finite numbers for each node, all of one length",
    );
  }
  return converted;
}

function pick<V>(items: readonly V[], indices: readonly number[]): V[] {
  return indices.flatMap((index) => {
    const item = items[index];
    return item === undefined ? [] : [item];
  });
}

function chunks(indices: readonly number[], length: number): number[][] {
  return Array.from({ length: Math.ceil(indices.length / length) }, (_, at) =>
    indices.slice(at * length, (at + 1) * length),
  );
}

function distance(first: Vector, second: Vector): number {
  let total = 0;
  for (const [index, value] of first.entries()) {
    const difference = value - (second[index] ?? 0);
    total += difference * difference;
  }
  return total;
}

function mean(vectors: readonly Vector[]): Vector {
  const centre = new Float64Array(vectors[0]?.length ?? 0);
  for (const vector of vectors) {
    for (const [index, value] of vector.entries()) {
      centre[index] = (centre[index] ?? 0) + value;
    }
  }
  return centre.map((value) => value / vectors.length);
}

function nearest(point: Vector, centres: readonly Vector[]): number {
  let best = 0;
  let least = Infinity;
  for (const [index, centre] of centres.entries()) {
    const far = distance(point, centre);
    if (far < least) {
      least = far;
      best = index;
    }
  }
  return best;
}

function seeds(
  points: readonly Vector[],
  count: number,
  random: () => number,
): Vector[] {
  const first = points[Math.floor(random() * points.length)];
  if (first === undefined) return [];
  const centres = [first];
  const spread = points.map((point) => distance(point, first));
  for (let chosen = 1; chosen < count; chosen++) {
    const total = spread.reduce((sum, far) => sum + far, 0);
    let target = random() * total;
    const drawn = spread.findIndex((far) => {
      target -= far;
      return target < 0;
    });
    const most = spread.reduce((best, far) => Math.max(best, far), 0);
    const centre = points[drawn === -1 ? spread.indexOf(most) : drawn];
    if (total === 0 || centre === undefined) break;
    centres.push(centre);
    for (const [index, point] of points.entries()) {
      spread[index] = Math.min(spread[index] ?? 0, distance(point, centre));
    }
  }
  return centres;
}

function membersOf<V>(
  items: readonly V[],
  assigned: readonly number[],
  count: number,
): V[][] {
  const members: V[][] = Array.from({ length: count }, () => []);
  for (const [at, item] of items.entries()) {
    members[assigned[at] ?? 0]?.push(item);
  }
  return members;
}

function centresOf(
  points: readonly Vector[],
  assigned: readonly number[],
  previous: readonly Vector[],
): Vector[] {
  const members = membersOf(points, assigned, previous.length);
  return previous.map((centre, cluster) => {
    const own = members[cluster] ?? [];
    return own.length === 0 ? centre : mean(own);
  });
}

function kMeans(
  points: readonly Vector[],
  count: number,
  random: () => number,
  iterations: number,
): number[][] {
  let centres = seeds(points, Math.min(count, points.length), random);
  let assigned = points.map((point) => nearest(point, centres));
  for (let round = 0; round < iterations; round++) {
    centres = centresOf(points, assigned, centres);
    const next = points.map((point) => nearest(point, centres));
    const settled = next.every((cluster, at) => cluster === assigned[at]);
    assigned = next;
    if (settled) break;
  }
  const positions = points.map((_, at) => at);
  return membersOf(positions, assigned, centres.length).filter(
    (members) => members.length > 0,
  );
}

export async function cluster<T = unknown>(
  settings: ClusterSettings<T>,
): Promise<Node<T>[]> {
  const { nodes, describe } = settings;
  const groups = atLeastTwo(settings.groups, "The number of groups");
  const size =
    settings.size === undefined
      ? undefined
      : atLeastTwo(settings.size, "A group's size");
  const iterations = positiveInteger(
    settings.iterations ?? DEFAULT_ITERATIONS,
    "The iterations",
  );
  const vectors = vectorsOf(settings.vectors, nodes.length);
  const random = mulberry32(settings.seed ?? DEFAULT_SEED);
  const run = limiter(
    positiveInteger(
      settings.concurrency ?? DEFAULT_DESCRIPTIONS,
      "The concurrency",
    ),
  );
  const everything = nodes.map((_, index) => index);

  const split = (
    indices: readonly number[],
    count: number,
    depth: number,
  ): number[][] => {
    const clusters =
      depth < DEEPEST_SPLIT
        ? kMeans(pick(vectors, indices), count, random, iterations).map(
            (positions) => pick(indices, positions),
          )
        : [];
    return clusters.length >= FEWEST
      ? clusters
      : chunks(indices, Math.ceil(indices.length / count));
  };

  const arrange = (indices: readonly number[], depth: number): Member[] => {
    if (size === undefined) {
      return split(indices, Math.min(groups, indices.length), depth).map(
        (members): Part => ({ centre: mean(pick(vectors, members)), members }),
      );
    }
    if (indices.length <= size) return [...indices];
    const count = Math.min(groups, Math.ceil(indices.length / size));
    return split(indices, count, depth).map((members): Part => ({
      centre: mean(pick(vectors, members)),
      members: arrange(members, depth + 1),
    }));
  };

  const centreOf = (member: Member): Vector =>
    typeof member === "number"
      ? (vectors[member] ?? new Float64Array())
      : member.centre;

  const build = async (member: Member): Promise<Node<T>[]> => {
    if (typeof member === "number") return pick(nodes, [member]);
    const built = await Promise.all(
      member.members.map(async (inner) => ({
        nodes: await build(inner),
        far: distance(centreOf(inner), member.centre),
      })),
    );
    const typical = built
      .toSorted((first, second) => first.far - second.far)
      .flatMap((entry) => entry.nodes);
    const description = await run(() => Promise.resolve(describe(typical)));
    return [{ description, children: built.flatMap((entry) => entry.nodes) }];
  };

  const built = await Promise.all(arrange(everything, 0).map(build));
  return built.flat();
}
