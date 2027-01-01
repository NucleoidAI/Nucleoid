<h1 align="center">Nucleoid</h1>
<p align="center">
  <a href="https://www.apache.org/licenses/LICENSE-2.0"><img src="https://img.shields.io/badge/Apache-2.0-red?style=for-the-badge&logo=apache" alt="License" /></a>
  <a href="https://huggingface.co/nucleoid"><img src="https://img.shields.io/badge/Hugging%20Face-grey?style=for-the-badge&logo=huggingface" alt="Hugging Face" /></a>
  <a href="https://discord.gg/wN49SNssUw"><img src="https://img.shields.io/badge/Discord-lightgrey?style=for-the-badge&logo=discord" alt="Discord" /></a>
</p>

![Banner](.github/media/banner.gif)

<p align="center">
  <b>Logic Language</b>
  <br/>
  🌱🐋🌍
  <br/>
  <br/>
  Currently <img src="https://img.shields.io/badge/11-white" height="18" /> AI Agents are synthetizing...
</p>

<br/>

🧬 Nucleoid builds a world model around objects and connects things with logic. The runtime uses these relationships to perform deterministic reasoning as the world model evolves.

In Nucleoid, every object becomes part of a continuously evolving world model. Objects carry properties, relationships, and rules that collectively describe how the world behaves. As new information enters the model, the runtime evaluates its implications, derives new facts, and propagates changes across connected objects while maintaining logical consistency.

<br/>

<div align="center">
  <table>
    <tr>
      <td align="center" width="240">
        <br />
        <img width="100" alt="" src="https://github.com/user-attachments/assets/f1a2e2b8-8add-4c89-916c-f4099eb7725c" />
        <br />
        <br />
        <b>Deterministic</b>
        <br />
        <br />
      </td>
      <td align="center" width="240">
        <br />
        <img width="100" alt="" src="https://github.com/user-attachments/assets/a11eb814-40c7-4d01-b428-039562ab3ec5" />
        <br />
        <br />
        <b>World Models</b>
        <br />
        <br />
      </td>
      <td align="center" width="240">
        <br />
        <img width="100" alt="" src="https://github.com/user-attachments/assets/37a41a5e-8373-4db4-a436-2bf215a7300b" />
        <br />
        <br />
        <b>Synthesized</b>
        <br />
        <br />
      </td>
    </tr>
  </table>
</div>

> Through reinforcement learning, AI agents can learn to synthesize executable logic from natural language. Nucleoid’s deterministic runtime provides a foundation for evaluating generated logic, rewarding correct outcomes, and progressively improving the synthesis of world models.

📐 Nucleoid is a superset of programming languages for defining logic. 

<div align="center">
  <table>
    <thead>
      <tr>
        <th width="300">Python Style</th>
        <th width="300">Minimum-Token</th>
        <th width="300">Formal Language</th>
      </tr>
    </thead>
    <tbody>
      <tr>
        <td align="left" valign="top">
            class Human(name: str):<br />
            &nbsp;&nbsp;&nbsp;&nbsp;self.name = name<br /><br />
            $Human.mortal = true<br /><br />
            socrates = Human("Socrates")
        </td>
        <td align="left" valign="top">
            class Human(name:string)<br /><br />
            $Human.mortal = true<br /><br />
            socrates is Human("Socrates")
        </td>
        <td align="left" valign="top">
            class Human<br /><br />
            every Human is mortal<br /><br />
            socrates is Human with "Socrates"
        </td>
      </tr>
    </tbody>
  </table>
</div>
<div align="center">
  ...or TypeScript style, Kotlin style or mix of them
</div>

<hr/>

<br/>

https://github.com/user-attachments/assets/3b5a5fa8-9309-473f-ae18-f55e0f63d4da

<br/>

## What makes it a logic language

In most languages an assignment is an instruction: it runs once, and its result
goes stale when an input changes. In Nucleoid it is a statement that stays in
force. That gives a program the vocabulary of logic:

| In logic | In Nucleoid |
| --- | --- |
| A fact | `socrates = Human("Socrates")` |
| A universal rule, ∀x (Human(x) → Mortal(x)) | `every Human is mortal` |
| A default and its exception | `every Bird.flies = true`, then `every Penguin.flies = false` |
| A constraint | `if any Account.balance < 0: throw "overdrawn"` |
| Nested quantifiers, ∀t ∃w | `all t in Task: any w in Worker: w.skill == t.skill` |
| A transitive relation | `every Person.ancestors = .parents+` |
| A definite description, "the x such that" | `the p in Product: p.code == 7` |
| A derivation | `why socrates.mortal` |
| A hypothesis | `suppose outside = 15: heater` |
| An abduction, "what would make it so" | `loan.approved \|> ways` |

Nucleoid is not Prolog, though. Prolog answers a query by searching backwards
from it, unifying terms and backtracking out of dead ends. Nucleoid works
forward: facts and rules are nodes in a dependency graph, the *logic graph*, and
a change re-evaluates whatever depends on it. Asking for a value only reads it.
There is no unification, and a rule computes in one direction and never solves
for its inputs. A program searches only where it says so:
`solve price in [9, 12, 28, 35]: profit >= 900` tries the prices in order and
keeps the first that meets the goal. `loan.approved |> ways` asks the rules
backwards: it lists the conditions that the goal still needs, such as
`loan.income>5000`, and changes nothing.

## Quick start

With [Rust](https://rustup.rs) 1.85 or later, install the command line from this
repository:

```console
cargo install --git https://github.com/NucleoidAI/Nucleoid nucleoid
```

The 1.0.0 release on crates.io is older than this page, so a plain
`cargo install nucleoid` does not know `every`, `suppose` or `--check` yet.

Save the Socrates program as `socrates.nuc`, run it, then ask about the result:

```console
$ nucleoid socrates.nuc
true
$ nucleoid --json socrates.nuc -e 'why socrates.mortal'
[{"from":[],"holds":true,"node":"socrates.mortal","rule":"$Human.mortal = true","state":"derived"}]
```

Without a file, `nucleoid` opens the
[terminal workspace](docs/README.md#terminal-workspace), which has an editor, a
chat-style transcript, and results as text, JSON or a table.

## Tour

`cargo test` runs every program in this tour. `assert: a, b` checks that `a`
equals `b`, and a closing `# return:` comment gives the value of the last line.

### State what is true

**A statement stays true when its inputs change**

```nuc
price = 80
quantity = 3
total = price * quantity

price = 100

assert: total, 300
```

**A rule covers every object of a class**

```nuc
class Room(this.name, this.temp, this.target = 21)

every Room.heating = .temp < .target

hall = Room("hall", 18)
lab = Room("lab", 23)
assert: Room.filter(.heating), [hall]

lab.temp = 19
assert: Room.filter(.heating), [hall, lab]
```

`Room` on its own is the live list of rooms, and a leading dot reads a property
of the object at hand.

**A rule waits for facts it does not have yet**

```nuc
class Item(this.name, this.price)

every Item.tax = .price * 0.2

pen = Item("pen")
assert: pen.tax, null

pen.price = 10
assert: pen.tax, 2
```

**Relations follow their links to the end**

```nuc
class Person(this.name)

every Person.ancestors = .parents+

ada = Person("Ada")
bo = Person(name="Bo", parents=[ada])
cy = Person(name="Cy", parents=[bo])
assert: cy.ancestors, [bo, ada]

eve = Person("Eve")
ada.parents = [eve]
assert: cy.ancestors, [bo, ada, eve]
```

`.parents+` collects the parents, their parents, and so on.

### Keep it consistent

**A constraint refuses a change that would break it**

```nuc
class Account(this.owner, this.balance)

if any Account.balance < 0: throw "overdrawn"

ada = Account("Ada", 100)

try:
    ada.balance -= 500
catch reason:
    assert: reason, "overdrawn"

assert: ada.balance, 100
```

The constraint is checked on every change, whichever statement makes it. A
change and everything it triggers form one transaction, so a refused change
leaves nothing behind.

**A claim about the whole model stays current**

```nuc
class Task(this.name, this.skill)
class Worker(this.name, this.skill)

Task("API", "rust")
Task("Guide", "docs")
Worker("Ada", "rust")

covered = all t in Task: any w in Worker: w.skill == t.skill
assert: covered, false

Worker("Bo", "docs")
assert: covered, true
```

Besides `all` and `any` there are `none`, `most`, `exactly 2`, `at least 2` and
`at most 2`.

### Ask questions

**Why lists the rules and facts behind a value**

```nuc
outside = 4
target = 21
loss = target - outside
heater = loss * 2

(why heater).map(.rule)
# return: ["heater = loss*2","loss = target-outside","target = 21","outside = 4"]
```

Each step also says which value it holds, whether it was stated or derived, and
what it was derived from. `affects outside` looks the other way, at everything
that `outside` influences.

**Suppose shows what a change would do without making it**

```nuc
outside = 4
target = 21
loss = target - outside
heater = loss * 2

suppose outside = 15: model |> diff |> entries
# return: [["outside",15],["loss",6],["heater",12]]
```

### Move to the next state

**An action changes the state once and the rules follow**

```nuc
fuel = 100
low = fuel < 20

repeat 3: fuel := fuel - 30

assert: fuel, 10
assert: fuel@previous, 40
assert: low, true
```

`=` states a rule. `:=` takes an action: it computes a value once and stores it.
Earlier values stay readable, here through `@previous`.

## Built for language models

A language model is good at turning a messy description into statements, and
unreliable at tracking what those statements imply over many steps. Nucleoid
takes over the second part: the model states what it knows, and the runtime works
out what follows.

- **Programs stay short.** One line states a rule for every object of a class, so
  a model spends few tokens on it and has no update code to write or to forget.
- **Familiar forms work.** Many constructs accept the spelling of several
  languages: `def` or `function`, `this` or `self`, `catch` or `except`,
  `a if x else b` or `x ? a : b`.
- **A failed run changes nothing.** Each run is one transaction, and an error
  names its line and column, so the model can correct the program and try again.
- **Programs can be checked and bounded.** `--check` parses a program without
  running it, and `--max-steps` ends one that runs too long.
- **The same program gives the same answer.** There is no random source, and
  `--now` fixes the clock.
- **Answers come with reasons.** `why` returns a derivation as data, so an answer
  can be checked instead of trusted.
- **It connects to the model you use.** An [MCP server](mcp) brings the language
  to ChatGPT, Gemini CLI, Claude, Cursor, LM Studio and other clients.

## World models and neuro-symbolic AI

<p align="center">
  <img alt="A world model is written in a logic language, which connects the runtime's state and logic graph to a neural network" src="https://github.com/user-attachments/assets/73c39ccc-ce09-4024-b98b-3e6657576265" />
</p>

A world model says which things exist, how they relate, which rules always hold,
and what follows when something changes. Inside a neural network that knowledge
is spread across the weights, where it is hard to read and hard to correct.
Written in a logic language it is a program that you can read, query, test and
change one statement at a time.

In the picture, the left branch is the runtime in this repository. Its logic
graph is a knowledge graph that runs: it holds rules as well as facts, and
applies them on every change. The right branch is the neural network that reads
and writes the same language. Learning stays on the neural side; consequences
and consistency are handled on the symbolic side.

Three parts of this repository work on that connection:

- [`mcp/`](mcp) is a [Model Context Protocol](https://modelcontextprotocol.io)
  server. Through it, a language model writes a world model, changes it and asks
  it questions while the runtime keeps it consistent.
- [`arc/`](arc) applies it to [ARC](https://arcprize.org) puzzles. A language
  model writes a puzzle's transformation as Nucleoid rules over the objects in
  its grids, and the runtime applies them.
- [`dataset/`](dataset) holds the specification's cases and synthesized programs
  as JSONL, for fine-tuning a model to write Nucleoid.

## Command line

| Command or option | What it does |
| --- | --- |
| `nucleoid` | Opens the [terminal workspace](docs/README.md#terminal-workspace); `--plain` gives a line-by-line prompt instead |
| `nucleoid model.nuc query.nuc` | Runs [several files](docs/README.md#multi-file-runs) in order in one runtime and prints the last result |
| `nucleoid facts.json model.nuc` | Assigns each entry of a [JSON object](docs/README.md#json-fact-sources) to the variable of its name, then runs the model on those facts |
| `-e 'why total'` | Runs [program text](docs/README.md#inline-program-arguments) after the files |
| `-i` | Runs the program, then opens the [interactive session](docs/README.md#interactive-sessions-after-runs) on the state it left |
| `--json` | Prints the result as JSON |
| `--graph` | Prints the logic graph after the result |
| `--dot` | Prints the logic graph as a [Graphviz DOT digraph](docs/README.md#graphviz-logic-graph-output) instead of the result |
| `--state` | Prints every [variable and instance](docs/README.md#state-output-after-runs) that the program leaves, after the result |
| `--check` | [Parses](docs/README.md#command-line-syntax-check) the program without running it |
| `--max-steps N` | [Ends and undoes](docs/README.md#execution-step-limits-rust-library-and-command-line) a run that needs more than `N` steps |
| `--now TIME` | [Fixes the clock](docs/README.md#fixed-runtime-clock-rust-library-and-command-line) that programs read |
| `--error-format json` | Prints each error and failed assertion as a [JSON line](docs/README.md#json-diagnostics) |
| `--error-trace` | Prints, below an error, the [rules and changes](docs/README.md#error-traces) that led to it |

## Rust library embedding

```toml
[dependencies]
nucleoid = { git = "https://github.com/NucleoidAI/Nucleoid" }
```

```rust
use nucleoid::Runtime;

fn main() -> Result<(), nucleoid::Error> {
    let mut runtime = Runtime::new();
    runtime.run("price = 80\ntotal = price * 3")?;

    runtime.run("price = 100")?;
    assert_eq!(runtime.run("total")?.to_string(), "300");

    let mut branch = runtime.clone();
    branch.run("price = 50")?;
    assert_eq!(branch.run("total")?.to_string(), "150");
    assert_eq!(runtime.run("total")?.to_string(), "300");
    Ok(())
}
```

A [cloned runtime](docs/README.md#rust-runtime-cloning) is an independent copy of
the whole model, so a program can try an alternative and drop it. The library can
also [reuse compiled programs](docs/README.md#reusable-compiled-programs-rust-library),
[run a batch as one transaction](docs/README.md#atomic-compiled-program-batches-rust-library)
and [keep its undo log](docs/README.md#undoable-compiled-program-batches-rust-library).

## Documentation

| Document | What it covers |
| --- | --- |
| [Language reference](docs/README.md) | The whole language, by topic |
| [Examples](docs/examples.md) | Complete programs for each topic of the reference |
| [Features](FEATURES.md) | Each language feature, with a runnable example and its proposal |
| [Specification](nucleoid.spec.md) | The normative definition; where documents disagree, it wins |
| [Grammar](docs/nucleoid.ebnf) | The syntax, in W3C EBNF |
| [NUC index](docs/nuc-0000.md) | The numbered proposals through which the language grows |

---

<table>
  <tr>
    <td>
      Welcome! I’ve been expecting you—"Skynet was gone. And now one road has become many." 🌐
      <br/>
      <br/>
      The future is building up! World Models are now an emerging field within AI communities and marks a crucial milestone on the journey to AGI. Unfortunately, existing symbolic AI and knowledge graphs lack advancement in today's AI landscape. Nucleoid is revolutionizing knowledge graphs with declarative, logic-based, contextual runtime, which can be integrated with ANNs to lay a robust foundation for the next leap forward imao.
      <br/>
      <br/>
      <p align="right">
        Can Mingir&nbsp;
        <br/>
        <a href="https://github.com/canmingir">@canmingir</a>
      </p>
    </td>
  </tr>
</table>

---

## Contributing

Questions and ideas are welcome on [Discord](https://discord.gg/wN49SNssUw) and
in [issues](https://github.com/NucleoidAI/Nucleoid/issues).
[CONTRIBUTING.md](CONTRIBUTING.md) explains how to build and test the runtime,
and how a change to the language is proposed.

<p align="center">
  <b>⭐️ Star us on GitHub for the support</b>
</p>

## License

[Apache License 2.0](LICENSE)

## Contributors

<!-- NucBot -->

<table><tr><td align="center"><a href="https://github.com/NucBot"><img src="https://avatars.githubusercontent.com/u/110643717?v=4&s=100" width="100px;" alt="User NucBot"/><br/><sub>NucBot</sub></a></td><td align="center"><a href="https://github.com/canmingir"><img src="https://avatars.githubusercontent.com/u/54210920?v=4&s=100" width="100px;" alt="User canmingir"/><br/><sub>canmingir</sub></a></td><td align="center"><a href="https://github.com/322332"><img src="https://avatars.githubusercontent.com/u/16444899?v=4&s=100" width="100px;" alt="User 322332"/><br/><sub>322332</sub></a></td><td align="center"><a href="https://github.com/dependabot[bot]"><img src="https://avatars.githubusercontent.com/u/49699333?v=4&s=100" width="100px;" alt="User dependabot[bot]"/><br/><sub>dependabot[bot]</sub></a></td><td align="center"><a href="https://github.com/francisco-giancarelli-crombie"><img src="https://avatars.githubusercontent.com/u/104434958?v=4&s=100" width="100px;" alt="User francisco-giancarelli-crombie"/><br/><sub>francisco-giancarelli-crombie</sub></a></td><td align="center"><a href="https://github.com/Gulshanaggarwal"><img src="https://avatars.githubusercontent.com/u/58553401?v=4&s=100" width="100px;" alt="User Gulshanaggarwal"/><br/><sub>Gulshanaggarwal</sub></a></td><td align="center"><a href="https://github.com/CanPacis"><img src="https://avatars.githubusercontent.com/u/37307107?v=4&s=100" width="100px;" alt="User CanPacis"/><br/><sub>CanPacis</sub></a></td></tr><tr><td align="center"><a href="https://github.com/durulkoca"><img src="https://avatars.githubusercontent.com/u/134300732?v=4&s=100" width="100px;" alt="User durulkoca"/><br/><sub>durulkoca</sub></a></td><td align="center"><a href="https://github.com/halilcengel"><img src="https://avatars.githubusercontent.com/u/49736917?v=4&s=100" width="100px;" alt="User halilcengel"/><br/><sub>halilcengel</sub></a></td><td align="center"><a href="https://github.com/EnesKeremAYDIN"><img src="https://avatars.githubusercontent.com/u/46195766?v=4&s=100" width="100px;" alt="User EnesKeremAYDIN"/><br/><sub>EnesKeremAYDIN</sub></a></td><td align="center"><a href="https://github.com/russle-smith"><img src="https://avatars.githubusercontent.com/u/109499168?v=4&s=100" width="100px;" alt="User russle-smith"/><br/><sub>russle-smith</sub></a></td><td align="center"><a href="https://github.com/russellgray"><img src="https://avatars.githubusercontent.com/u/143818261?v=4&s=100" width="100px;" alt="User russellgray"/><br/><sub>russellgray</sub></a></td></tr></table>

<br/>

Generated by <a href="https://github.com/NucleoidAI/NucBot">NucBot</a>
