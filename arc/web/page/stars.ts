import { basisOf, type Basis, type Pose } from "./camera.ts";

interface Style {
  color: string;
  size: number;
  share: number;
}

type Level = readonly [opacity: number, size: number, share: number];
type Tint = readonly [color: string, share: number];

const count = 15000;
const seed = 20270102;
const far = 1200;
const close = 520;
const nearest = 0.08;
const bandShare = 0.36;
const bandSpread = 0.17;
const bandTilt = 1.05;
const turn: number = Math.PI * 2;

const tints: readonly Tint[] = [
  ["214 222 255", 0.6],
  ["255 228 200", 0.18],
  ["168 196 255", 0.22],
];

const faint: readonly Level[] = [
  [0.12, 1, 0.4],
  [0.2, 1, 0.27],
  [0.3, 1.1, 0.16],
];

const vivid: readonly Level[] = [
  [0.5, 1.3, 0.1],
  [0.72, 1.6, 0.05],
  [0.95, 2, 0.02],
];

const styles: readonly Style[] = [...faint, ...vivid].flatMap(
  ([opacity, size, share]: Level) =>
    tints.map(([tint, part]: Tint) => ({
      color: `rgb(${tint} / ${opacity})`,
      size,
      share: share * part,
    })),
);

const dustStyles: number = faint.length * tints.length;
const totals: readonly number[] = styles.map(({ share }: Style) =>
  Math.round(count * share),
);
const starts: readonly number[] = totals.map((_, kind: number) =>
  totals.slice(0, kind).reduce((all: number, total: number) => all + total, 0),
);
const sum: number = totals.reduce(
  (all: number, total: number) => all + total,
  0,
);
const xs = new Float32Array(sum);
const ys = new Float32Array(sum);
const zs = new Float32Array(sum);

function randomFrom(start: number): () => number {
  let state: number = start >>> 0;
  return (): number => {
    state = (state + 0x6d2b79f5) >>> 0;
    let mixed: number = Math.imul(state ^ (state >>> 15), state | 1);
    mixed ^= mixed + Math.imul(mixed ^ (mixed >>> 7), mixed | 61);
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
  };
}

function scatter(): void {
  const random: () => number = randomFrom(seed);
  const sinTilt: number = Math.sin(bandTilt);
  const cosTilt: number = Math.cos(bandTilt);
  for (let star = 0; star < sum; star += 1) {
    const around: number = random() * turn;
    const banded: boolean = random() < bandShare;
    const height: number = banded
      ? Math.sin((random() + random() + random() - 1.5) * bandSpread * 2)
      : random() * 2 - 1;
    const flat: number = Math.sqrt(Math.max(0, 1 - height * height));
    const x: number = Math.cos(around) * flat;
    const z: number = Math.sin(around) * flat;
    xs[star] = x;
    ys[star] = height * cosTilt - z * sinTilt;
    zs[star] = height * sinTilt + z * cosTilt;
  }
}

function draw(
  context: CanvasRenderingContext2D,
  pose: Pose,
  width: number,
  height: number,
  ratio: number,
  focal: number,
  from: number,
  to: number,
): void {
  const { rightX, rightZ, upX, upY, upZ, eyeX, eyeY, eyeZ }: Basis =
    basisOf(pose);
  const centerX: number = width / 2;
  const centerY: number = height / 2;
  for (let kind: number = from; kind < to; kind += 1) {
    const { color, size } = styles[kind];
    const side: number = size * ratio;
    const end: number = starts[kind] + totals[kind];
    context.fillStyle = color;
    for (let star: number = starts[kind]; star < end; star += 1) {
      const x: number = xs[star];
      const y: number = ys[star];
      const z: number = zs[star];
      const depth: number = -(x * eyeX + y * eyeY + z * eyeZ);
      if (depth < nearest) {
        continue;
      }
      const left: number =
        centerX + (focal * (x * rightX + z * rightZ)) / depth;
      if (left < -side || left > width) {
        continue;
      }
      const top: number =
        centerY - (focal * (x * upX + y * upY + z * upZ)) / depth;
      if (top < -side || top > height) {
        continue;
      }
      context.fillRect(left, top, side, side);
    }
  }
}

scatter();

export function drawDust(
  context: CanvasRenderingContext2D,
  pose: Pose,
  width: number,
  height: number,
  ratio: number,
): void {
  draw(context, pose, width, height, ratio, far * ratio, 0, dustStyles);
}

export function drawBright(
  context: CanvasRenderingContext2D,
  pose: Pose,
  width: number,
  height: number,
  ratio: number,
): void {
  draw(
    context,
    pose,
    width,
    height,
    ratio,
    close * ratio,
    dustStyles,
    styles.length,
  );
}
