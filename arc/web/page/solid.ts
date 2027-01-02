import type { Grid } from "../src/model.ts";
import { basisOf, type Basis, type Pose } from "./camera.ts";
import { palette, type Rgb } from "./palette.ts";
import { drawBright } from "./stars.ts";

export interface Sheet {
  rows: number;
  columns: number;
  cells: Uint8Array;
}

export interface View extends Basis {
  focal: number;
  distance: number;
  left: number;
  top: number;
}

export interface Stage {
  width: number;
  height: number;
  margin: number;
  ratio: number;
  rise: number;
  sky: Pose;
}

export const tall = 0.6;
export const thick = 0.24;

const reach = 2.4;
const halvings = 20;
const padding = 3;
const tightest = 0.12;
const ruledFrom = 5;
const closest = 0.08;
const feathered = 0.16;
const fewestRings = 3;
const mostRings = 9;
const ringShare = 0.5;
const brightest = 0.2;
const falling = 1.6;
const flat = 0.001;
const lap = 1;
const half = 0.5;
const overscan = 2;
const sparsest = 9;
const corners = 8;
const west = 0;
const east = 1;
const north = 2;
const south = 3;

const shades: readonly number[] = [0.74, 0.42, 0.34, 0.56];
const slab: Rgb = [46, 52, 78];
const ruleStyle = "rgb(255 255 255 / 0.24)";
const edgeStyle = "rgb(255 255 255 / 0.3)";
const clear = "rgb(0 0 0 / 0)";
const solid = "rgb(0 0 0)";

function tinted([red, green, blue]: Rgb, share: number): string {
  return `rgb(${Math.round(red * share)} ${Math.round(green * share)} ${Math.round(blue * share)})`;
}

const tops: readonly string[] = palette.map((color: Rgb) => tinted(color, 1));
const walls: readonly (readonly string[])[] = shades.map((share: number) =>
  palette.map((color: Rgb) => tinted(color, share)),
);
const slabWalls: readonly string[] = shades.map((share: number) =>
  tinted(slab, share),
);
const ringStyles = new Map<number, string[]>();

const acrosses = new Float64Array(corners);
const aboves = new Float64Array(corners);
const towards = new Float64Array(corners);

let ground = new Float32Array(0);
let roof = new Float32Array(0);
let castX = 0;
let castY = 0;
let fieldWidth = 0;
let fieldHeight = 0;

export function sheetOf(grid: Grid): Sheet {
  const rows: number = grid.length;
  const columns: number = Math.max(
    0,
    ...grid.map((row: number[]) => row.length),
  );
  const cells = new Uint8Array(rows * columns);
  for (const [y, row] of grid.entries()) {
    for (const [x, value] of row.entries()) {
      cells[y * columns + x] =
        Number.isInteger(value) && value > 0 && value < palette.length
          ? value
          : 0;
    }
  }
  return { rows, columns, cells };
}

function spans(view: View, distance: number): [number, number, number, number] {
  let left = Infinity;
  let right = -Infinity;
  let top = Infinity;
  let bottom = -Infinity;
  for (let corner = 0; corner < corners; corner += 1) {
    const scale: number = view.focal / (distance - towards[corner]);
    const x: number = acrosses[corner] * scale;
    const y: number = -aboves[corner] * scale;
    left = Math.min(left, x);
    right = Math.max(right, x);
    top = Math.min(top, y);
    bottom = Math.max(bottom, y);
  }
  return [left, right, top, bottom];
}

export function viewOf(
  { rows, columns }: Sheet,
  pose: Pose,
  width: number,
  height: number,
  pad: number,
): View {
  const view: View = {
    ...basisOf(pose),
    focal: reach * Math.max(width, height),
    distance: 1,
    left: width / 2,
    top: height / 2,
  };
  const roomX: number = Math.max(1, width - 2 * pad);
  const roomY: number = Math.max(1, height - 2 * pad);
  let low = -Infinity;
  let high = 0;
  for (let corner = 0; corner < corners; corner += 1) {
    const x: number = ((corner & 1) === 0 ? -columns : columns) / 2;
    const y: number = (corner & 2) === 0 ? -thick : tall;
    const z: number = ((corner & 4) === 0 ? -rows : rows) / 2;
    const across: number = x * view.rightX + z * view.rightZ;
    const above: number = x * view.upX + y * view.upY + z * view.upZ;
    const toward: number = x * view.eyeX + y * view.eyeY + z * view.eyeZ;
    acrosses[corner] = across;
    aboves[corner] = above;
    towards[corner] = toward;
    low = Math.max(low, toward);
    high = Math.max(
      high,
      toward +
        view.focal *
          Math.max(
            Math.abs(across) / (roomX / 2),
            Math.abs(above) / (roomY / 2),
          ),
    );
  }
  for (let step = 0; step < halvings; step += 1) {
    const middle: number = (low + high) / 2;
    const [left, right, top, bottom] = spans(view, middle);
    if (right - left <= roomX && bottom - top <= roomY) {
      high = middle;
    } else {
      low = middle;
    }
  }
  const [left, right, top, bottom] = spans(view, high);
  view.distance = high;
  view.left = (width - left - right) / 2;
  view.top = (height - top - bottom) / 2;
  return view;
}

function cast(view: View, x: number, y: number, z: number): void {
  const scale: number =
    view.focal /
    (view.distance - (x * view.eyeX + y * view.eyeY + z * view.eyeZ));
  castX = view.left + (x * view.rightX + z * view.rightZ) * scale;
  castY = view.top - (x * view.upX + y * view.upY + z * view.upZ) * scale;
}

function line(
  context: CanvasRenderingContext2D,
  fromX: number,
  fromY: number,
  toX: number,
  toY: number,
): void {
  context.beginPath();
  context.moveTo(fromX, fromY);
  context.lineTo(toX, toY);
  context.stroke();
}

function trace(
  context: CanvasRenderingContext2D,
  view: View,
  fromX: number,
  fromZ: number,
  toX: number,
  toZ: number,
): void {
  const least: number = view.distance * closest;
  const first: number = view.distance - (fromX * view.eyeX + fromZ * view.eyeZ);
  const second: number = view.distance - (toX * view.eyeX + toZ * view.eyeZ);
  if (first < least && second < least) {
    return;
  }
  let startX: number = fromX;
  let startZ: number = fromZ;
  let endX: number = toX;
  let endZ: number = toZ;
  if (first < least) {
    const share: number = (least - first) / (second - first);
    startX = fromX + (toX - fromX) * share;
    startZ = fromZ + (toZ - fromZ) * share;
  } else if (second < least) {
    const share: number = (least - second) / (first - second);
    endX = toX + (fromX - toX) * share;
    endZ = toZ + (fromZ - toZ) * share;
  }
  cast(view, startX, 0, startZ);
  const x: number = castX;
  const y: number = castY;
  cast(view, endX, 0, endZ);
  if (
    Math.max(x, castX) < -overscan ||
    Math.min(x, castX) > fieldWidth + overscan ||
    Math.max(y, castY) < -overscan ||
    Math.min(y, castY) > fieldHeight + overscan
  ) {
    return;
  }
  line(context, x, y, castX, castY);
}

function ringsOf(count: number): string[] {
  const known: string[] | undefined = ringStyles.get(count);
  if (known) {
    return known;
  }
  const styles: string[] = Array.from(
    { length: count },
    (_, ring: number) =>
      `rgb(150 162 255 / ${(brightest * (1 - ring / count) ** falling).toFixed(3)})`,
  );
  ringStyles.set(count, styles);
  return styles;
}

function stops(size: number, bands: number, stride: number): number[] {
  const list: number[] = [];
  for (let band: number = bands; band >= 1; band -= 1) {
    list.push(-size / 2 - band * stride);
  }
  for (let at = 0; at < size; at += stride) {
    list.push(-size / 2 + at);
  }
  list.push(size / 2);
  for (let band = 1; band <= bands; band += 1) {
    list.push(size / 2 + band * stride);
  }
  return list;
}

function lattice(
  context: CanvasRenderingContext2D,
  view: View,
  { rows, columns }: Sheet,
  stride: number,
): void {
  const rings: number = Math.min(
    mostRings,
    Math.max(
      fewestRings,
      Math.ceil(Math.max(rows, columns) * ringShare) + fewestRings - 1,
    ),
  );
  const bands: number = Math.ceil(rings / stride);
  const styles: string[] = ringsOf(bands);
  const xs: number[] = stops(columns, bands, stride);
  const zs: number[] = stops(rows, bands, stride);
  for (let band = 1; band <= bands; band += 1) {
    const left: number = -columns / 2 - band * stride;
    const right: number = columns / 2 + band * stride;
    const back: number = -rows / 2 - band * stride;
    const front: number = rows / 2 + band * stride;
    context.strokeStyle = styles[band - 1];
    trace(context, view, left, back, right, back);
    trace(context, view, left, front, right, front);
    trace(context, view, left, back, left, front);
    trace(context, view, right, back, right, front);
    for (const x of xs) {
      if (x > left && x < right) {
        trace(context, view, x, back, x, back + stride);
        trace(context, view, x, front - stride, x, front);
      }
    }
    for (const z of zs) {
      if (z > back && z < front) {
        trace(context, view, left, z, left + stride, z);
        trace(context, view, right - stride, z, right, z);
      }
    }
  }
}

function feather(
  context: CanvasRenderingContext2D,
  width: number,
  height: number,
): void {
  context.globalCompositeOperation = "destination-in";
  for (const gradient of [
    context.createLinearGradient(0, 0, width, 0),
    context.createLinearGradient(0, 0, 0, height),
  ]) {
    gradient.addColorStop(0, clear);
    gradient.addColorStop(feathered, solid);
    gradient.addColorStop(1 - feathered, solid);
    gradient.addColorStop(1, clear);
    context.fillStyle = gradient;
    context.fillRect(0, 0, width, height);
  }
  context.globalCompositeOperation = "source-over";
}

function panel(
  context: CanvasRenderingContext2D,
  view: View,
  fromX: number,
  fromZ: number,
  toX: number,
  toZ: number,
  low: number,
  high: number,
): void {
  context.beginPath();
  cast(view, fromX, low, fromZ);
  context.moveTo(castX, castY);
  cast(view, toX, low, toZ);
  context.lineTo(castX, castY);
  cast(view, toX, high, toZ);
  context.lineTo(castX, castY);
  cast(view, fromX, high, fromZ);
  context.lineTo(castX, castY);
  context.closePath();
  context.fill();
}

function plate(
  context: CanvasRenderingContext2D,
  view: View,
  { rows, columns }: Sheet,
  eyeColumn: number,
  eyeRow: number,
  ruled: boolean,
): void {
  const left: number = -columns / 2;
  const right: number = columns / 2;
  const back: number = -rows / 2;
  const front: number = rows / 2;
  if (eyeColumn < 0) {
    context.fillStyle = slabWalls[west];
    panel(context, view, left, back, left, front, -thick, 0);
  } else if (eyeColumn > columns) {
    context.fillStyle = slabWalls[east];
    panel(context, view, right, back, right, front, -thick, 0);
  }
  if (eyeRow < 0) {
    context.fillStyle = slabWalls[north];
    panel(context, view, left, back, right, back, -thick, 0);
  } else if (eyeRow > rows) {
    context.fillStyle = slabWalls[south];
    panel(context, view, left, front, right, front, -thick, 0);
  }
  const span: number = columns + 1;
  const edge = (
    fromRow: number,
    fromColumn: number,
    toRow: number,
    toColumn: number,
  ): void => {
    const from: number = (fromRow * span + fromColumn) * 2;
    const to: number = (toRow * span + toColumn) * 2;
    line(context, ground[from], ground[from + 1], ground[to], ground[to + 1]);
  };
  const last: number = rows * span * 2;
  context.beginPath();
  context.moveTo(ground[0], ground[1]);
  context.lineTo(ground[columns * 2], ground[columns * 2 + 1]);
  context.lineTo(ground[last + columns * 2], ground[last + columns * 2 + 1]);
  context.lineTo(ground[last], ground[last + 1]);
  context.closePath();
  context.fillStyle = tops[0];
  context.fill();
  context.strokeStyle = ruled ? ruleStyle : edgeStyle;
  const rowStep: number = ruled ? 1 : rows;
  const columnStep: number = ruled ? 1 : columns;
  for (let row = 0; row <= rows; row += rowStep) {
    edge(row, 0, row, columns);
  }
  for (let column = 0; column <= columns; column += columnStep) {
    edge(0, column, rows, column);
  }
}

function orderOf(count: number, eye: number): number[] {
  const before: number = Math.min(count, Math.max(0, Math.floor(eye)));
  const after: number = Math.min(count, Math.max(0, Math.ceil(eye)));
  const order: number[] = [];
  for (let index = 0; index < before; index += 1) {
    order.push(index);
  }
  for (let index: number = count - 1; index >= after; index -= 1) {
    order.push(index);
  }
  for (let index: number = before; index < after; index += 1) {
    order.push(index);
  }
  return order;
}

function blocks(
  context: CanvasRenderingContext2D,
  view: View,
  { rows, columns, cells }: Sheet,
  eyeColumn: number,
  eyeRow: number,
  lift: number,
): void {
  const halfX: number = columns / 2;
  const halfZ: number = rows / 2;
  const across: number[] = orderOf(columns, eyeColumn);
  for (const row of orderOf(rows, eyeRow)) {
    const facing: number = eyeRow > row + 1 ? 1 : eyeRow < row ? -1 : 0;
    const beyond: number = row + facing;
    const open: boolean = beyond < 0 || beyond >= rows;
    const z: number = (facing > 0 ? row + 1 : row) - halfZ;
    let color = 0;
    let from = 0;
    let to = 0;
    const flush = (): void => {
      if (color !== 0) {
        context.fillStyle = walls[facing > 0 ? south : north][color];
        panel(context, view, from - halfX, z, to - halfX, z, 0, lift);
        color = 0;
      }
    };
    for (const column of across) {
      const value: number = cells[row * columns + column];
      const bare: boolean =
        value !== 0 &&
        facing !== 0 &&
        (open || cells[beyond * columns + column] === 0);
      if (
        color !== 0 &&
        !(bare && value === color && (column === to || column + 1 === from))
      ) {
        flush();
      }
      if (bare) {
        if (color === 0) {
          color = value;
          from = column;
          to = column + 1;
        } else {
          from = Math.min(from, column);
          to = Math.max(to, column + 1);
        }
      }
      if (value === 0) {
        continue;
      }
      const sideways: number =
        eyeColumn > column + 1 ? 1 : eyeColumn < column ? -1 : 0;
      const beside: number = column + sideways;
      if (
        sideways !== 0 &&
        (beside < 0 || beside >= columns || cells[row * columns + beside] === 0)
      ) {
        flush();
        const x: number = (sideways > 0 ? column + 1 : column) - halfX;
        context.fillStyle = walls[sideways > 0 ? east : west][value];
        panel(context, view, x, row - halfZ, x, row + 1 - halfZ, 0, lift);
      }
    }
    flush();
  }
}

function grown(
  fromX: number,
  fromY: number,
  toX: number,
  toY: number,
  alongX: number,
  alongY: number,
  most: number,
): number {
  const area: number = Math.abs(
    alongX * (toY - fromY) - alongY * (toX - fromX),
  );
  const length: number = Math.hypot(alongX, alongY);
  return area > flat * length ? Math.min(most, (lap * length) / area) : most;
}

function tile(
  context: CanvasRenderingContext2D,
  a: number,
  b: number,
  c: number,
  d: number,
  cells: number,
  under: boolean,
  beside: boolean,
): void {
  const ax: number = roof[a];
  const ay: number = roof[a + 1];
  let bx: number = roof[b];
  let by: number = roof[b + 1];
  let cx: number = roof[c];
  let cy: number = roof[c + 1];
  let dx: number = roof[d];
  let dy: number = roof[d + 1];
  if (under) {
    const left: number = grown(ax, ay, dx, dy, cx - dx, cy - dy, half);
    const right: number = grown(bx, by, cx, cy, cx - dx, cy - dy, half);
    dx += (dx - ax) * left;
    dy += (dy - ay) * left;
    cx += (cx - bx) * right;
    cy += (cy - by) * right;
  }
  if (beside) {
    const most: number = half / cells;
    const upper: number = grown(ax, ay, bx, by, cx - bx, cy - by, most);
    const lower: number = grown(dx, dy, cx, cy, cx - bx, cy - by, most);
    bx += (bx - ax) * upper;
    by += (by - ay) * upper;
    cx += (cx - dx) * lower;
    cy += (cy - dy) * lower;
  }
  context.beginPath();
  context.moveTo(ax, ay);
  context.lineTo(bx, by);
  context.lineTo(cx, cy);
  context.lineTo(dx, dy);
  context.closePath();
  context.fill();
}

function covers(
  context: CanvasRenderingContext2D,
  { rows, columns, cells }: Sheet,
  ruled: boolean,
): void {
  const span: number = columns + 1;
  const corner = (row: number, column: number): number =>
    (row * span + column) * 2;
  const filled = (row: number, column: number): boolean =>
    row >= 0 &&
    row < rows &&
    column >= 0 &&
    column < columns &&
    cells[row * columns + column] !== 0;
  for (let row = 0; row < rows; row += 1) {
    let column = 0;
    while (column < columns) {
      const value: number = cells[row * columns + column];
      if (value === 0) {
        column += 1;
        continue;
      }
      const under: boolean = filled(row + 1, column);
      let end: number = column + 1;
      while (
        end < columns &&
        cells[row * columns + end] === value &&
        filled(row + 1, end) === under
      ) {
        end += 1;
      }
      context.fillStyle = tops[value];
      tile(
        context,
        corner(row, column),
        corner(row, end),
        corner(row + 1, end),
        corner(row + 1, column),
        end - column,
        under,
        filled(row, end),
      );
      column = end;
    }
  }
  if (!ruled) {
    return;
  }
  const rule = (from: number, to: number): void => {
    line(context, roof[from], roof[from + 1], roof[to], roof[to + 1]);
  };
  context.strokeStyle = ruleStyle;
  for (let row = 0; row <= rows; row += 1) {
    let column = 0;
    while (column < columns) {
      if (!filled(row - 1, column) && !filled(row, column)) {
        column += 1;
        continue;
      }
      let end: number = column + 1;
      while (end < columns && (filled(row - 1, end) || filled(row, end))) {
        end += 1;
      }
      rule(corner(row, column), corner(row, end));
      column = end;
    }
  }
  for (let column = 0; column <= columns; column += 1) {
    let row = 0;
    while (row < rows) {
      if (!filled(row, column - 1) && !filled(row, column)) {
        row += 1;
        continue;
      }
      let end: number = row + 1;
      while (end < rows && (filled(end, column - 1) || filled(end, column))) {
        end += 1;
      }
      rule(corner(row, column), corner(end, column));
      row = end;
    }
  }
}

export function drawSolid(
  context: CanvasRenderingContext2D,
  sheet: Sheet,
  pose: Pose,
  { width, height, margin, ratio, rise, sky }: Stage,
): void {
  context.setTransform(1, 0, 0, 1, 0, 0);
  context.globalCompositeOperation = "source-over";
  context.clearRect(0, 0, width, height);
  const { rows, columns } = sheet;
  if (rows === 0 || columns === 0) {
    return;
  }
  const room: number = Math.min(width, height) - 2 * margin;
  const view: View = viewOf(
    sheet,
    pose,
    width,
    height,
    margin + Math.min(padding * ratio, room * tightest),
  );
  const lift: number = tall * Math.max(0, rise);
  const span: number = columns + 1;
  const count: number = (rows + 1) * span * 2;
  if (ground.length < count) {
    ground = new Float32Array(count);
    roof = new Float32Array(count);
  }
  for (let row = 0; row <= rows; row += 1) {
    for (let column = 0; column <= columns; column += 1) {
      const at: number = (row * span + column) * 2;
      cast(view, column - columns / 2, 0, row - rows / 2);
      ground[at] = castX;
      ground[at + 1] = castY;
      cast(view, column - columns / 2, lift, row - rows / 2);
      roof[at] = castX;
      roof[at + 1] = castY;
    }
  }
  const eyeColumn: number = view.eyeX * view.distance + columns / 2;
  const eyeRow: number = view.eyeZ * view.distance + rows / 2;
  const ruled: boolean = view.focal / view.distance >= ruledFrom * ratio;
  const flatCell: number =
    Math.min((width - 2 * margin) / columns, (height - 2 * margin) / rows) /
    ratio;
  fieldWidth = width;
  fieldHeight = height;
  context.lineWidth = ratio;
  context.lineJoin = "round";
  context.lineCap = "butt";
  drawBright(context, sky, width, height, ratio);
  lattice(
    context,
    view,
    sheet,
    Math.max(1, Math.ceil(sparsest / Math.max(flat, flatCell))),
  );
  feather(context, width, height);
  plate(context, view, sheet, eyeColumn, eyeRow, ruled);
  if (lift > flat) {
    blocks(context, view, sheet, eyeColumn, eyeRow, lift);
  }
  if (view.eyeY * view.distance > lift) {
    covers(context, sheet, ruled);
  }
}
