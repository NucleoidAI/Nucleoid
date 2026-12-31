import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import * as pdf from "../../../arc/static/src/lib/pdf";

type Color = [number, number, number];
type Style = { font: string; size: number; color: Color };
type Segment = [number, number, number, number];
type Sign = "+" | "-" | " ";
type Kind = "user" | "command" | "agent";
type Lane = { name: string; kind: Kind; role: string };
type Step = { from: string; to: string; text: string; when?: string };
type Flow = { lanes: Lane[]; steps: Step[] };
type Marked<T> = { sign: Sign; item: T };
type Proposal = {
  title: string;
  why: string[];
  effect: string[];
  files: string[];
  before: Flow;
  after: Flow;
};
type Shape = "text" | "text?" | [Shape] | { [field: string]: Shape };

const usage = "Usage: flow-diff.ts <proposal.json> <output.pdf>";
const flow_shape: Shape = {
  lanes: [{ name: "text", kind: "text", role: "text" }],
  steps: [{ from: "text", to: "text", text: "text", when: "text?" }],
};
const proposal_shape: Shape = {
  title: "text",
  why: ["text"],
  effect: ["text"],
  files: ["text"],
  before: flow_shape,
  after: flow_shape,
};
const legend = [
  "Green with + is new, red with – goes away. An arrow hands something over, and a square is work that one does alone.",
  "This is a proposal. Nothing has been changed for it, and nothing will be without your permission.",
];
const configuration = resolve(__dirname, "../..");
const kinds: Kind[] = ["user", "command", "agent"];
const replacements = new Map([
  ["‘", "'"],
  ["’", "'"],
  ["“", '"'],
  ["”", '"'],
  ["…", "..."],
  ["→", "->"],
  ["−", "-"],
  [" ", " "],
]);
const drawable = /^[\x20-\x7e•–—·×]*$/;
const break_points = /(?<= )|(?<=\w[-/\\#])(?=\w)/;

const margin = 40;
const sign_width = 16;
const number_width = 22;
const text_width = 300;
const lane_width = 88;
const lanes_left = margin + sign_width + number_width + text_width + 14;
const least_width = 792;
const aspect = 612 / 792;
const line_height = 12;
const head = 6;

const ink: Color = [30, 34, 40];
const muted: Color = [105, 112, 122];
const rule: Color = [205, 210, 216];
const band: Color = [238, 241, 245];
const line_colors: Record<Sign, Color> = {
  " ": ink,
  "+": [21, 118, 58],
  "-": [186, 32, 32],
};
const tints: Record<Sign, Color> = {
  " ": [255, 255, 255],
  "+": [226, 244, 232],
  "-": [252, 230, 229],
};
const labels: Record<Sign, string> = { " ": "", "+": "+", "-": "–" };
const heading: Style = { font: "sans_bold", size: 13, color: ink };
const body: Style = { font: "sans", size: 9.5, color: ink };
const strong: Style = { font: "sans_bold", size: 9.5, color: ink };
const note: Style = { font: "sans", size: 8.5, color: muted };
const lane_name: Style = { font: "sans_bold", size: 8.5, color: ink };

function clean(text: string): string {
  const result = Array.from(
    text,
    (character) => replacements.get(character) ?? character
  ).join("");
  if (!drawable.test(result)) {
    throw new Error(`The PDF has no glyph for a character of "${text}"`);
  }
  return result;
}

function diff<T>(before: T[], after: T[], key: (item: T) => string) {
  const same = (i: number, j: number) => key(before[i]) === key(after[j]);
  const lengths = Array.from({ length: before.length + 1 }, () =>
    new Array<number>(after.length + 1).fill(0)
  );
  for (let i = before.length - 1; i >= 0; i--) {
    for (let j = after.length - 1; j >= 0; j--) {
      lengths[i][j] = same(i, j)
        ? lengths[i + 1][j + 1] + 1
        : Math.max(lengths[i + 1][j], lengths[i][j + 1]);
    }
  }
  const marked: Marked<T>[] = [];
  let i = 0;
  let j = 0;
  while (i < before.length || j < after.length) {
    if (i < before.length && j < after.length && same(i, j)) {
      marked.push({ sign: " ", item: after[j] });
      i++;
      j++;
    } else if (
      j === after.length ||
      (i < before.length && lengths[i + 1][j] >= lengths[i][j + 1])
    ) {
      marked.push({ sign: "-", item: before[i++] });
    } else {
      marked.push({ sign: "+", item: after[j++] });
    }
  }
  return marked;
}

function merge_lanes(before: Lane[], after: Lane[]): Marked<Lane>[] {
  const former = new Set(before.map(({ name }) => name));
  const kept = new Set(after.map(({ name }) => name));
  const merged = before.map(
    (item): Marked<Lane> => ({ sign: kept.has(item.name) ? " " : "-", item })
  );
  after.forEach((item, index) => {
    if (!former.has(item.name)) {
      const previous = after[index - 1]?.name;
      const place = merged.findIndex((lane) => lane.item.name === previous);
      merged.splice(place + 1, 0, { sign: "+", item });
    }
  });
  return merged;
}

function compare_roles(before: Lane[], after: Lane[]): Marked<Lane>[] {
  return merge_lanes(before, after).flatMap((lane): Marked<Lane>[] => {
    const next = after.find(({ name }) => name === lane.item.name);
    return lane.sign === " " && next && next.role !== lane.item.role
      ? [
          { sign: "-", item: lane.item },
          { sign: "+", item: next },
        ]
      : [lane];
  });
}

function step_key({ from, to, text, when }: Step): string {
  return JSON.stringify([from, to, text, when ?? ""]);
}

function source_of({ name, kind }: Lane): string {
  return kind === "command"
    ? join(configuration, "skills", name.replace(/^\//, ""), "SKILL.md")
    : join(configuration, "agents", `${name}.agent.md`);
}

function find_misfits(path: string, value: unknown, shape: Shape): string[] {
  if (typeof shape === "string") {
    const fits = typeof value === "string" && value.trim() !== "";
    return fits || (shape === "text?" && (value ?? "") === "")
      ? []
      : [`${path} needs a text`];
  }
  if (Array.isArray(shape)) {
    return Array.isArray(value)
      ? value.flatMap((item, index) =>
          find_misfits(`${path}[${index}]`, item, shape[0])
        )
      : [`${path} needs a list`];
  }
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    return [`${path} needs an object`];
  }
  const fields = new Map<string, unknown>(Object.entries(value));
  return [
    ...[...fields.keys()]
      .filter((field) => !Object.hasOwn(shape, field))
      .map((field) => `${path} has the unknown field ${field}`),
    ...Object.entries(shape).flatMap(([field, part]) =>
      find_misfits(`${path}.${field}`, fields.get(field), part)
    ),
  ];
}

function find_flow_problems(label: string, { lanes, steps }: Flow): string[] {
  const problems: string[] = [];
  const names = lanes.map(({ name }) => name);
  for (const { name, kind } of lanes) {
    if (!kinds.includes(kind)) {
      problems.push(`${label}: ${name} has the unknown kind ${kind}`);
    }
    if (kind === "command" && !name.startsWith("/")) {
      problems.push(`${label}: the command ${name} needs its leading slash`);
    }
    if (kind !== "command" && name.startsWith("/")) {
      problems.push(`${label}: the ${kind} ${name} has a command's slash`);
    }
    if (names.indexOf(name) !== names.lastIndexOf(name)) {
      problems.push(`${label}: ${name} is listed twice`);
    }
    if (!steps.some(({ from, to }) => from === name || to === name)) {
      problems.push(`${label}: ${name} takes part in no step`);
    }
  }
  steps.forEach(({ from, to }, index) => {
    for (const name of [from, to]) {
      if (!names.includes(name)) {
        problems.push(`${label}: step ${index + 1} names the unknown ${name}`);
      }
    }
  });
  return problems;
}

function find_problems({ before, after, ...text }: Proposal): string[] {
  const problems = [
    ...find_flow_problems("before", before),
    ...find_flow_problems("after", after),
  ];
  for (const lane of before.lanes) {
    if (lane.kind !== "user" && !existsSync(source_of(lane))) {
      problems.push(`before: ${lane.name} has no file ${source_of(lane)}`);
    }
    const next = after.lanes.find(({ name }) => name === lane.name);
    if (next && next.kind !== lane.kind) {
      problems.push(
        `after: the ${lane.kind} ${lane.name} now has the kind ${next.kind}`
      );
    }
  }
  for (const field of ["why", "effect", "files"] as const) {
    if (text[field].length === 0) {
      problems.push(`The proposal has no ${field}`);
    }
  }
  const changed = [
    ...compare_roles(before.lanes, after.lanes),
    ...diff(before.steps, after.steps, step_key),
  ].some(({ sign }) => sign !== " ");
  if (!changed) {
    problems.push("Both flows are the same");
  }
  return problems;
}

function wrap(content: string, width: number, style: Style): string[] {
  const fits = (text: string) => pdf.text_width(text.trimEnd(), style) <= width;
  const lines: string[] = [];
  let line = "";
  for (const part of content.split(break_points)) {
    if (!fits(part)) {
      throw new Error(`"${part}" is too long for its column`);
    }
    if (fits(line + part)) {
      line += part;
    } else {
      lines.push(line.trimEnd());
      line = part;
    }
  }
  return [...lines, line];
}

function wrap_name(name: string): string[] {
  return wrap(name, lane_width - 20, lane_name);
}

function dashes([x1, y1, x2, y2]: Segment): Segment[] {
  const parts = Math.max(1, Math.round(Math.hypot(x2 - x1, y2 - y1) / head));
  const at = (part: number): [number, number] => [
    x1 + ((x2 - x1) * part) / parts,
    y1 + ((y2 - y1) * part) / parts,
  ];
  return Array.from({ length: parts }, (_, index) => [
    ...at(index),
    ...at(index + 0.6),
  ]);
}

function count(items: Marked<unknown>[], sign: Sign): number {
  return items.filter((item) => item.sign === sign).length;
}

function summarize({ before, after }: Proposal): string {
  const lanes = merge_lanes(before.lanes, after.lanes);
  const steps = diff(before.steps, after.steps, step_key);
  const names = (sign: Sign) =>
    lanes
      .filter((lane) => lane.sign === sign)
      .map(({ item }) => {
        const exists = sign === "+" && existsSync(source_of(item));
        const remark = exists ? " (which exists already)" : "";
        return `the ${item.kind} ${item.name}${remark}`;
      })
      .join(" and ");
  const added = names("+");
  const removed = names("-");
  const altered = compare_roles(before.lanes, after.lanes)
    .filter(
      ({ sign, item }) =>
        sign === "+" && before.lanes.some(({ name }) => name === item.name)
    )
    .map(({ item }) => item.name)
    .join(" and ");
  return [
    added && `Adds ${added} to the flow.`,
    removed && `Removes ${removed} from the flow.`,
    altered && `Changes the role of ${altered}.`,
    `Steps: ${count(steps, "+")} added, ${count(steps, "-")} removed, ` +
      `${count(steps, " ")} unchanged.`,
  ]
    .filter(Boolean)
    .join(" ");
}

function render(proposal: Proposal): Buffer {
  const { before, after } = proposal;
  const lanes = merge_lanes(before.lanes, after.lanes);
  const steps = diff(before.steps, after.steps, step_key);
  const page_width = Math.max(
    least_width,
    lanes_left + lanes.length * lane_width + margin
  );
  const page_height = Math.round(page_width * aspect);
  const lane_height =
    20 + 10 * Math.max(...lanes.map(({ item }) => wrap_name(item.name).length));
  const right = page_width - margin;
  const bottom = page_height - margin;
  const doc = pdf.create(page_width, page_height, proposal.title);
  let page = pdf.add_page(doc);
  let y = margin;

  const write = (
    content: string,
    x: number,
    baseline: number,
    style: Style
  ) => {
    if (baseline > bottom) {
      throw new Error(`The page has no room for "${content}"`);
    }
    pdf.text(page, x, baseline, content, style);
  };

  const next_page = () => {
    page = pdf.add_page(doc);
    y = margin;
  };

  const section = (title: string, following: number) => {
    if (y + 34 + following > bottom) {
      next_page();
    }
    y += y === margin ? 12 : 26;
    pdf.bookmark(doc, title, { page: doc.pages.length - 1, y: y - 16 });
    write(title, margin, y, heading);
    y += 8;
  };

  const bullets = (title: string, items: string[]) => {
    section(title, items.length * line_height);
    for (const item of items) {
      for (const [index, line] of wrap(
        item,
        right - margin - 12,
        body
      ).entries()) {
        if (y + line_height > bottom) {
          next_page();
        }
        y += line_height;
        if (index === 0) {
          write("•", margin, y, body);
        }
        write(line, margin + 12, y, body);
      }
      y += 2;
    }
  };

  const mark = (sign: Sign, height: number) => {
    if (sign !== " ") {
      pdf.rects(page, [[margin, y, right - margin, height]], tints[sign]);
      write(labels[sign], margin + 4, y + 14, {
        ...strong,
        size: 11,
        color: line_colors[sign],
      });
    }
    pdf.lines(page, [[margin, y + height, right, y + height]], rule, 0.5);
  };

  const roles = () => {
    section("Who does what", 60);
    const name_left = margin + sign_width;
    const kind_left =
      name_left +
      Math.max(...lanes.map(({ item }) => pdf.text_width(item.name, strong))) +
      16;
    const role_left = kind_left + 60;
    for (const { sign, item } of compare_roles(before.lanes, after.lanes)) {
      const lines = wrap(item.role, right - role_left - 6, body);
      const height = lines.length * line_height + 8;
      if (y + height > bottom) {
        next_page();
      }
      mark(sign, height);
      write(item.name, name_left, y + 14, strong);
      write(item.kind, kind_left, y + 14, note);
      lines.forEach((line, index) =>
        write(line, role_left, y + 14 + index * line_height, body)
      );
      y += height;
    }
  };

  const chart = (
    title: string,
    shown: Marked<Lane>[],
    rows: Marked<Step>[]
  ) => {
    const center = (name: string) =>
      lanes_left +
      (lanes.findIndex(({ item }) => item.name === name) + 0.5) * lane_width;

    const draw_lanes = () => {
      for (const { sign, item } of shown) {
        const width = lane_width - 10;
        const left = center(item.name) - width / 2;
        const color = line_colors[sign];
        const area = [left, y, width, lane_height];
        pdf.rects(page, [area], sign === " " ? band : tints[sign]);
        pdf.frame(page, area, sign === " " ? rule : color, 0.8);
        write(item.kind, left + 5, y + 11, { ...note, size: 7 });
        wrap_name(item.name).forEach((line, index) =>
          write(line, left + 5, y + 22 + index * 10, { ...lane_name, color })
        );
      }
      y += lane_height;
    };

    const draw_life = (height: number) => {
      for (const { sign, item } of shown) {
        const x = center(item.name);
        const life: Segment = [x, y, x, y + height];
        pdf.lines(
          page,
          sign === "-" ? dashes(life) : [life],
          sign === " " ? rule : line_colors[sign],
          0.8
        );
      }
    };

    const draw_arrow = (sign: Sign, step: Step, middle: number) => {
      const color = line_colors[sign];
      const start = center(step.from);
      const end = center(step.to);
      if (start === end) {
        pdf.rects(page, [[start - 5, middle - 5, 10, 10]], color);
        return;
      }
      const direction = Math.sign(end - start);
      const line: Segment = [start, middle, end - direction * head, middle];
      pdf.lines(page, sign === "-" ? dashes(line) : [line], color, 1.2);
      pdf.rects(page, [[start - 2.5, middle - 2.5, 5, 5]], color);
      pdf.polygon(
        page,
        [
          [end, middle],
          [end - direction * (head + 2), middle - 4],
          [end - direction * (head + 2), middle + 4],
        ],
        color
      );
    };

    section(title, lane_height + 90);
    draw_lanes();
    let number = 0;
    for (const { sign, item } of rows) {
      const lines = wrap(item.text, text_width, body);
      const conditions = item.when ? wrap(item.when, text_width, note) : [];
      const height = Math.max(
        24,
        (lines.length + conditions.length) * line_height + 10
      );
      if (y + height > bottom) {
        next_page();
        draw_lanes();
      }
      mark(sign, height);
      draw_life(height);
      draw_arrow(sign, item, y + height / 2);
      const text_left = margin + sign_width + number_width;
      if (sign !== "-") {
        number++;
        write(`${number}`, margin + sign_width, y + 15, { ...note, size: 9 });
      }
      lines.forEach((line, index) =>
        write(line, text_left, y + 15 + index * line_height, body)
      );
      conditions.forEach((line, index) =>
        write(
          line,
          text_left,
          y + 15 + (lines.length + index) * line_height,
          note
        )
      );
      y += height;
    }
  };

  const plain_chart = (title: string, flow: Flow) => {
    next_page();
    chart(
      title,
      flow.lanes.map((item) => ({ sign: " ", item })),
      flow.steps.map((item) => ({ sign: " ", item }))
    );
  };

  y += 14;
  for (const line of wrap(proposal.title, right - margin, {
    ...heading,
    size: 19,
  })) {
    write(line, margin, y, { ...heading, size: 19 });
    y += 22;
  }
  for (const [index, line] of wrap(
    summarize(proposal),
    right - margin,
    body
  ).entries()) {
    y += index === 0 ? 0 : line_height;
    write(line, margin, y, body);
  }
  for (const line of legend) {
    y += 13;
    write(line, margin, y, note);
  }
  chart("The difference, step by step", lanes, steps);
  next_page();
  bullets("Why", proposal.why);
  bullets("What it should bring", proposal.effect);
  bullets("Files it would change", proposal.files);
  roles();
  plain_chart("Today", before);
  plain_chart("As proposed", after);

  doc.pages.forEach((target, index) =>
    pdf.text(
      target,
      margin,
      page_height - 20,
      `${index + 1} / ${doc.pages.length}  ·  ${proposal.title}`,
      { ...note, size: 8 }
    )
  );
  return pdf.bytes(doc);
}

const [input, output] = process.argv.slice(2);
if (input === undefined || output === undefined) {
  console.error(usage);
  process.exit(1);
}
const proposal: Proposal = JSON.parse(readFileSync(input, "utf8"), (_, value) =>
  typeof value === "string" ? clean(value) : value
);
const misfits = find_misfits("proposal", proposal, proposal_shape);
const problems = misfits.length > 0 ? misfits : find_problems(proposal);
if (problems.length > 0) {
  console.error([...new Set(problems)].join("\n"));
  process.exit(1);
}
writeFileSync(output, render(proposal));
console.log(`Wrote ${resolve(output)}. ${summarize(proposal)}`);
