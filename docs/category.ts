import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import * as pdf from "../arc/static/src/lib/pdf";

type Proposal = { number: number; category: string; status: string };
type Assignments = Record<string, Record<string, number[]>>;
type Align = "left" | "right";
type Column = { title: string; x: number; align: Align };
type Row = { cells: string[]; bold: boolean };
type Color = [number, number, number];

const documents = __dirname;
const output = join(documents, "..", "category.pdf");
const assignments: Assignments = JSON.parse(
  readFileSync(join(documents, "category.json"), "utf8")
);

const page_width = 612;
const page_height = 792;
const margin = 48;
const right = page_width - margin;
const row_height = 16;
const bottom = page_height - margin;
const ink: Color = [30, 34, 40];
const muted: Color = [105, 112, 122];
const rule: Color = [205, 210, 216];
const band: Color = [238, 241, 245];
const accepted_statuses = ["Accepted", "Automatic-Accepted"];

function header(source: string, field: string, file: string): string {
  const match = source.match(new RegExp(`^${field}: (.+)$`, "m"));
  if (!match) {
    throw new Error(`${file} has no ${field} header`);
  }
  return match[1].trim();
}

function read_proposals(): Proposal[] {
  return readdirSync(documents)
    .filter((file) => /^nuc-\d{4}\.md$/.test(file))
    .sort()
    .map((file) => {
      const source = readFileSync(join(documents, file), "utf8");
      return {
        number: Number(header(source, "NUC", file)),
        category: header(source, "Category", file),
        status: header(source, "Status", file).split(/[ :]/)[0],
      };
    });
}

function find_problems(proposals: Proposal[]): string[] {
  const placed = new Map<number, string>();
  const problems: string[] = [];
  for (const [category, subcategories] of Object.entries(assignments)) {
    for (const number of Object.values(subcategories).flat()) {
      if (placed.has(number)) {
        problems.push(`NUC ${number} is listed more than once`);
      }
      placed.set(number, category);
    }
  }
  for (const { number, category } of proposals) {
    const listed = placed.get(number);
    if (listed === undefined) {
      problems.push(`NUC ${number} (${category}) has no subcategory`);
    } else if (listed !== category) {
      problems.push(`NUC ${number} is ${category} but listed under ${listed}`);
    }
    placed.delete(number);
  }
  for (const number of placed.keys()) {
    problems.push(`NUC ${number} is listed but has no document`);
  }
  return problems;
}

function percent(part: number, whole: number): string {
  return `${((100 * part) / whole).toFixed(1)}%`;
}

function count_statuses(proposals: Proposal[], statuses: string[]): number {
  return proposals.filter(({ status }) => statuses.includes(status)).length;
}

function ranges(numbers: number[]): string {
  const groups: number[][] = [];
  for (const number of numbers) {
    const last = groups.at(-1);
    if (last && last[1] === number - 1) {
      last[1] = number;
    } else {
      groups.push([number, number]);
    }
  }
  return groups
    .map(([first, last]) => (first === last ? `${first}` : `${first}–${last}`))
    .join(", ");
}

function render(proposals: Proposal[]): Buffer {
  const total = proposals.length;
  const doc = pdf.create(page_width, page_height, "NUC proposals by category");
  let page = pdf.add_page(doc);
  let y = margin;

  const write = (
    content: string,
    x: number,
    size: number,
    font: string,
    color: Color,
    align: Align = "left"
  ) => {
    const offset =
      align === "right" ? pdf.text_width(content, { font, size }) : 0;
    pdf.text(page, x - offset, y, content, { font, size, color });
  };

  const paragraph = (content: string) => {
    const style = { font: "sans", size: 9 };
    let line = "";
    for (const word of content.split(" ")) {
      const next = line === "" ? word : `${line} ${word}`;
      if (pdf.text_width(next, style) > right - margin) {
        write(line, margin, style.size, style.font, muted);
        y += 13;
        line = word;
      } else {
        line = next;
      }
    }
    write(line, margin, style.size, style.font, muted);
    y += 13;
  };

  const table = (title: string, columns: Column[], groups: Row[][]) => {
    const heading = () => {
      pdf.rects(page, [[margin, y - 11, right - margin, row_height]], band);
      for (const column of columns) {
        write(column.title, column.x, 8.5, "sans_bold", muted, column.align);
      }
      y += row_height;
    };
    const next_page = () => {
      page = pdf.add_page(doc);
      y = margin + 11;
    };
    const first_group = groups[0].length * row_height;
    if (y + 40 + first_group > bottom) {
      next_page();
    }
    y += 16;
    pdf.bookmark(doc, title, { page: doc.pages.length - 1, y: y - 14 });
    write(title, margin, 13, "sans_bold", ink);
    y += 20;
    heading();
    for (const group of groups) {
      if (y + group.length * row_height > bottom) {
        next_page();
        heading();
      }
      for (const { cells, bold } of group) {
        const font = bold ? "sans_bold" : "sans";
        cells.forEach((cell, index) => {
          const { x, align } = columns[index];
          write(cell, x, 9.5, font, ink, align);
        });
        pdf.lines(page, [[margin, y + 5, right, y + 5]], rule, 0.5);
        y += row_height;
      }
    }
    y += 6;
  };

  const accepted = count_statuses(proposals, accepted_statuses);
  y += 8;
  write("NUC proposals by category", margin, 20, "sans_bold", ink);
  y += 22;
  paragraph(
    `${total} proposals, up to NUC ${Math.max(
      ...proposals.map(({ number }) => number)
    )}. ${accepted} are accepted (${percent(accepted, total)}).`
  );
  paragraph(
    "Categories and statuses come from the header of each docs/nuc-XXXX.md. Subcategories are an informal grouping kept in docs/category.json. Generated by docs/category.ts; do not edit this file by hand."
  );

  const statuses = [...new Set(proposals.map(({ status }) => status))]
    .map((status) => ({ status, count: count_statuses(proposals, [status]) }))
    .sort((a, b) => b.count - a.count);
  table(
    "By status",
    [
      { title: "Status", x: margin + 6, align: "left" },
      { title: "Count", x: 300, align: "right" },
      { title: "% of all", x: 380, align: "right" },
    ],
    statuses.map(({ status, count }) => [
      { cells: [status, `${count}`, percent(count, total)], bold: false },
    ])
  );

  const categories = Object.entries(assignments)
    .map(([name, subcategories]) => ({
      name,
      members: proposals.filter(({ category }) => category === name),
      subcategories: Object.entries(subcategories)
        .filter(([, numbers]) => numbers.length > 0)
        .sort(([, a], [, b]) => b.length - a.length),
    }))
    .filter(({ members }) => members.length > 0)
    .sort((a, b) => b.members.length - a.members.length);

  table(
    "By category",
    [
      { title: "Category", x: margin + 6, align: "left" },
      { title: "Count", x: 235, align: "right" },
      { title: "% of all", x: 295, align: "right" },
      { title: "Accepted", x: 360, align: "right" },
      { title: "Rejected", x: 425, align: "right" },
      { title: "Draft", x: 480, align: "right" },
      { title: "Other", x: right - 6, align: "right" },
    ],
    categories.map(({ name, members }) => {
      const counts = [accepted_statuses, ["Rejected"], ["Draft"]].map(
        (group) => count_statuses(members, group)
      );
      const other =
        members.length - counts.reduce((sum, count) => sum + count, 0);
      return [
        {
          cells: [
            name,
            `${members.length}`,
            percent(members.length, total),
            ...[...counts, other].map(String),
          ],
          bold: false,
        },
      ];
    })
  );
  paragraph(
    "Accepted includes Automatic-Accepted. Other counts Active and Superseded."
  );
  const drafts = proposals.filter(({ status }) => status === "Draft");
  if (drafts.length > 0) {
    paragraph(
      `Open Drafts: NUC ${ranges(drafts.map(({ number }) => number))}.`
    );
  }

  table(
    "By subcategory",
    [
      { title: "Category and subcategory", x: margin + 6, align: "left" },
      { title: "Count", x: 360, align: "right" },
      { title: "% of category", x: 460, align: "right" },
      { title: "% of all", x: right - 6, align: "right" },
    ],
    categories.map(({ name, members, subcategories }) => [
      {
        cells: [
          name,
          `${members.length}`,
          "100.0%",
          percent(members.length, total),
        ],
        bold: true,
      },
      ...subcategories.map(([subcategory, numbers]) => ({
        cells: [
          `    ${subcategory}`,
          `${numbers.length}`,
          percent(numbers.length, members.length),
          percent(numbers.length, total),
        ],
        bold: false,
      })),
    ])
  );

  doc.pages.forEach((target, index) => {
    page = target;
    y = page_height - 24;
    write(`${index + 1} / ${doc.pages.length}`, right, 8, "sans", muted, "right");
  });
  return pdf.bytes(doc);
}

const proposals = read_proposals();
const problems = find_problems(proposals);
if (problems.length > 0) {
  console.error(problems.join("\n"));
  process.exit(1);
}
writeFileSync(output, render(proposals));
console.log(`Wrote ${output} with ${proposals.length} proposals`);
