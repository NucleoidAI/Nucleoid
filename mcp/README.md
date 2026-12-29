# Nucleoid MCP server

This server lets any LLM client that speaks the
[Model Context Protocol](https://modelcontextprotocol.io) work with
[Nucleoid](../README.md). The model states facts, rules and constraints. The
runtime works out what follows from them, refuses a change that breaks a
constraint, and explains every value. It runs on your computer and needs no
account and no key.

A model starts a world with a program:

```nuc
class Room(this.name, this.temp, this.target = 21)
every Room.heating = .temp < .target
if any Room.temp > 40: throw "too hot"

hall = Room("hall", 18)
lab = Room("lab", 23)
Room.filter(.heating).map(.name)
```

The result holds the value of the last line, everything that was created, and
the id of the world:

```json
{
  "world_id": "w-jddy39",
  "value": ["hall"],
  "created": {
    "Room": {
      "hall": { "name": "hall", "temp": 18, "target": 21, "heating": true },
      "lab": { "name": "lab", "temp": 23, "target": 21, "heating": false }
    }
  }
}
```

With that id, the next run goes on in the same world. One fact changes, and the
rule follows:

```nuc
lab.temp = 19
```

```json
{
  "world_id": "w-jddy39",
  "value": 19,
  "changed": { "lab.temp": 19, "lab.heating": true }
}
```

`lab.temp = 90` would fail with `too hot` and change nothing. The model can also
ask `why lab.heating`, which lists the rules and facts behind a value, and
`suppose lab.target = 16: lab.heating`, which answers a what-if question without
changing the world.

## Install

**Download.** The files are on the
[releases page](https://github.com/NucleoidAI/Nucleoid/releases?q=mcp-v), under
the newest tag that starts with `mcp-v`.

| System | File |
| --- | --- |
| Claude Desktop on Windows and macOS | `nucleoid.mcpb`, which installs with a double-click |
| Windows | `nucleoid-mcp-windows-x64.zip` |
| macOS, Apple silicon and Intel | `nucleoid-mcp-macos.tar.gz` |
| Linux, x64 and Arm | `nucleoid-mcp-linux-x64.tar.gz`, `nucleoid-mcp-linux-arm64.tar.gz` |

An archive holds the program `nucleoid-mcp` and its license. Put the program
where it can stay. It is not signed, so macOS blocks a copy that a browser
downloaded until you run `xattr -d com.apple.quarantine nucleoid-mcp`.

**Build.** With [Rust](https://rustup.rs) 1.88 or later:

```console
cargo install --git https://github.com/NucleoidAI/Nucleoid nucleoid-mcp
```

## Connect a client

| Client | Setup |
| --- | --- |
| Claude Desktop | Open `nucleoid.mcpb`, or add the entry below through **Settings > Developer > Edit Config** |
| Claude Code | `claude mcp add nucleoid -- nucleoid-mcp` |
| ChatGPT desktop app | **Settings > MCP servers > Add server**, then **STDIO** |
| Codex CLI | `codex mcp add nucleoid -- nucleoid-mcp` |
| Gemini CLI | `gemini mcp add --scope user nucleoid nucleoid-mcp` |
| VS Code with Copilot | **MCP: Add Server** in the Command Palette, then a stdio command |
| Cursor | Add the entry below to `~/.cursor/mcp.json` |
| LM Studio | **Program > Install > Edit mcp.json**, then add the entry below |

```json
{
  "mcpServers": {
    "nucleoid": {
      "type": "stdio",
      "command": "nucleoid-mcp",
      "args": []
    }
  }
}
```

Give the full path of the program, such as `C:/Tools/nucleoid-mcp.exe`, unless
its folder is on the `PATH` that the client sees. A client that only reaches
remote servers, such as ChatGPT in a browser, cannot use this one.

Your own program can start the server too. With the
[OpenAI Agents SDK](https://openai.github.io/openai-agents-python/mcp/):

```python
import asyncio

from agents import Agent, Runner
from agents.mcp import MCPServerStdio


async def main():
    async with MCPServerStdio(params={"command": "nucleoid-mcp"}) as nucleoid:
        agent = Agent(name="Assistant", mcp_servers=[nucleoid])
        result = await Runner.run(agent, "Use Nucleoid: a is 2 and b is always a + 1. What is b when a becomes 5?")
        print(result.final_output)


asyncio.run(main())
```

## Tools

| Tool | What it does |
| --- | --- |
| `nucleoid_guide` | Returns a guide to the language, which a model reads before its first program |
| `nucleoid_run` | Runs code in a new world, or in the one named by `world_id`, and reports the result and every change |
| `nucleoid_inspect` | Shows the variables and instances of a world, the program that builds it, or the list of worlds |
| `nucleoid_undo` | Takes back the last change of a world |
| `nucleoid_docs` | Searches the documentation of the language |

A run is all or nothing. After an error or a broken constraint the world is as
it was, and the answer names the line. For a form that belongs to another
language it also says what to write instead. Some mistakes raise no error, such
as a misspelt property or a text compared with an instance. The answer points
those out in a note.

## Limits

| Option | Default | Meaning |
| --- | --- | --- |
| `--timeout SECONDS` | 10 | A run that takes longer is stopped |
| `--memory MB` | 1024 | A run that needs more memory is stopped |

- Programs can only compute. The language reaches no files, no network and no
  environment variables.
- Worlds live in memory. The server keeps the 64 used last and forgets them when
  the client stops it. It writes nothing to disk. To keep a world, ask the model
  for its program: `nucleoid_inspect` returns it with the view `source`.
- Each world has a process of its own, so a run that fails or is stopped affects
  no other world.

## Development

The server is a Rust package of its own in this folder. It uses the language
from the folder above, so it always speaks the version that it was built with.

```console
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

The tests run the examples of the guide and of this page, and talk to the server
in the 2025 and the 2026 revision of the protocol. A change to the language can
make them fail. Then the guide in `src/texts/guide.md`, a hint in
`src/hints/mistakes.rs` or a note in `src/pitfalls/` describes a behavior that
has changed.

To release a version, push a tag such as `mcp-v0.1.0`. The workflow
[`mcp.yml`](../.github/workflows/mcp.yml) tests and builds the server for every
system in the table above and attaches the files to a GitHub release.

## License

[Apache-2.0](../LICENSE)
