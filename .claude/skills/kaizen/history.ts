import { existsSync, readdirSync, readFileSync } from "node:fs";
import { homedir } from "node:os";
import { join, resolve } from "node:path";

type Block = {
  type: string;
  name?: string;
  text?: string;
  input?: unknown;
  content?: string | Block[];
  is_error?: boolean;
};
type Content = string | Block[] | undefined;
type Origin = { kind: string };
type Row = {
  type: string;
  subtype?: string;
  timestamp: string;
  origin?: Origin;
  attachment?: { type: string; prompt?: string | Block[]; origin?: Origin };
  message?: {
    id?: string;
    content?: string | Block[];
    usage?: { output_tokens: number };
  };
  toolUseResult?: string | Survey | null;
};
type Survey = { questions?: unknown[]; answers?: Record<string, string> };
type Meta = { agentType: string; description?: string; finished?: boolean };
type Launch = {
  id: string;
  session: string;
  path: string;
  task: string;
  finished: boolean;
};
type Session = { id: string; typed: string[] };
type Run = Launch & {
  start: string;
  minutes: number;
  calls: number;
  failures: string[];
  compactions: number;
  follow_ups: number;
  tokens: number;
};

const usage = "Usage: history.ts <agent or command> | history.ts --run <id>";
const typed_length = 1000;
const telling =
  /error|denied|doesn't want|not found|no such|cannot|can't|fatal|unexpected|failed|timed out|traceback/i;
const passed = /\.\.\. ok$|^test result: ok/;
const paths = /[A-Za-z]:[\\/][^\s"'`]*|(?:\/[\w.@~-]+){2,}\/?/g;
const senders = ["coordinator", "human"];
const repository = resolve(__dirname, "../../..");
const transcripts = join(
  process.env.CLAUDE_CONFIG_DIR ?? join(homedir(), ".claude"),
  "projects",
  repository.replace(/[^A-Za-z0-9]/g, "-")
);

function read_lines(path: string): string[] {
  const source = readFileSync(path, "utf8");
  return source
    .slice(0, source.lastIndexOf("\n") + 1)
    .split("\n")
    .filter((line) => line !== "");
}

function parse<T>(source: string): T[] {
  try {
    return [JSON.parse(source)];
  } catch {
    console.error("Left out an entry of the record that is not valid JSON");
    return [];
  }
}

function is_recorded({ type, timestamp }: Row): boolean {
  return timestamp !== undefined && !type.startsWith("api-request");
}

function read_rows(path: string): Row[] {
  return read_lines(path)
    .flatMap((line) => parse<Row>(line))
    .filter(is_recorded);
}

function blocks(content: Content): Block[] {
  return typeof content === "string"
    ? [{ type: "text", text: content }]
    : content ?? [];
}

function plain(content: Content): string {
  return blocks(content)
    .map(({ text }) => text ?? "")
    .join(" ")
    .trim();
}

function shorten(text: string, length: number): string {
  const line = text.replace(/\s+/g, " ").trim();
  return line.length > length ? `${line.slice(0, length)}...` : line;
}

function minutes_between(start: string, end: string): number {
  return (Date.parse(end) - Date.parse(start)) / 60_000;
}

function median(values: number[]): number {
  const sorted = [...values].sort((a, b) => a - b);
  const middle = sorted.length >> 1;
  return sorted.length % 2 === 1
    ? sorted[middle]
    : (sorted[middle - 1] + sorted[middle]) / 2;
}

function find_launches(agent: string): Launch[] {
  return readdirSync(transcripts, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .flatMap(({ name: session }) => {
      const directory = join(transcripts, session, "subagents");
      if (!existsSync(directory)) {
        return [];
      }
      return readdirSync(directory)
        .filter((file) => file.endsWith(".meta.json"))
        .flatMap((file) =>
          parse<Meta>(readFileSync(join(directory, file), "utf8"))
            .filter(({ agentType }) => agentType === agent)
            .map(({ description, finished }) => ({
              id: file.replace(/^agent-|\.meta\.json$/g, ""),
              session,
              path: join(directory, file.replace(".meta.json", ".jsonl")),
              task: description ?? "",
              finished: finished === true,
            }))
        );
    });
}

function failures(rows: Row[]): string[] {
  return rows
    .flatMap((row) => blocks(row.message?.content))
    .filter(({ type, is_error }) => type === "tool_result" && is_error)
    .map(({ content }) => plain(content));
}

function sender_of(row: Row): string | undefined {
  if (row.attachment?.type === "queued_command") {
    return row.attachment.origin?.kind;
  }
  return row.type === "user" ? row.origin?.kind : undefined;
}

function is_follow_up(row: Row): boolean {
  return senders.includes(sender_of(row) ?? "");
}

function minutes_waited(rows: Row[]): number {
  return rows
    .map((row, index) =>
      index > 0 && row.type === "user" && is_follow_up(row)
        ? minutes_between(rows[index - 1].timestamp, row.timestamp)
        : 0
    )
    .reduce((sum, minutes) => sum + minutes, 0);
}

function measure(launch: Launch): Run {
  const rows = read_rows(launch.path);
  const times = rows.map(({ timestamp }) => timestamp).sort();
  const tokens = new Map<string, number>();
  for (const { message } of rows) {
    if (message?.id && message.usage) {
      tokens.set(message.id, message.usage.output_tokens);
    }
  }
  return {
    ...launch,
    start: times[0],
    minutes:
      minutes_between(times[0], times[times.length - 1]) - minutes_waited(rows),
    calls: rows
      .flatMap((row) => blocks(row.message?.content))
      .filter(({ type }) => type === "tool_use").length,
    failures: failures(rows),
    compactions: rows.filter(({ subtype }) => subtype === "compact_boundary")
      .length,
    follow_ups: rows.filter(is_follow_up).length,
    tokens: [...tokens.values()].reduce((sum, count) => sum + count, 0),
  };
}

function typed_text(row: Row): string {
  const text = plain(row.attachment?.prompt ?? row.message?.content);
  return sender_of(row) === "human" ||
    (row.type === "user" && text.startsWith("[Request interrupted"))
    ? text.replace(/<\/?command-[a-z]+>/g, " ")
    : "";
}

function answered_text({ toolUseResult: result }: Row): string {
  if (typeof result !== "object" || !result?.questions || !result.answers) {
    return "";
  }
  return Object.entries(result.answers)
    .map(([question, answer]) => `answers "${question}" with "${answer}"`)
    .join(", ");
}

function table(rows: string[][]): string {
  const widths = rows[0].map((_, column) =>
    Math.max(...rows.map((row) => row[column].length))
  );
  return rows
    .map((row) =>
      row
        .map((cell, column) => cell.padEnd(widths[column]))
        .join("  ")
        .trimEnd()
    )
    .join("\n");
}

function week_of(start: string): string {
  const day = new Date(start);
  day.setUTCDate(day.getUTCDate() - ((day.getUTCDay() + 6) % 7));
  return day.toISOString().slice(0, 10);
}

function summarize(runs: Run[]): string[] {
  const middle = (value: (run: Run) => number) =>
    median(runs.map(value)).toFixed(0);
  return [
    `${runs.length}`,
    `${runs.filter(({ finished }) => finished).length}`,
    middle(({ minutes }) => minutes),
    middle(({ calls }) => calls),
    middle(({ failures }) => failures.length),
    middle(({ compactions }) => compactions),
    middle(({ tokens }) => tokens),
  ];
}

function print_progress(runs: Run[]) {
  const weeks = [...new Set(runs.map(({ start }) => week_of(start)))];
  console.log("# Progress by week, in medians\n");
  console.log(
    table([
      [
        "week from",
        "runs",
        "finished",
        "minutes at work",
        "calls",
        "failed",
        "compactions",
        "tokens",
      ],
      ...weeks.map((week) => [
        week,
        ...summarize(runs.filter(({ start }) => week_of(start) === week)),
      ]),
      ["all", ...summarize(runs)],
    ])
  );
}

function print_runs(name: string, launches: Launch[]) {
  const runs = launches
    .filter(({ path }) => existsSync(path))
    .map(measure)
    .filter(({ start }) => start !== undefined)
    .sort((a, b) => a.start.localeCompare(b.start));
  console.log(`# Runs of the agent ${name}: ${launches.length}\n`);
  if (launches.length > runs.length) {
    console.log(
      `${launches.length - runs.length} without a transcript, left out.\n`
    );
  }
  if (runs.length === 0) {
    return;
  }
  console.log(
    table([
      [
        "start (UTC)",
        "minutes at work",
        "calls",
        "failed",
        "compactions",
        "follow-ups",
        "tokens",
        "finished",
        "run",
        "task",
      ],
      ...runs.map((run) => [
        run.start.slice(0, 16),
        run.minutes.toFixed(0),
        `${run.calls}`,
        `${run.failures.length}`,
        `${run.compactions}`,
        `${run.follow_ups}`,
        `${run.tokens}`,
        run.finished ? "yes" : "no",
        run.id,
        shorten(run.task, 80),
      ]),
    ])
  );
  console.log();
  print_progress(runs);
  print_failures(runs);
}

function kind_of(failure: string): string {
  const lines = failure
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "" && !passed.test(line));
  const last = lines.at(-1) ?? "";
  const line = failure.includes("Traceback (most recent call last)")
    ? last
    : lines.find((text) => telling.test(text)) ?? last;
  const kind = line.replace(paths, "<path>").replace(/\d+/g, "N");
  return /[a-z]{3}/i.test(kind) ? shorten(kind, 140) : "no message";
}

function print_failures(runs: Run[]) {
  const kinds = new Map<string, { count: number; runs: Set<string> }>();
  for (const { id, failures } of runs) {
    for (const failure of failures) {
      const kind = kind_of(failure);
      const seen = kinds.get(kind) ?? { count: 0, runs: new Set<string>() };
      seen.count++;
      seen.runs.add(id);
      kinds.set(kind, seen);
    }
  }
  const repeated = [...kinds]
    .filter(([, { runs: seen }]) => seen.size > 1)
    .sort(([, a], [, b]) => b.runs.size - a.runs.size || b.count - a.count);
  console.log(
    `\n# Failed calls that more than one run met: ${repeated.length} kinds, ` +
      `beside ${kinds.size - repeated.length} of a single run\n`
  );
  for (const [kind, { count, runs: seen }] of repeated) {
    console.log(`${count} in ${seen.size} runs: ${kind}`);
  }
}

function calls_command(line: string, name: string): boolean {
  const command = `<command-name>/${name}</command-name>`;
  if (!line.includes(command) && !line.includes(`"skill":"${name}"`)) {
    return false;
  }
  return parse<Row>(line).some((row) =>
    blocks(row.message?.content).some((block) =>
      row.type === "user"
        ? block.text?.includes(command)
        : block.type === "tool_use" && block.name === "Skill"
    )
  );
}

function read_typed(lines: string[]): string[] {
  return lines
    .filter(
      (line) =>
        line.includes('"type":"user"') || line.includes('"queued_command"')
    )
    .flatMap((line) => parse<Row>(line))
    .filter(is_recorded)
    .flatMap((row) => {
      const text = shorten(typed_text(row) || answered_text(row), typed_length);
      return text === "" ? [] : `${row.timestamp.slice(0, 16)}  ${text}`;
    });
}

function find_sessions(name: string, launches: Launch[]): Session[] {
  const launching = new Set(launches.map(({ session }) => session));
  return readdirSync(transcripts)
    .filter((file) => file.endsWith(".jsonl"))
    .flatMap((file) => {
      const id = file.replace(".jsonl", "");
      const lines = read_lines(join(transcripts, file));
      return launching.has(id) ||
        lines.some((line) => calls_command(line, name))
        ? { id, typed: read_typed(lines) }
        : [];
    });
}

function print_sessions(name: string, sessions: Session[]) {
  console.log(
    `\n# Sessions that ran ${name}: ${sessions.length}, ` +
      "with what the user typed and answered there"
  );
  for (const { id, typed } of sessions) {
    console.log(`\n${[id, ...typed].join("\n  ")}`);
  }
}

function find_transcript(id: string): string {
  const session = join(transcripts, `${id}.jsonl`);
  if (existsSync(session)) {
    return session;
  }
  const run = readdirSync(transcripts)
    .map((entry) => join(transcripts, entry, "subagents", `agent-${id}.jsonl`))
    .find(existsSync);
  if (run === undefined) {
    throw new Error(`No run or session ${id} in ${transcripts}`);
  }
  return run;
}

function describe(row: Row, block: Block): string {
  if (block.type === "tool_use") {
    return `calls  ${block.name} ${shorten(JSON.stringify(block.input), 240)}`;
  }
  if (block.type === "tool_result" && block.is_error) {
    return `fails  ${shorten(plain(block.content), 500)}`;
  }
  if (block.type === "tool_result" && answered_text(row) !== "") {
    return `told   ${shorten(answered_text(row), 800)}`;
  }
  if (block.type === "text" && block.text) {
    return row.type === "assistant"
      ? `says   ${shorten(block.text, 500)}`
      : `told   ${shorten(block.text, 800)}`;
  }
  return "";
}

function print_run(id: string) {
  const rows = read_rows(find_transcript(id));
  if (rows.length === 0) {
    throw new Error(`The transcript of ${id} is still empty`);
  }
  const start = rows[0].timestamp;
  console.log(`# ${id}, from ${start}, with the minute of each entry\n`);
  let report = "";
  for (const row of rows) {
    const minute = minutes_between(start, row.timestamp).toFixed(1);
    if (row.subtype === "compact_boundary") {
      console.log(`${minute}  compaction`);
    }
    const queued = is_follow_up(row) ? row.attachment?.prompt : undefined;
    for (const block of blocks(queued ?? row.message?.content)) {
      const line = describe(row, block);
      if (line !== "") {
        console.log(`${minute}  ${line}`);
      }
      if (row.type === "assistant" && block.text) {
        report = block.text;
      }
    }
  }
  console.log(`\n# Last message, in full\n\n${report}`);
}

const [first, second] = process.argv.slice(2);
if (first === undefined || (first === "--run" && second === undefined)) {
  console.error(usage);
  process.exit(1);
}
if (!existsSync(transcripts)) {
  console.error(`No transcripts of Claude Code in ${transcripts}`);
  process.exit(1);
}
if (first === "--run") {
  print_run(second);
} else {
  const name = first.replace(/^\//, "");
  const launches = find_launches(name);
  const sessions = find_sessions(name, launches);
  const names = ["agents", "skills"]
    .flatMap((kind) => readdirSync(join(repository, ".claude", kind)))
    .map((entry) => entry.replace(/\.agent\.md$/, ""));
  if (!names.includes(name) && launches.length + sessions.length === 0) {
    console.error(
      `No agent or command ${name}, and no run of one. The names are ` +
        `${[...new Set(names)].join(", ")}`
    );
    process.exit(1);
  }
  console.log(`Transcripts: ${transcripts}\n`);
  print_runs(name, launches);
  print_sessions(name, sessions);
}
