# Nucleoid

Nucleoid is a next-gen Logic Programming Language focused on LLMs.

## Repository instructions

Read and follow every instruction file below before acting. This applies to
coordinating agents and delegated workers; this shared entry point is an index,
not a replacement for the policies it links to.

| File | Policy |
| --- | --- |
| [project.instructions.md](rules/project.instructions.md) | Language goals, reference documents, and runtime architecture |
| [arc.instructions.md](rules/arc.instructions.md) | ARC puzzle proposals and their `arc/docs` progress records, the page of each dataset in `arc/docs/datasets`, the minimal dataset grammar `arc/arc.ebnf`, the dataset PDF `arc/dataset.pdf` that `/arc-dataset` regenerates, the process-flow PDF `arc/process.pdf` that every change to a solver's code updates, the PDF `arc/decision-search/process.pdf` that every change to that package updates, JSON-only LLM exchanges apart from the prose an agent needs, grouped side-by-side terminal output displayed as the data is generated, milestones called at the flow level in `arc/agentic/src/flow.ts`, the default solver `agentic`, which every run uses, always with the harness OpenCode and never with another one, the reference solver `static`, which is frozen and only read, so that no agent changes it or runs it on a puzzle, the rounds that `/arc-dataset` repeats by default until no puzzle is left, the command `/arc-improver`, which improves the solver `agentic` one cause after another, but not its main algorithm or a dataset, the paid runs of `agentic` that every ARC agent makes without human approval, as many as possible and with no limit on number or cost, and no automated ARC tests except those of the package `arc/decision-search`, whose goal is 100% test coverage whenever they are updated |
| [rust.instructions.md](rules/rust.instructions.md) | Concrete runtime types, dependencies, and Rust community conventions |
| [power-of-ten.instructions.md](rules/power-of-ten.instructions.md) | NASA's Power of 10 rules adapted to the Rust crate: the lints, runtime limits, 500-line file limit and policy test that enforce them, and the known runtime-value recursion gap |
| [rust-guidelines.instructions.md](rules/rust-guidelines.instructions.md) | The Rust API Guidelines, Google's Rust Style Guide, Microsoft's Pragmatic Rust Guidelines and Clippy, always followed under the Power of 10 adaptation: their precedence, a digest for the crate, comment-free Rust source, deliberate divergences and known gaps |
| [documents.instructions.md](rules/documents.instructions.md) | Authoritative specification, executable documents, the W3C EBNF grammars `docs/nucleoid.ebnf` and `arc/arc.ebnf`, and dataset synchronization |
| [versions.instructions.md](rules/versions.instructions.md) | Human-owned version numbers; no AI version changes |
| [proposals.instructions.md](rules/proposals.instructions.md) | Independent NUC proposal preparation and evaluation, the token policy, automatic acceptance on the hard criteria (no compile errors, every test passing, backward compatibility) with the `Automatic-Accepted` status, ARC- and user-requested bases, the pushed `Draft NUC <number> <Title>` allocation of each new NUC before its details, after a pull that claims the next free number or skips a concept already proposed, continuous cycles that first pick up allocated Drafts idle for 24 hours under a pushed `Resume NUC <number> <Title>` claim, the Cargo build caches of a finished NUC, which the caller clears without asking once the outcome is pushed, the category summary `category.pdf`, which the caller regenerates with `docs/category.ts` in every commit that adds a NUC or changes its status or category, and `NUC <number> <Title>` outcome commit messages |
| [rust-improvement.instructions.md](rules/rust-improvement.instructions.md) | Focused Rust improvements and the required post-change agent |
| [git.instructions.md](rules/git.instructions.md) | Only `/nuc-proposal` (NUC allocations, claims and outcomes) and `/arc-dataset` (its own ARC changes, after each round) commit and push; every agent pulls before it starts (fast-forward only, except those callers before a commit or push), pull before commit/push, push after every commit, resolve conflicts and push |

All instruction files use `applyTo: "**"` to preserve their repository-wide scope.

## Shared agent configuration

Claude Code and GitHub Copilot load the same files; keep one copy of each.

- This index: Claude Code reads it directly, and
  `.github/copilot-instructions.md` imports it for Copilot.
- Instruction files: `.claude/rules/`. Omit a `paths` field, which would limit
  a rule to matching files in Claude Code.
- Custom agents: `.claude/agents/`. Name tools as Claude Code does (`Read`,
  `Edit`, `Write`, `Grep`, `Glob`, `Bash`, `PowerShell`); Copilot accepts
  these names as aliases. Set `include-custom-instructions: true` so Copilot
  agents, like Claude Code subagents, receive these instructions.
- Skills: `.claude/skills/`. Fields such as `context: fork` and `agent` are
  Claude Code features, so write skill bodies that also work as plain
  instructions in Copilot.
- Improving an agent: [`/kaizen <agent>`](skills/kaizen/SKILL.md) sharpens an
  agent's instructions from the record of its runs, and `/kaizen all` does so for
  one after another. It changes the agent flow only with the user's permission,
  asked with a PDF diagram of the difference.

## Reload before another round

`/nuc-proposal`, `/arc-dataset` and `/arc-improver` repeat their work in one
session, one NUC, puzzle or cause after another. Meanwhile `/kaizen`, a pull or
another session may change their instructions, and the session does not notice.
It keeps its skill as it was when the command was invoked, even after a
compaction or when the skill is called again. `CLAUDE.md` and the rules it loads
anew only at a compaction, and every agent it launches gets its copy of them.

So before each round after the first, and after its first pull when it has one,
reload from the files in the primary checkout:

1. **Your own instructions.** Read your `SKILL.md` again, in full, and once more
   after every compaction. When the file is gone, stop and report it.
2. **What else has changed.** `git diff --name-only <revision> -- .claude`, with
   the revision the last round started from, lists the changed files, uncommitted
   edits included. A new file is named in one of them. Read each one that you
   follow, at the latest when you need it. When you no longer know the revision,
   read them all.
3. **Your agents.** A new agent has its current profile, but your old copy of the
   rules. Name the changed files that it follows, those of earlier rounds too, and
   have it read them there before it starts.

From then on the files count, not your memory of them. The user's request and
later words, and the state of your rounds, stay as they are.
