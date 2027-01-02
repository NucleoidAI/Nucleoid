import type { Grid } from "../src/model.ts";
import { soon, still } from "./motion.ts";
import type { Pose } from "./camera.ts";
import { drawSolid, sheetOf, type Sheet } from "./solid.ts";
import { drawDust } from "./stars.ts";

interface Hold {
  id: number;
  x: number;
  y: number;
  at: number;
  turning: boolean;
  yaw: number;
  pitch: number;
  from: Pose;
}

interface Glide {
  yaw: number;
  pitch: number;
  began: number;
}

const tag = "arc-solid";
const home: Pose = { yaw: -0.3, pitch: 1 };
const lowest = 0.2;
const highest: number = Math.PI / 2;
const turn: number = Math.PI * 2;
const perPixel = 0.0085;
const slack = 4;
const sharpest = 2;
const budget = 10;
const longest = 50;
const riseFor = 520;
const glideFor = 420;
const coast = 260;
const slowest = 0.00004;
const fastest = 0.012;
const pause = 80;
const hush = 400;
const bleedShare = 0.3;
const leastBleed = 8;
const mostBleed = 36;
const drift = 0.16;
const near = 0.001;
const primary = 1;
const prime = 16777619;
const spread = 4096;

const root: HTMLElement = document.documentElement;
const pose: Pose = { ...home };
const shown = new Set<Solid>();
const waiting = new Set<Solid>();
const risen = new WeakSet<Grid>();

let version = 0;
let sky: HTMLCanvasElement | null = null;
let skyContext: CanvasRenderingContext2D | null = null;
let skyShown = false;
let skyStale = false;
let hold: Hold | null = null;
let lead: Solid | null = null;
let spin: Pose | null = null;
let glide: Glide | null = null;
let last = 0;
let quiet = 0;
let away = false;
let report: (turned: boolean) => void = () => undefined;

function modern(): boolean {
  return root.dataset.mode !== "terminal";
}

function sharpness(): number {
  return Math.min(sharpest, Math.max(1, window.devicePixelRatio));
}

function wrapped(angle: number): number {
  return angle - turn * Math.round(angle / turn);
}

function skyPose(aside: number): Pose {
  return {
    yaw: pose.yaw * drift + aside,
    pitch: home.pitch + (pose.pitch - home.pitch) * drift,
  };
}

function asideOf({ rows, columns, cells }: Sheet): number {
  let mixed: number = Math.imul(rows + 1, prime) ^ columns;
  for (const cell of cells) {
    mixed = Math.imul(mixed ^ cell, prime);
  }
  return (((mixed >>> 0) % spread) / spread) * turn;
}

class Solid extends HTMLElement {
  private readonly canvas: HTMLCanvasElement = document.createElement("canvas");
  private context: CanvasRenderingContext2D | null = null;
  private grid: Grid = [];
  private sheet: Sheet = sheetOf([]);
  private wide = 0;
  private high = 0;
  private bleed = 0;
  private aside = 0;
  private born = 0;
  private drawn = -1;

  get stale(): boolean {
    return this.drawn !== version;
  }

  show(grid: Grid, flat: SVGSVGElement, width: number, height: number): void {
    this.grid = grid;
    this.sheet = sheetOf(grid);
    this.aside = asideOf(this.sheet);
    this.wide = width;
    this.high = height;
    this.bleed = Math.round(
      Math.min(
        mostBleed,
        Math.max(leastBleed, Math.min(width, height) * bleedShare),
      ),
    );
    this.style.setProperty("--bleed", `${this.bleed}px`);
    this.setAttribute("role", "img");
    this.setAttribute("aria-label", flat.getAttribute("aria-label") ?? "");
    this.canvas.className = "solid-view";
    this.canvas.setAttribute("aria-hidden", "true");
    this.replaceChildren(flat, this.canvas);
  }

  paint(now: number): boolean {
    const ratio: number = sharpness();
    const width: number = Math.max(
      1,
      Math.round((this.wide + 2 * this.bleed) * ratio),
    );
    const height: number = Math.max(
      1,
      Math.round((this.high + 2 * this.bleed) * ratio),
    );
    if (this.canvas.width !== width || this.canvas.height !== height) {
      this.canvas.width = width;
      this.canvas.height = height;
    }
    this.context ??= this.canvas.getContext("2d");
    if (this.context === null) {
      return false;
    }
    const rise: number = this.rise(now);
    drawSolid(this.context, this.sheet, pose, {
      width,
      height,
      margin: this.bleed * ratio,
      ratio,
      rise,
      sky: skyPose(this.aside),
    });
    this.drawn = version;
    return rise < 1;
  }

  connectedCallback(): void {
    watcher.observe(this.canvas);
    if (modern()) {
      shown.add(this);
      if (this.paint(performance.now())) {
        waiting.add(this);
        again();
      }
    }
  }

  disconnectedCallback(): void {
    watcher.unobserve(this.canvas);
    shown.delete(this);
    waiting.delete(this);
    if (lead === this) {
      lead = null;
    }
    this.canvas.width = 0;
    this.canvas.height = 0;
  }

  private rise(now: number): number {
    if (risen.has(this.grid)) {
      return 1;
    }
    if (still()) {
      risen.add(this.grid);
      return 1;
    }
    if (this.born === 0) {
      this.born = now;
    }
    const share: number = Math.min(1, (now - this.born) / riseFor);
    if (share >= 1) {
      risen.add(this.grid);
    }
    return 1 - (1 - share) ** 3;
  }
}

function paintSky(): void {
  if (sky === null) {
    return;
  }
  const width: number = Math.max(1, sky.clientWidth);
  const height: number = Math.max(1, sky.clientHeight);
  if (sky.width !== width || sky.height !== height) {
    sky.width = width;
    sky.height = height;
  }
  skyContext ??= sky.getContext("2d");
  if (skyContext === null) {
    return;
  }
  skyContext.setTransform(1, 0, 0, 1, 0, 0);
  skyContext.clearRect(0, 0, width, height);
  drawDust(skyContext, skyPose(0), width, height, 1);
}

function mark(): void {
  version += 1;
  for (const solid of shown) {
    waiting.add(solid);
  }
  skyStale = true;
  const turned: boolean =
    Math.abs(wrapped(pose.yaw - home.yaw)) > near ||
    Math.abs(pose.pitch - home.pitch) > near;
  if (turned !== away) {
    away = turned;
    report(turned);
  }
}

function turnTo(yaw: number, pitch: number): void {
  pose.yaw = yaw;
  pose.pitch = Math.min(highest, Math.max(lowest, pitch));
  mark();
}

function advance(now: number): void {
  const elapsed: number = Math.min(longest, now - last);
  last = now;
  if (glide !== null) {
    const share: number = Math.min(1, (now - glide.began) / glideFor);
    const eased: number = 1 - (1 - share) ** 3;
    const { yaw, pitch } = glide;
    if (share >= 1) {
      glide = null;
    }
    turnTo(
      yaw + (home.yaw - yaw) * eased,
      pitch + (home.pitch - pitch) * eased,
    );
  } else if (spin !== null) {
    turnTo(pose.yaw + spin.yaw * elapsed, pose.pitch + spin.pitch * elapsed);
    const kept: number = Math.exp(-elapsed / coast);
    spin.yaw *= kept;
    spin.pitch *= pose.pitch === lowest || pose.pitch === highest ? 0 : kept;
    if (Math.hypot(spin.yaw, spin.pitch) < slowest) {
      spin = null;
    }
  }
}

function frame(): void {
  const now: number = performance.now();
  advance(now);
  if (skyStale && skyShown) {
    paintSky();
  }
  skyStale = false;
  const rising: Solid[] = [];
  if (lead !== null && waiting.delete(lead) && lead.paint(now)) {
    rising.push(lead);
  }
  for (const solid of waiting) {
    waiting.delete(solid);
    if (solid.paint(now)) {
      rising.push(solid);
    }
    if (performance.now() - now > budget) {
      break;
    }
  }
  for (const solid of rising) {
    waiting.add(solid);
  }
  if (waiting.size > 0 || spin !== null || glide !== null) {
    again();
  }
}

const again: () => void = soon(frame);

const watcher = new IntersectionObserver(
  (entries: IntersectionObserverEntry[]) => {
    for (const { target, isIntersecting } of entries) {
      const solid: Element | null = target.parentElement;
      if (target === sky) {
        skyShown = isIntersecting;
        skyStale = isIntersecting;
      } else if (!(solid instanceof Solid) || !solid.isConnected) {
        continue;
      } else if (!isIntersecting) {
        shown.delete(solid);
        waiting.delete(solid);
      } else {
        shown.add(solid);
        if (solid.stale) {
          waiting.add(solid);
        }
      }
    }
    again();
  },
);

function hit(x: number, y: number): Solid | null {
  const top: Element | null = document.elementFromPoint(x, y);
  const nearest: Element | null = top?.closest(tag) ?? null;
  if (nearest instanceof Solid) {
    return nearest;
  }
  if (top instanceof HTMLButtonElement) {
    for (const node of top.querySelectorAll(tag)) {
      const { left, right, top: upper, bottom } = node.getBoundingClientRect();
      if (
        node instanceof Solid &&
        x >= left &&
        x < right &&
        y >= upper &&
        y < bottom
      ) {
        return node;
      }
    }
  }
  return null;
}

function capture(id: number): void {
  try {
    root.setPointerCapture(id);
  } catch {
    return;
  }
}

function drop(): void {
  if (hold?.turning) {
    delete root.dataset.turning;
    if (root.hasPointerCapture(hold.id)) {
      root.releasePointerCapture(hold.id);
    }
  }
  hold = null;
}

function pressed(event: PointerEvent): void {
  if (!modern() || !event.isPrimary || event.button !== 0) {
    return;
  }
  const solid: Solid | null = hit(event.clientX, event.clientY);
  if (solid === null) {
    return;
  }
  drop();
  hold = {
    id: event.pointerId,
    x: event.clientX,
    y: event.clientY,
    at: event.timeStamp,
    turning: false,
    yaw: 0,
    pitch: 0,
    from: { ...pose },
  };
  lead = solid;
  spin = null;
  glide = null;
  quiet = 0;
}

function moved(event: PointerEvent): void {
  if (hold?.id !== event.pointerId) {
    return;
  }
  if ((event.buttons & primary) === 0) {
    drop();
    return;
  }
  const byX: number = event.clientX - hold.x;
  const byY: number = event.clientY - hold.y;
  if (!hold.turning) {
    if (Math.hypot(byX, byY) < slack) {
      return;
    }
    hold.turning = true;
    root.dataset.turning = "";
    capture(hold.id);
  } else {
    const elapsed: number = Math.max(1, event.timeStamp - hold.at);
    const byYaw: number = -byX * perPixel;
    const byPitch: number = byY * perPixel;
    hold.yaw = (hold.yaw + byYaw / elapsed) / 2;
    hold.pitch = (hold.pitch + byPitch / elapsed) / 2;
    turnTo(pose.yaw + byYaw, pose.pitch + byPitch);
    again();
  }
  hold.x = event.clientX;
  hold.y = event.clientY;
  hold.at = event.timeStamp;
}

function released(event: PointerEvent): void {
  if (hold?.id !== event.pointerId) {
    return;
  }
  const { turning, yaw, pitch, at, from } = hold;
  drop();
  if (!turning) {
    return;
  }
  if (event.type === "pointercancel") {
    turnTo(from.yaw, from.pitch);
    again();
    return;
  }
  quiet = event.timeStamp + hush;
  const speed: number = Math.hypot(yaw, pitch);
  if (!still() && event.timeStamp - at < pause && speed > slowest) {
    const share: number = Math.min(1, fastest / speed);
    spin = { yaw: yaw * share, pitch: pitch * share };
    last = performance.now();
    again();
  }
}

function clicked(event: MouseEvent): void {
  if (event.timeStamp < quiet) {
    quiet = 0;
    event.preventDefault();
    event.stopPropagation();
  }
}

function doubled(event: MouseEvent): void {
  if (modern() && hit(event.clientX, event.clientY) !== null) {
    goHome();
  }
}

customElements.define(tag, Solid);

export function solid(
  grid: Grid,
  flat: SVGSVGElement,
  width: number,
  height: number,
): HTMLElement {
  const node: HTMLElement = document.createElement(tag);
  if (node instanceof Solid) {
    node.show(grid, flat, width, height);
  } else {
    node.append(flat);
  }
  return node;
}

export function goHome(): void {
  spin = null;
  if (still()) {
    glide = null;
    turnTo(home.yaw, home.pitch);
  } else {
    glide = {
      yaw: home.yaw + wrapped(pose.yaw - home.yaw),
      pitch: pose.pitch,
      began: performance.now(),
    };
  }
  again();
}

export function openSpace(
  canvas: HTMLCanvasElement,
  onTurn: (turned: boolean) => void,
): void {
  sky = canvas;
  report = onTurn;
  watcher.observe(canvas);
  document.addEventListener("pointerdown", pressed, true);
  document.addEventListener("pointermove", moved, true);
  document.addEventListener("pointerup", released, true);
  document.addEventListener("pointercancel", released, true);
  document.addEventListener("click", clicked, true);
  document.addEventListener("dblclick", doubled, true);
  window.addEventListener("blur", drop);
  window.addEventListener("resize", () => {
    mark();
    again();
  });
  if (modern()) {
    skyShown = true;
    paintSky();
  }
}
