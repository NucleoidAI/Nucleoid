# Nucleoid Language Reference

Nucleoid is a logic programming language for LLMs.

A Nucleoid program is a set of statements that remain true. An assignment is not
an instruction that runs once and finishes; it is a relationship the runtime
records and maintains. Writing `c = a + b` states that `c` is the sum of `a` and
`b`, and that stays true as `a` and `b` change.

This document is the consolidated reference, assembled from the NUC documents.
See [NUC 0](nuc-0000.md) for the index and [NUC 1](nuc-0001.md) for the
conventions. `nucleoid.spec.md` is normative; where this document and the
specification disagree, the specification wins.

Each NUC is a language proposal. New or updated proposals get a fresh
`nuc-proposal` agent to draft, prototype, and rewrite equivalent executable
cases, followed by an independent fresh `nuc-evaluate` agent to check the
frozen candidate and compare lexer tokens per case without rewriting it.
A proposal is accepted when it has no compile errors, passes every test and
stays backward compatible; it is `Automatic-Accepted` when a policy check such
as the per-case token comparison fails, and its NUC records that result. Draft
or rejected proposals do not change this implemented reference. See
[NUC 1](nuc-0001.md#proposal-evaluation) and the
[automatic acceptance rule](../.claude/rules/proposals.instructions.md#automatic-acceptance-caller-only).

The entries below are abbreviated to the behaviour they state.
[examples.md](examples.md) covers the same ground as complete programs, each one
runnable as written.

## Contents

1. [Statements and State](#1-statements-and-state)
2. [Variables](#2-variables)
3. [Expressions](#3-expressions)
4. [Types and Instances](#4-types-and-instances)
5. [Properties](#5-properties)
6. [Class-Level Rules](#6-class-level-rules)
7. [Blocks and Scope](#7-blocks-and-scope)
8. [Control Flow](#8-control-flow)
9. [Functions](#9-functions)
10. [Transactions](#10-transactions)
11. [Built-in Objects](#11-built-in-objects)
12. [Reasoning Operations](#12-reasoning-operations)
13. [Error Reference](#13-error-reference)
14. [Syntax Summary](#14-syntax-summary)

## Comments

- Hash (`#`) line comments, `//` line comments through LF/EOF and non-nesting
  `/* ... */` block comments through their first closing delimiter are always
  available. [NUC 76](nuc-0076.md) introduced the C-style forms behind a
  `--c-style-comments` flag; the flag and Rust's `SyntaxOptions` were
  removed, and every program, interpolation, lexer, parser and `check` call
  reads them.
- Comment openers win over ambiguous regex delimiters, so `//` is a comment,
  not an empty regex, and `1 // 2 /` is `1`; `/(?:)/` supplies
  empty-matching behavior with pattern text `(?:)`, not an empty string. No
  `RegExp` constructor is added. Ordinary division, `/=`, nonambiguous
  regexes, quoted strings and template text retain their readings.
  Interpolation braces inside literals/comments are protected, and
  interpolation errors refer to original source positions. Outer template
  quoting is unchanged.
- Comments separate tokens, never combine them. Block LFs preserve layout
  except inside parentheses/brackets, where normal suppression applies.
  Comment text and internal whitespace contribute no indentation; only
  actual external whitespace does. Tabs keep width four; diagnostic columns
  still count original characters, including one per tab, with CRLF preserved.
- An unclosed block raises exact `SyntaxError: Unterminated block comment
  (line L, column C)` at its opening slash, before program execution.
- File execution and both interactive interfaces read comments. Plain input
  buffers open blocks through blank lines and command-looking text; EOF
  reports a remaining unclosed block once. Continuation and Terminal Ctrl-J
  use lexical headers, not punctuation inside comments, so `x = 1 # note:`
  runs at once. Existing REPL exit and error-recovery behavior remains
  unchanged.

## Terminal workspace

With terminal stdin and stdout, `nucleoid` opens a full-screen REPL with
Editor and Chat modes, a bottom multiline input, autocomplete, result history,
and mouse support. F1 selects Editor, F2 selects Chat, and Ctrl-Tab switches
between them; `.editor` and `.chat` do the same. Switching preserves runtime
state, input/result history and the unfinished draft, including selection and
undo history. Editor is the default mode. Chat is a local code/result
transcript, not AI chat; it makes no network calls.
Text, JSON and Table are alternate views of the same captured result;
switching views never reruns a program or changes its state.
Text resolves object results and lists containing objects to their JSON contents
by default, including nested lists; it never substitutes an opaque object ID.
The plain/piped REPL does the same without `--json`, including with `.json off`.
Non-object values retain their existing text format; `--json` or `.json on`
still forces JSON for all values. Circular structures report serialization
errors in default output too. Captured object contents remain unchanged when
the runtime is edited later. File execution and language string coercion are
unchanged.
Table rows union the keys of object-array results, preserve missing cells
separately from JSON nulls, and keep nested values in individual cells.
Serialization errors, runtime errors and assertion failures remain visible.
Black and charcoal surfaces keep the workspace subdued, with green focus
accents, a highlighted editor line and explicit error markers in history.
The status bar follows the focused pane and completion state; run and quit
shortcuts stay visible at the minimum supported size of 40 columns by 12 rows.
In Editor, when results and diagnostics cannot both fit, F4 switches their
shared pane while the input remains visible.

In Editor, Enter inserts a newline without changing pasted indentation,
including on empty lines. In Chat, unmodified Enter submits the complete input;
Shift-Enter inserts a newline when the terminal reports it distinctly.
F5 submits the complete input in either mode. Bracketed paste only edits the
input, never submits it. Ctrl-Enter also submits on non-Windows terminals
that report it distinctly. Native Windows input maps pasted LF to Ctrl-Enter,
so that key inserts a newline on Windows rather than submitting a partial pasted
program. Ctrl-J inserts an automatically indented newline when typing by hand.
Tab completes or inserts four spaces; with selected text it indents the selected
lines without replacing them.
Shift-Tab removes one leading indentation level from selected lines, or the
current line regardless of cursor position. A selection ending at the start
of a line leaves that line unchanged. Selection direction and cut/paste text
are preserved; each shifted line is an ordinary undoable editor edit.
Ctrl-Space opens suggestions. Ctrl-P / Ctrl-N navigates input history.
Use F6 or the view buttons for result formats, Ctrl-Up / Ctrl-Down for
earlier results, and F4 to focus the editor, results or diagnostics.
PageUp / PageDown and the mouse wheel scroll; focused-result Left / Right
(or Shift-wheel) moves across text or table columns.
PageUp / PageDown uses the focused result or diagnostic viewport, excluding
the table header from the page size in Editor. Subtle gutter scrollbars
indicate overflow without reducing content width. Selecting a history entry
without diagnostics returns diagnostic focus to its result. The autocomplete
popup captures mouse events across its full bounds; its wheel selects
suggestions, never the pane underneath.

Chat shows each submitted source followed by its captured result, including
serialization/runtime errors, assertion failures and enabled graph diagnostics.
Its compact input expands for multiline drafts. F4 switches only between input
and transcript; diagnostics appear inline. PageUp / PageDown and the wheel
scroll the transcript, Left / Right or Shift-wheel pans it horizontally, and
Home / End with transcript focus jumps to its start/end. Ctrl-Up / Ctrl-Down
jumps to the selected submission. New submissions scroll to the latest result;
rendering, resizing, changing modes and changing result formats never reruns
code. Tables appear as aligned text columns in the transcript.

Long buffers grow the focused editor to at most half the terminal while keeping
result content visible; focusing results or diagnostics restores the normal
editor height. Wide editors show the total line count beside the cursor position.
Autocomplete checks the accepted lexer's context up to the cursor, including
multiline strings, templates and `#`, `//` and `/* ... */` comments. No
suggestions appear inside those regions, even with Ctrl-Space; code after
closed literals and comments completes normally. Incomplete text after the
cursor does not affect suggestions before it.
Click/drag positions/selects editor text. `.help` documents all controls;
`.json`, `.table`, `.graph` and `.trace` accept optional `on` / `off` arguments.
`.undo`, in either mode and in the plain REPL, takes back the last input that
changed runtime state, while Ctrl-Z only undoes edits to the input; see
[Interactive session undo](#interactive-session-undo). `.redo` brings back
what `.undo` took back, while Ctrl-Y only redoes edits; see
[Interactive session redo](#interactive-session-redo). `.load FILE` runs a
file in the session as one input; see
[Interactive file loading](#interactive-file-loading). `.save FILE` writes
the inputs that built the session's state to a file; see
[Interactive session saving](#interactive-session-saving). `.state` lists
the variables and instances that the session holds; see
[Interactive state listing](#interactive-state-listing). `.dot` prints the
session's logic graph as a Graphviz DOT digraph; see
[Interactive Graphviz output](#interactive-graphviz-output). `.trace` turns
the error traces of the inputs that follow on or off; see
[Interactive error trace toggle](#interactive-error-trace-toggle).
`.steps` sets or shows the step limit of the inputs that follow; see
[Interactive step limits](#interactive-step-limits). `.now` fixes or shows
the time that the inputs that follow read; see
[Interactive fixed clock](#interactive-fixed-clock). `.errors` sets or shows
whether the inputs that follow report their errors as text or as JSON
lines; see [Interactive JSON diagnostics](#interactive-json-diagnostics).

Use `--plain` for the previous line-oriented REPL. Non-terminal stdin or stdout
automatically uses that interface, preserving piped input, blank-line/EOF
submission, JSON output, graph output and command recovery. Only that line
REPL has `.bail`, whose `.bail on` ends the session at its first error with
exit status 1; see [Interactive bail on error](#interactive-bail-on-error).
Running a source file is unchanged. The terminal workspace changes no
language syntax, runtime semantics or generated specification/dataset
records.

---

## 1. Statements and State

- A statement is run against the state and changes it.
- An assignment records a relationship, not just a result.
- An expression statement returns its value.
- Statements are applied in the order received; when two assign the same target, the last one holds.
- At the top level, the rules follow each statement before the next one runs. Several assignments that have to happen at once stand in a `together:` suite; see [Simultaneous updates](#simultaneous-updates).
- What happens once, each time a condition turns true, is an event rule, `when CONDITION: SUITE`. It acts when the rules have followed a statement; see [Event rules](#event-rules).
- One statement per line, or several on a line separated by `;`.
- Every statement runs in a transaction.

```
i = 1
```

```
k = 1
k
```

- Returns `1`.

### Colon-led assertion statements (Accepted NUC 45)

- Accepted [NUC 45](nuc-0045.md) adds
  `assert: actual, expected` as an optional statement spelling of the existing
  two-argument `assert(actual, expected)` helper.
- Both lower to the same call expression statement. Arguments run once,
  left to right, with the same deep equality, failure collection, counters
  and transaction behavior. A check is not a standing model rule, graph
  observer, or replacement for the preceding program result.
- Ordinary calls remain supported in every existing context and retain
  their existing argument-count behavior. The colon-led form requires two
  expressions and one separating comma, with no extra/trailing comma,
  truthiness mode, generic bare call, new keyword, or layout continuation.
- Typed declarations win first: `assert: int` remains a declaration with
  `ReferenceError("Missing definition")`. Bindings, parameter annotations,
  fields and keys named `assert` remain unchanged. Direct identifier calls
  named `assert` invoke the helper even when the name is bound.
- The accepted [specification contract](../nucleoid.spec.md#colon-led-assertion-statements)
  and five appended entries cover values, reasoning exclusion, scopes,
  returns, evaluation order, caught errors and rollback.
  The executable reference counterpart is
  `Nucleoid preserves assert names and declarations beside compact checks`.
- Independent evaluation accepted all 603 paired cases: eight use fewer
  lexer tokens, 595 are unchanged, and none increased. All 2,736 protected
  assertions executed and all 48 explicit expected returns matched.

```
assert(record.amount, 3)
assert: record.amount, 3
```

Full detail: [NUC 2](nuc-0002.md).

---

## 2. Variables

### Assignment

- A variable is created by assigning to it; no keyword is required.
- An assignment evaluates to the assigned value.
- A declaration with a type but no value is rejected.

```
a: int
```

- Raises `ReferenceError("Missing definition")`.

### Dependency

- Naming a variable on the right-hand side establishes a dependency.
- Dependents re-evaluate when a dependency changes.
- Dependencies are transitive.
- Queued upstream dependencies settle before their dependents, even after an upstream declaration is replaced.
- Re-evaluation preserves declaration priority; only an explicit re-declaration changes it.

```
a = 1
b = 2
c = a + b
```

- `c` is `3`; after `a = 2`, `c` is `4`.

### Re-assignment

- Assigning again discards the previous dependencies and records the new ones.

```
c = a + 3
c = b + 3
```

- `c` now follows `b`, not `a`.

### Self-reference

- A variable's own occurrence on the right is read as its current value.
- This is not a cycle.

```
radius = 10
radius += 10
```

- `radius` is `20`.

### Read-only state versions

- [NUC 53](nuc-0053.md) defines automatic, read-only variable/property history.
  The [root specification](../nucleoid.spec.md#read-only-state-versions)
  provides postfix `@0`,
  `@1`, ... and contextual aliases `@first`, `@last`, `@previous`.
- Zero is oldest and indexes remain stable for a slot's full lifetime.
  Record only actual changes, including reactive updates; equal writes and
  reads add nothing. Retain all entries across runs until deletion/clear.
  Transactions restore histories with their state writes.
- Resolve the innermost local or underlying object identity/property slot,
  not a textual alias. Local histories end with their existing scope frame.
  Missing/out-of-range entries defer to Null and remain reactive.
- Results are ordinary Values: list values are copies, objects retain identity
  and can expose later mutations. A real property of a returned object remains
  writable. Direct selected-slot writes/deletes and historical-list write-backs
  raise `TypeError("State versions are read-only")`.
- No negative selectors, dot-history aliases, globally reserved selector words,
  deep snapshots, wrappers, hidden fields or JSON changes are added.
  Ordinary `.first`, `.last`, `.previous`, `.value`, negative list indexing
  and manual history-emulation syntax remain supported.
- [NUC 292](nuc-0292.md) keeps a version of a list or a text that changes at its
  start or its end as the difference from the version before it, so all versions
  of a long log can stay:

```
def tidy(names, extra):
    names.push(extra)
    names.shift()
    return [names, names@first, names@1]
team = ["ada", "bo"]
[tidy(team, "cy"), team]
```

- This is the complete
  `Nucleoid keeps the versions of a list that a function changes` program in
  `tests/reference.md`, without its title and expected-return metadata; it
  returns `[[["bo","cy"],["ada","bo"],["ada","bo","cy"]],["ada","bo"]]`. A
  parameter has versions of its own. The function changes its copy of the list,
  so `team` stays as it was.
- On average, `push`, `append`, `pop`, `xs.length`, `xs[i]`, `at`, `first()` and
  `last()` cost the same for a long list as for a short one. So does a rule that
  reads nothing else of a log. `log := log.concat([x])` and `text += "..."` take
  time in proportion to the whole value. A text that changes in the middle, and a
  list inside another value, as in `view = [log, 1]`, are still kept whole at each
  change. The [root specification](../nucleoid.spec.md#growing-lists-and-texts)
  has the bounds.
- The executable reference entry is `State versions expose zero based variable
  history`; six specification cases and the README/examples entries retain
  their supplied accepted counterparts and all 69 assertions.
- Four self-contained training records in `dataset/nucleoid.synth.33.jsonl`
  bring the canonical synthesized corpus from 1,125 to 1,129 records, preserving
  every historical record and leaving pending split 32 excluded.

### Compound arithmetic assignment

- Accepted [NUC 13](nuc-0013.md) defines `+=`, `-=`, `*=`, `/=`, and `%=`.
- `target op= expression` lowers to `target = target op (expression)`.
- Compound syntax has the existing assignment precedence and right associativity; it is not a new imperative update path.
- A target is a name or a plain dotted path rooted in a name, `$Class`, `this`, or `self`; class and receiver roots require a property.
- Parentheses may group a path, but calls, indexes, slices, and assignment expressions inside a target are unsupported.
- Self-reference reads the current value while other right-hand references remain tracked; `.value` still takes a snapshot.
- Local parameters, property receivers, expression return values, graph keys, and transaction rollback are unchanged.
- Class-level self-reference remains `TypeError("Circular Dependency")`; compound syntax does not make it a one-time update.
- These forms passed independent per-case evaluation; existing assignment syntax remains valid.
- [NUC 64](nuc-0064.md) adds `**=` to this family: `target **= expression`
  lowers to `target = target ** (expression)` under the same target, bound,
  precedence, relationship and rollback rules, and diagnostics name it `'**='`.

```
amount = 10
step = 2
amount += step
```

- `amount` is `12`; after `step = 3`, it is `15`.
- `amount += step.value` makes it `18`; a later `step = 5` leaves it `18`.
- The executable counterpart is `Nucleoid preserves compound assignment relationships` in `tests/reference.md`.

### Logical compound assignment

- [Accepted NUC 26](nuc-0026.md) defines optional `&&=` and `||=` as one token
  each; every paired case passed independent evaluation without an increase.
- `target &&= rhs` lowers exactly to `target = target && (rhs)`;
  `target ||= rhs` lowers exactly to `target = target || (rhs)`.
- The full right operand keeps assignment precedence and right associativity;
  `a ||= b &&= 9` means `a = a || (b = b && 9)`.
- A standing assignment always installs the expanded relationship, even when
  logical evaluation skips the right operand. It is not a JavaScript-style
  conditional write.
- Logical operators keep operand values and short-circuiting. Existing
  null/deferred handling and pre-evaluation `.value` freezing are unchanged;
  snapshot reads may still occur in a skipped logical operand.
- The same plain-path validation permits at most 128 dotted links across
  grouped paths, rejects computed targets before cloning, and shares the
  existing expression/statement nesting budget.
- Local parameters, `this`/`self`, property self-reference, class-level cycle
  errors, expression returns, dependencies, rollback, graph keys and canonical
  expanded rendering retain the existing assignment behavior.
- All arithmetic compound forms remain valid. The expanded symbolic and word
  forms also remain supported, for example `enabled = enabled || fallback`,
  `enabled = enabled or fallback`, `ready = ready && allowed`, and
  `ready = ready and allowed`.
- The executable counterpart is
  `Nucleoid preserves logical compound assignment relationships` in
  `tests/reference.md`.
- New variants in the exhaustive public Rust `Token` enum are source-breaking
  for downstream exhaustive matches. A human must decide the API semver action;
  no version or dependency change is part of this revision.

### Member compound assignment

```
train = {at: {name: "ford" next: {name: "mill" next: {name: "depot"}}}}
here = train.at.name
assert: here, "ford"
train.at .= next
assert: here, "mill"
train.at .= next
here
```

- [NUC 240](nuc-0240.md) adds `target .= chain`, an optional spelling of
  `target = target.chain`, as Raku writes its mutating method call: the
  target updates itself through its own members. `train.at .= next` is
  `train.at = train.at.next`, and `name .= trim().toUpperCase()` is
  `name = name.trim().toUpperCase()`.
- This is the complete `Nucleoid preserves member compound assignment relationships`
  program in `tests/reference.md`, without title or expected-return metadata;
  its expected return is `"depot"`. `here` reads `train.at.name`, so each
  step moves it on, to `"mill"` and then to `"depot"`.
- Targets are those of the compound assignments above. The chain starts
  with a property and goes on with any members, picks, subscripts, calls
  and version selectors; nothing may continue it, so `s .= trim() + "x"`
  raises `SyntaxError("Unexpected '+'")`.
- The parser builds the tree of the written-out form, so the assignment
  depends, re-evaluates, renders, explains and rolls back as that form
  does. The authoritative contract is the
  [member compound assignment](../nucleoid.spec.md#member-compound-assignment)
  section.

### The value property

- `.value` reads the current value and records no dependency.
- Its snapshot remains fixed inside lists, object literals, templates, and slices when other dependencies update.
- It breaks what would otherwise be a cycle.
- The value of a `null` property is `0`.

```
goldenRatio = 1.618
altitude = 10
width = goldenRatio.value * altitude
```

- `width` is `16.18`; unchanged by `goldenRatio = 1.62`; becomes `161.8` after `altitude = 100`.

### Value assignment

- [NUC 66](nuc-0066.md) adds `target := expression`, an action taken once
  beside the standing declarations that `=` makes, as `:=` assigns in Go and
  Pascal. `:=` is one token.
- The expression is evaluated once in the current scope and the value is
  assigned exactly as `target = literal` would assign it. The value is what
  `target = expression` would store at that moment, including `null` for a
  null read.
- Nothing is recorded as a dependency: not the reads of the expression, the
  functions, methods and callbacks it calls or the path to the target, and
  not for an enclosing `if`, block or declaration. Later changes to those
  inputs leave the target alone.
- At the top level the target becomes a stated fact that replaces any
  standing relationship it had; its dependents still update, and `why` shows
  `target = literal` with state `stated`. In a `for` body, an `if` branch or a
  block it is carried out without being filed, as `=` is there, so a standing
  `if` repeats it whenever its branch runs.
- Targets follow the compound assignment rules: names and dotted paths
  rooted in a name, `$Class`, `this` or `self`. Other targets raise
  `SyntaxError("Invalid value assignment target")`. Outside a class-level
  rule, a class-level target raises
  `TypeError("Cannot use ':=' on a class-level property")`; inside one,
  `$Class.property := expression` sets that instance's property.
- `:=` is a statement only. `` `${x:=2}` `` still renders `x`, and every other
  colon keeps its reading.

```
stock = 10
qty = 3
low = stock < 8
stock := stock - qty
qty = 5
```

- `stock` is `7` and `low` is `true`; `qty = 5` does not take `stock` again.
  With `stock = stock - qty`, the same change would make `stock` `2`.
- The executable counterpart is
  `Nucleoid separates one-shot actions from standing laws` in
  `tests/reference.md`; the root contract is
  [Value assignment](../nucleoid.spec.md#value-assignment).

### Nullish value assignment

- [NUC 144](nuc-0144.md) adds the statement `target ??:= expression`:
  perform the existing one-shot `:=` action only when the target's ordinary
  current value is Null or Undefined. False, either zero sign, empty text,
  NaN and every other supplied value skip without evaluating the RHS.
- A skip changes no declaration, identity, history or dependencies. Existing
  target relationships stay live. A take keeps `:=`'s effects, storage,
  scope, constructor naming, target timing, instance-rule and transaction
  semantics, including RHS null-read settlement.
- The guard, target and taken expression, including called code and structural
  reads, are isolated from all enclosing tracking frames. Guard null reads
  cannot defer a constant fill. No standing conditional guard is installed.
- Use the same grouped paths and bounds as `:=`. Unbound root names remain
  errors; missing ordinary object properties may be filled. Existing class,
  read-only-version, invalid-owner and forbidden-property errors still apply.
- `??:=` is two existing tokens, `??` then `:=`, with ordinary inter-token
  spacing or comments permitted. It is statement-only, not an assignment
  expression or a new meaning for `??=`. Public expression parsing and
  ignored interpolation suffixes retain their old behavior.
- The executable reference case is
  `Nucleoid keeps nullish assignment guards isolated`; see the
  [root contract](../nucleoid.spec.md#nullish-value-assignment).

### Truthy value assignment

- [NUC 151](nuc-0151.md) adds only `target &&:= expression`: take one
  ordinary `:=` action when the target's current value is truthy. Null,
  Undefined, false, both zero signs, NaN and empty text skip; empty
  containers and every other truthy value take.
- A skip evaluates no RHS and changes no assignment, declaration, identity,
  history or dependency. A take retains `:=`'s effects, RHS null settlement,
  receiver, target timing, constructor naming, scopes and transactions.
- A top-level take files a literal and replaces the target law. In a
  standing `if` or other imperative body it is carried out without replacing
  that law. In this example `gate.source = 8` recomputes the original law,
  giving `9`, not `12`.
- Isolate target lookup, guard, RHS and called code from dependency tracking;
  restore guard null/undefined-read flags even on errors. Target validation,
  read-only versions, forbidden properties, class boundaries and resource
  limits still apply even when a value would skip.
- Use existing `&&` then `:=` tokens only at an expression-statement head's
  own level. Grouping, ordinary spacing and comments are permitted; nested
  expressions, public expression parsing and ignored interpolation suffixes
  retain their readings. `&&=`, `||=`, `:=`, `??:=` and `??=` errors do not
  change; no `||:=` is introduced.

```
class Gate
gate = Gate()
gate.source = 2
gate.target = gate.source + 1
enabled = false
if enabled:
    gate.target &&:= 12
assert(gate.target, 3)
gate.source = 4
assert(gate.target, 5)
enabled = true
assert(gate.target, 12)
gate.source = 8
assert(gate.target, 9)
gate.target &&:= 0
assert(gate.target, 0)
gate.target &&:= missing
assert(gate.target, 0)
1
```

- The complete executable reference case is
  `Nucleoid keeps truthy assignment guards isolated`; see the
  [root contract](../nucleoid.spec.md#truthy-value-assignment).

### Solve statements

- [NUC 249](nuc-0249.md) adds `solve target in domain: goal`, which searches
  for a fact that makes a goal hold. It gives the target the first candidate
  of the domain for which the goal is truthy once the rules have followed
  the change. `solve a in xs, b in ys: goal` solves for several targets
  together, the first target varying slowest.
- The domain is a collection as in the quantifiers: a list, a range, a
  reasoning selection or a declared class, whose instances are the
  candidates in population order. Null has no candidate, and any other value
  raises `TypeError("<domain> is not a collection")`. Every domain is
  evaluated once, before the first trial.
- Each trial is hypothetical, as a `suppose` block is: the targets take
  their candidates, the rules propagate, the goal is tested and everything
  is rolled back, state versions and local bindings included. A combination
  for which a rule or the goal throws a value is passed over. Any other
  error ends the search and is raised.
- The answer is assigned once, as `target := literal` assigns it: at the top
  level it is a stated fact that does not follow later changes. The
  statement's value is the assigned value, or a list of them.
- When no candidate meets the goal, the statement raises
  `TypeError("solve found no value for <target>")` and the model keeps its
  state. One run tries at most 100,000 combinations.
- The statement records no dependency, so it searches only when it runs. In
  the branch of a standing `if` it runs again whenever a change makes the
  condition true:

```
cost = 4
price = 7
profit = (price - cost) * (100 - price * 2)
if profit < 700: solve price in [19, 22, 28]: profit >= 750
cost = 10
assert: price@previous, 19
cost = 12
[price, profit]
```

- This is the complete
  `Nucleoid solves again whenever a standing condition turns true` program in
  `tests/reference.md`, without its title and expected-return metadata; it
  returns `[28,704]`. At a cost of 10 the price of 19 earns 558, so the rule
  searches again: 22 earns 672, and 28 earns 792. The previous price is
  still `19`, because the failed trials left no version. At a cost of 12 the
  same price earns 704, so nothing is searched, although a new search would
  ask for 750.
- Targets are those of `:=` without parentheses: names and dotted paths
  rooted in a name, `$Class`, `this` or `self`. In a class-level rule the
  statement runs for one instance, which `$Class` names.
- `solve` stays an ordinary name: without the header's colon, `solve x in xs`
  is still two statements. A header needs its goal on the same line, and as
  after `=`, `is` compares in a goal only inside parentheses.
- The authoritative contract is the
  [solve statements](../nucleoid.spec.md#solve-statements) section.

### Maximize and minimize statements

- [NUC 252](nuc-0252.md) adds `maximize target in domain: value` and
  `minimize target in domain: value`, which search for the fact with the
  best consequence. They give the target the candidate of the domain for
  which the value is the largest, or the smallest, once the rules have
  followed the change. `maximize a in xs, b in ys: value` chooses for
  several targets together, the first target varying slowest.
- They are [Solve statements](#solve-statements) with a value to compare in
  place of a goal: targets, domains, hypothetical trials, refused candidates
  and the assignment of the answer are the same. Every combination is tried,
  and the values compare as the keys of `maxBy` and `minBy` do, so the first
  of equal values wins.
- A value that cannot be compared, `null` included, ends the statement with
  `TypeError("<value> is not comparable")`. `minBy` counts a `null` key as
  `0`, so there a candidate that nobody knows anything about wins over every
  positive value. `domain.filter(...)` leaves such candidates out, and so
  does a rule that throws for them.
- When no candidate is left, the statement raises
  `TypeError("maximize found no value for <target>")`, and with more than
  100,000 combinations `TypeError("maximize tries at most 100000 combinations")`
  before its first trial. The model keeps its state in every error.
- The answer is assigned once and records no dependency, so the statement
  chooses again only when it runs again, as in the branch of a standing
  `if`:

```
shot = 9
keeper = 5
gap = Math.abs(shot - keeper)
if gap > 1: minimize keeper in [4.5, 4.75, 9.5]: gap
maximize shot in [8, 5, 7, 6]: gap
assert: shot@1, 7
shot = 4
[shot, keeper, gap]
```

- This is the complete
  `Nucleoid minimizes again whenever a standing condition turns true` program
  in `tests/reference.md`, without its title and expected-return metadata; it
  returns `[4,4.75,0.75]`. A goalkeeper covers one meter to each side, so
  the standing rule moves the keeper only when the ball would pass out of
  reach: for a ball at 9, from 5 to 9.5. The rule also runs in every trial
  of the choice of the shot, which therefore looks one move ahead. For a
  ball at 8 the keeper stays at 9.5, which leaves a gap of 1.5. For a ball
  at 5, 7 or 6 it moves to 4.75, which leaves 0.25, 2.25 or 1.25. So 7 is
  the best shot. `shot@1` is that answer, because the trials left no
  version. When the ball moves to 4, the gap is 0.75 and nothing is chosen,
  although a keeper at 4.5 would be closer: the position is a fact.
- `maximize` and `minimize` stay ordinary names: without the header's colon,
  `maximize x in xs` is still two statements. As in a goal, `is` compares in
  a value only inside parentheses.
- The authoritative contract is the
  [maximize and minimize statements](../nucleoid.spec.md#maximize-and-minimize-statements)
  section.

### Backward chaining goal queries

- [NUC 282](nuc-0282.md) adds the stage `goal |> ways`, which asks the rules
  backward: what would it take for `goal` to hold? Its value is a list of
  ways, and a way is the list of the conditions that are still missing, as
  text. All conditions of a way are needed, and one way is enough.
- Four forms reason about a conclusion, and each answers another question:
  - `why goal` explains the value that is there: which rules and facts led
    to it.
  - `suppose fact = value: goal` tells what the goal would be after a change
    that the program names.
  - `solve fact in domain: goal` tries the candidates that the program gives
    and assigns the first one that meets the goal.
  - `goal |> ways` names what is missing. It needs no candidates, chooses no
    value and changes nothing.
- As before every stage, a goal with a quantifier, `??`, `? :` or
  `A if C else B` stands in parentheses: `(all d in Door: d.opens) |> ways`.
  Without them the stage belongs to the condition of the quantifier, and since a
  list counts as true, `any k in C: k.p > 3 |> ways` is `true` as soon as `C`
  has a member.
- The query follows the rules of variables, properties and classes, standing
  `if` statements with `else if` and `else`, and `any`, `all` and `none`
  through the members of their collection. It stops at facts, and it names
  every test that it cannot work back, such as arithmetic or a function call, as
  it stands. An [event rule](#event-rules) is not worked back either, but the
  query asks for what its suite would change: with `when paid: stock -= 1`,
  `paid and stock == 10 |> ways` also asks for `stock==10`.
- `[[]]` means that the goal holds already, and `[]` that the query finds no
  way. A session prints both as an empty line; `.json on` or the `length` of the
  list, 1 or 0, tells them apart. A condition that holds is left out, unless the
  way moves what it rests on.
- A declaration of a query follows the facts, the rules and the population:

```
class Door(powered):
    this.powered = powered
card = false
code = 1
$Door.opens = $Door.powered and (card or code == 7)
vault = Door(true)
plan = vault.opens |> ways
assert: plan, [["card"], ["code==7"]]
vault.powered = false
assert: plan, [["vault.powered", "card"], ["vault.powered", "code==7"]]
opened = suppose:
    vault.powered = true
    code = 7
    vault.opens
[opened, vault.opens]
```

- This is the complete
  `Nucleoid asks its rules backwards and confirms a way in another world`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `[true,false]`. The vault opens with power and either
  the card or the code 7. While it has power, `plan` asks for one of the two.
  Without power both ways ask for the power as well. The `suppose` block then
  meets every condition of the second way in another world, where the vault
  opens. In the model itself it stays closed.
- When every condition of a way holds and nothing else has changed, the goal
  holds. A change gives a variable or a property another value. It does not
  delete one, nor replace an object that a path goes through, nor give an
  instance the `id` of another one.
  [Limits and exceptions](nuc-0282.md#limits-and-exceptions) shows the
  five exceptions, and what the list leaves out or asks too strictly. Above
  all, it proposes no instance that would have to be created, no fact that
  would have to become unknown, and no other object for a reference, an index
  or a key, unless the goal names it.
- The stage ends its pipeline, and `ways` stays an ordinary name everywhere
  else. A binding of that name shadows the stage with
  `TypeError("ways is not an operation")`.
- The authoritative contract is the
  [backward chaining goal queries](../nucleoid.spec.md#backward-chaining-goal-queries)
  section.

### Theorem statements

- [NUC 287](nuc-0287.md) adds `theorem name: proposition`, which names a
  proposition about the model and decides it where it stands. The
  proposition is evaluated in a hypothetical world, as a `suppose` block is:
  when it is `true` the theorem is proved and the statement goes on, when it
  is `false` the statement raises `TypeError("theorem <name> is false")`,
  and any other value raises
  `TypeError("theorem <name> is not a proposition")`.
- A proposition that is a universal chain, `all` or `every` quantifiers
  nested in one another, or a `none` quantifier, which also ends a chain,
  names the members that refute it:
  `theorem below: all x in xs: all y in ys: x < y` with `xs = [1, 5]` and
  `ys = [7, 3]` raises
  `TypeError("theorem below is false for x = 5.0, y = 3.0")`. Each value is
  written as an error trace writes it, and a guard of a guarded quantifier
  is tested before the chain goes on. The call
  `all(x < y for x in xs for y in ys)` with its
  [generator argument](#generator-arguments) names the same two members.
- Nothing that the proposition does remains, whatever the verdict, and the
  statement records no dependency. So a proved theorem changes nothing in a
  program, and the theorem is decided each time its statement runs, not
  after a later change. In the branch of a standing `if` it is decided
  whenever the branch runs:

```
limit = 3
x = 1
seen = []
if x > 0:
    theorem small: x < limit
    seen.push(x)
x = 2
try: x = 5
catch: assert: error, "TypeError: theorem small is false"
limit = 1
[x, seen]
```

- This is the complete
  `Nucleoid decides a theorem again whenever a standing branch runs` program
  in `tests/reference.md`, without its title and expected-return metadata;
  it returns `[2,[1,2]]`. When `x` becomes 2 the branch runs, the theorem is
  proved and the list grows. When `x` is to become 5 the theorem is
  refuted, and the error rolls the change back, as a `throw` in the branch
  would. When `limit` falls to 1 nothing is decided, although `small` would
  now be false for 2: a theorem is a check where it stands, not a law.
- The statement's value is `null`, and like an assertion it leaves the value
  of a program, a block or a function to the statements around it.
- `theorem` stays an ordinary name, and every input that was accepted keeps
  its reading: the theorem reading comes only after every accepted run of
  the parser has failed, apart from the run of
  [subscript selector arguments](#subscript-selector-arguments), which
  follows it with a theorem reading of its own. So `theorem t: flag`, whose
  proposition is one bare name, stays the name `theorem` beside the typed
  declaration `t: flag` unless another theorem statement or an
  [example statement](#example-statements) needs the theorem or example
  reading; write `theorem t: (flag)`. As in a solve goal, `is` compares in
  a proposition only inside parentheses.
- The authoritative contract is the
  [theorem statements](../nucleoid.spec.md#theorem-statements) section.

### Example statements

- [NUC 290](nuc-0290.md) adds `example: proposition`, the unnamed form of a
  theorem statement, after Lean's `example : P`. The proposition is decided
  exactly as a theorem's is, in a hypothetical world: when it is `true` the
  example is proved and the statement goes on, when it is `false` the
  statement raises `TypeError("example is false")`, which names the members
  that refute a universal chain, and any other value raises
  `TypeError("example is not a proposition")`.
- An example checks a worked example of a definition without a name of its
  own:

```
def shipping(weight):
    return weight > 10 ? 15 : 5
example: all w in [1, 5, 10]: shipping(w) == 5
try: example: all w in [8, 10, 12]: shipping(w) < 10
catch: assert: error, "TypeError: example is false for w = 12.0"
shipping(11)
```

- This is the complete
  `Nucleoid checks worked examples of a function without naming them`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `15`. The first example is proved for every weight
  that it lists. The second is refuted by the weight 12, which costs 15 to
  ship, and the refutation names it.
- Everything else is the theorem statement's: nothing that the proposition
  does remains, the statement records no dependency and is decided each
  time it runs, and its value is `null`, so it leaves the value of a
  program, a block or a function to the statements around it.
- `example` stays an ordinary name, and every input that was accepted keeps
  its reading: the example reading comes only after every accepted run of
  the parser, the theorem reading included, has failed, apart from the
  reading of [event rules](#event-rules) and the run of
  [subscript selector arguments](#subscript-selector-arguments), which
  follow it with an example reading of their own. A header begins a
  statement only where `defer:` can: first on its line, after a `;`, or as
  the body that a `:`, a `{`, `then` or `else` opens. After other words on
  its line it is none, so `repeat 3 as example: xs.push(example)` stays the
  [repeat as](#repeat-as) loop of the variable `example`. A line shaped like
  a typed declaration is never an example statement: `example: flag`, whose
  proposition is one bare name, stays the typed declaration
  `example: flag`, so write `example: (flag)`, and `example: int = 5`, a
  name and `=` after the header, keeps its error. As in a solve goal, `is`
  compares in a proposition only inside parentheses.
- The authoritative contract is the
  [example statements](../nucleoid.spec.md#example-statements) section.

### Simultaneous updates

- [NUC 256](nuc-0256.md) adds `together:` with an indented suite, whose
  assignments happen at once. The suite computes every value from the world as
  it was before, then all its facts change, and only then do the rules run,
  upstream first, and a rule that reads several of the facts once for all of
  them. A rule sees the world before the event or after it, never halfway
  through.
- No assignment in the suite sees another one, so `left = right` with
  `right = left` swaps two facts, and a loop over a population computes each
  next state from the old ones.
- The suite holds assignments of every form, `if`, `for`, `repeat COUNT`,
  `repeat COUNT as NAME`, `throw`, `pass` and expression statements. Every other
  statement raises `SyntaxError("Cannot use <statement> inside together")`.
- All assignments there assign once, as `:=` does: at the top level each fact
  becomes a stated fact, and where assignments are only carried out, as in a
  loop or in the branch of an `if`, a law of the fact stays. Parameters and loop
  variables are not facts and take their values at once.
- A rule that throws refuses the event as a whole, and the model stays as it
  was:

```
x = 1
y = 1
trail = []
if x: trail.push([x, y])
if x == 2 and y == 1: throw "wall"
def move(right, up):
    together:
        x += right
        y += up
move(1, 1)
try: move(0, -1)
catch: assert: error, "wall"
move(1, 0)
trail
```

- This is the complete
  `Nucleoid moves a robot diagonally past a wall and records each event once`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `[[1,1],[2,2],[3,2]]`. The field to the right of the
  robot is a wall. The first move is a diagonal one. Assigned one after the
  other, `x` and `y` would lead it through the wall. Assigned together they do
  not, and the trail gains one entry instead of two. The second move ends in the
  wall, so the rule refuses it. The trail loses the entry that it had already
  gained, and the third move starts from `[2,2]`.
- A suite assigns each fact at most once. A second assignment raises
  `TypeError("Cannot assign '<fact>' twice inside together")`, because `n += 1`
  in a loop would silently count once. Add up in one expression, or in a
  parameter or a loop variable, and assign the result.
- Nothing may change while the values are computed. A function that the suite
  calls and that assigns a fact, a `push`, or a new instance raises
  `TypeError("Cannot change '<name>' while together computes its values")`.
  Lists and plain objects may be created.
- `together` stays an ordinary name. `together: int` is a typed declaration, and
  `else together:` still means `elif together:`.
- The authoritative contract is the
  [simultaneous updates](../nucleoid.spec.md#simultaneous-updates) section.

### Is assignments

- `target is value` is a spelling of `target = value` for variables and
  properties. [NUC 93](nuc-0093.md) introduced it behind an
  `--is-assignment` flag; the flag and Rust's `SyntaxOptions` were removed,
  so `a is good` assigns rather than reading as the three statements `a`,
  `is` and `good`.
- The statement form is a name or a dotted path that `:=` accepts, then
  `is` on the same line, then a token that can begin an expression. After
  `is`, a `:`, `=`, `:=`, `+=` or other operator, a keyword such as `if`, or
  the end of the line keeps the accepted reading, so `a is: T`, `a is = 5`
  and `a is` are unchanged.
- The value is parsed and evaluated exactly as the value of `=`: `a is 5`,
  `o.x is "good"`, `this.total is total * 2`, `$Order.state is "open"`,
  `a is b = c` and `a is suppose:` with a body build the trees of their `=`
  spellings and render as them.
- Quotes are optional around a word. A value of exactly one bare identifier
  reads the local, variable, class, function or built-in of that name when
  one exists, and otherwise stores its own text: `a is good` stores `"good"`
  until something defines `good`, then follows it, and returns to `"good"`
  when it is deleted. `a is "good"` and `a is 'good'` are ordinary strings,
  and `a is (good)` requires `good` to be defined.
- It applies wherever a statement can start, including blocks, bodies and
  constructors, but never inside an expression, so `is` comparisons in
  conditions and parentheses work beside it: `flag is (value is EXACT)`.
- A word assignment renders as `a is good` in graph keys and in `why` and
  `affects`; every other one renders as its `=` spelling. Malformed values
  report the errors of their `=` spellings.
- A class reference without a property is not a target, so `$Order is 5`
  keeps its accepted reading, but `$Human is mortal` with exactly one name
  after `is` is the predicate sentence of
  [NUC 98](nuc-0098.md), which states `$Human.mortal = true`; see
  [Class-Level Rules](#6-class-level-rules).

```
status is OPEN
label is "shipped"
count is 2 + 3
OPEN = "open"
```

- `status` is `"OPEN"` until `OPEN = "open"`, then `"open"`; `label` is
  `"shipped"` and `count` is `5`. Grammar, the statements whose NUC 86
  readings changed and edge cases are in the authoritative
  [is assignments](../nucleoid.spec.md#is-assignments) section.

Full detail: [NUC 93](nuc-0093.md).

### Conditional words

- [NUC 94](nuc-0094.md) extends `is` assignments: a branch of a conditional
  value can be a bare word, in either spelling. NUC 94 introduced it behind
  a `--conditional-words` flag; the flag was removed with the other syntax
  options, so every `is` assignment reads its word branches.
- The word positions are the value and both branches of a conditional in a
  word position, so in `a is A if c1 else B if c2 else C`, `A`, `B` and `C`
  are words. A branch is a word when it is exactly one identifier token;
  `1`, `"text"`, `true`, `(A)` and `A.x` are not.
- Conditions are never words, and neither is anything inside parentheses,
  positional call arguments or other operators: `a is (A if c else B)` reads
  `A` or `B` as `a = (A if c else B)` does. List items, dictionary values and
  named arguments are [item words](#item-words) positions, so a conditional
  there has word branches, as in `a is [A if c else B]`.
- A word branch reads the local, variable, class, function or built-in of
  its name when one exists, and otherwise its own text, as a word value
  does; only the selected branch is read. Class-level rules do not require
  branch words to be defined.
- A statement with word branches renders as `a is c?A:B` in graph keys and
  in `why` and `affects`. An `is` comparison before `?` needs parentheses,
  as in `mark is (shape is SQUARE) ? CORNER : EDGE`, while
  `mark is CORNER if shape is SQUARE else EDGE` needs none.

```
ready = false
status is OPEN if ready else WAITING
OPEN = "open"
ready = true
```

- `status` is `"WAITING"` while `ready` is false, and `"open"` once `ready`
  is true, because `OPEN` is defined by then. Word positions, rendering and
  edge cases are in the authoritative
  [conditional words](../nucleoid.spec.md#conditional-words) section.

Full detail: [NUC 94](nuc-0094.md).

### Item words

- [NUC 95](nuc-0095.md) extends `is` assignments: an item of a list, the
  value of a dictionary entry and the value of a named argument inside an
  `is` value can be a bare word. It needs no option or flag, so every `is`
  assignment reads its item words.
- The list, dictionary or call may stand anywhere in the value: nested in
  another one, as the receiver of `.find(...)` or of a subscript, in a
  condition or a branch, or inside parentheses. So
  `[[RED, GREEN], [BLUE, AMBER]]`, `{small: DIM, large: BRIGHT}[size]`,
  `[RED, GREEN, BLUE][x]` and `Light(color=RED, parts=[GREEN, GREEN])` hold
  words. Function, arrow and lambda bodies, comprehension elements and
  filters, template interpolations, the value of an inner assignment and
  assignment targets hold none.
- An item is a word when it is exactly one identifier token; `1`, `"text"`,
  `true`, `(A)` and `A.x` are not. Keys keep their text, the shorthand `{A}`
  still reads the variable `A`, and positional arguments stay ordinary. A
  `name=value` argument of a method call is an assignment, not a named
  argument.
- An item word reads the local, variable, class, function or built-in of
  its name when one exists, and otherwise its own text, as a word value does;
  only the items that are evaluated are read. Class-level rules do not
  require item words to be defined, and a named instance reads its
  constructor values once, when it is built.
- A conditional item such as `[A if c else B]` has word branches. A
  statement with item words renders as `a is [A,(B)]` in graph keys and in
  `why` and `affects`. `=` keeps the reference reading, so `a = [A]` still
  needs `A` to be defined.

```
colors is [RED, GREEN]
pair is {left: RED, right: BLUE}
RED = "red"
```

- `colors` is `["RED", "GREEN"]` and `pair.left` is `"RED"` until `RED` is
  defined, and `"red"` after it. Item positions, rendering, the accepted
  compatibility break and edge cases are in the authoritative
  [item words](../nucleoid.spec.md#item-words) section.

Full detail: [NUC 95](nuc-0095.md).

### At variables

- [NUC 96](nuc-0096.md) adds `@name`, an `@` directly followed by a name,
  which reads the variable `name` where a bare name could be a word. It
  needs no option or flag.
- It may stand wherever an operand begins inside an `is` value and inside
  the right operand of an `is` or `is not` comparison: `b is @a + 2`,
  `x is @A if c else B`, `[@A, B]`, `{k: @A}`, `Light(color=@A)` and
  `if state is @OPEN:`. Function, arrow and lambda bodies, comprehension
  elements and filters, template interpolations, inner assignment values
  and assignment targets are not part of those regions.
- `@name` reads the name exactly as `(name)` does and is never a word: the
  value when something defines it, and `ReferenceError` when nothing does,
  where a bare word would read its own text. Postfix operations follow it,
  as in `@a.b`, `@a[0]`, `@a(1)` and `@a@first`.
- Everywhere else a leading `@` is still a syntax error, and an `@` after an
  operand is still a version selector. `b is @first` keeps its accepted
  reading as `b` and `is@first`; write `b is (@first)` for the variable
  `first`. A space between `@` and the name keeps the accepted reading too.

```
a is 1
b is @a + 2
RED = "red"
colors is [@RED, GREEN]
```

- `b` is `3` and follows `a`, and `colors` is `["red", "GREEN"]`. While
  nothing defines `c`, `b is @c + 3` raises
  `ReferenceError("c is not defined")`, as `b = c + 3` does. Regions,
  errors and rendering are in the authoritative
  [at variables](../nucleoid.spec.md#at-variables) section.

Full detail: [NUC 96](nuc-0096.md).

### Destructuring declarations

- [NUC 67](nuc-0067.md) adds destructuring declarations: object patterns
  `{x, y} = point`, renamed targets `{key: name} = source`, which may follow
  each other without commas as object properties do, and Python-style
  unpacking `a, b = pair`.
- Each target is exactly one ordinary declaration, in pattern order:
  `{x, y} = point` is `x = point.x` followed by `y = point.y`, and
  `a, b = pair` is `a = pair[0]` followed by `b = pair[1]`. Every name stays
  live, `why` explains it as that declaration, and a missing key or position
  reads `null`. The rules follow each declaration, so one that reads two of
  the names can run between them, except in a
  [simultaneous update](#simultaneous-updates).
- The value is evaluated once per target, so a call or instantiation in it
  runs once per target: `{x, y} = Point(1, 2)` creates two points. Name such
  a value first, as in `p = Point(1, 2)` and `{x, y} = p`.
- A destructuring is a whole statement on one line: it starts a line, or
  follows `;`, a block's `{` or a suite's `:`, and its value ends the line or
  is followed by `;`, `}`, `else` or `catch`. Keys and targets are names, one
  trailing comma is allowed, and a pattern has at most 128 targets.
- `[a, b] = pair` keeps its accepted meaning, an assignment to a list that
  raises `SyntaxError("Cannot assign to [a,b]")` when it runs. Nested
  patterns, defaults, rest targets, tuple values such as `a, b = 1, 2`, and
  `let`, `var` and `const` prefixes are not destructuring and keep their
  syntax errors.

```
point = {x: 2, y: 3}
{x, y: up} = point
pair = [4, 6]
low, high = pair
point.y = 10
pair = [1, 9]
```

- `x` is `2`, `up` is `10`, `low` is `1` and `high` is `9`.
- The executable counterpart is
  `Nucleoid destructures records and pairs into live names` in
  `tests/reference.md`; the root contract is
  [Destructuring declarations](../nucleoid.spec.md#destructuring-declarations).

### Comma-separated assignment values

```
width = 4
size = width, width * 2
assert: size, [4, 8]
width = 5
size
```

- This is the complete `Nucleoid assigns comma separated values as one list` program in `tests/reference.md`, without its title and expected-return metadata; it returns `[5, 10]`.
- [NUC 230](nuc-0230.md) lets an assignment to one target give several values separated by commas, as Python writes a tuple: `size = width, width * 2` assigns the list `[width, width * 2]`, exactly as the bracketed spelling does. It is the declaration's counterpart of [NUC 210](nuc-0210.md)'s `return low, high`, and [destructuring declarations](#destructuring-declarations) take such a list apart again.
- `size` is a standing declaration: when `width` becomes `5`, it holds `[5, 10]`.
- The target is a name, a property path rooted in a name, `this` or `self`, or a class-level `$Class.property`, and the operator is `=`. It stands wherever such an assignment statement stands: at the top level, in every suite, one-line suites included, in function, method, constructor and braced lambda bodies, in braced blocks and in class bodies. Each value is read as the single value of the assignment is, so the commas inside a value's brackets, call arguments and property picks belong to it.
- The values are evaluated once, left to right, and the declaration stays live, explains, renders and rolls back as the bracketed spelling does. A value that ends in an operand that runs on, an assignment, a lambda, a throw expression, the condition of a quantifier or description, a conditional or the right operand of `??`, `||` or `or`, keeps the accepted error, parenthesized or not, and so do subscript targets, compound, value and is assignments, several targets, line breaks directly before or after a comma, trailing commas, `(a, b)` and star and spread values. A statement after the values on the same line follows `;`.
- Comma-separated values are read only in a run of the parse passes that starts after every accepted pass has failed, and a failure there reports the accepted error, so every input keeps its accepted reading or diagnostic; mustache groups never read them. See the authoritative [comma-separated assignment values](../nucleoid.spec.md#comma-separated-assignment-values) section.

### Enum declarations

```
enum Size: SMALL, MEDIUM, LARGE
enum Fit: TIGHT = -1, REGULAR = 0, LOOSE = 1
shirt = {size: Size.MEDIUM, fit: Fit.REGULAR}
assert(shirt, {size: "MEDIUM", fit: 0})
assert([Size.LARGE, Fit.TIGHT, Size.HUGE], ["LARGE", -1, null])
enum Fit: TIGHT = -1, REGULAR = 1, LOOSE = 2
shirt.fit
```

- This is the complete `Nucleoid declares enums of named members` program in
  `tests/reference.md`, without its title and expected-return metadata; it
  returns `1`.
- [NUC 90](nuc-0090.md) adds enum declarations: `enum NAME:` followed by two
  or more comma-separated members on the same line, or by an indented block
  with one member per line. A member is a name, optionally followed by `=`
  and a scalar literal: a finite number with an optional sign, a string,
  `true`, `false` or `null`. A member without a value holds its own name as a
  string.
- `enum NAME: ...` declares `NAME` exactly as `NAME = {...}` with the same
  members would, wherever a statement may start outside a class body. The
  declaration reads nothing. Declaring the name again replaces it and
  re-evaluates its readers, as declaring `Fit` again above moves `shirt.fit`
  to `1`, and rollback restores the earlier enum.
- The value is an ordinary object with the members in declaration order.
  Member reads, missing members, `typeof`, assertions, JSON, entry loops and
  spreads treat it as they treat an object literal. It is read-only:
  assigning, adding or deleting a member raises
  `TypeError("Enums are read-only")` and rolls back its transaction. A copy
  that a `suppose` block's value carries out stays read-only, and a spread
  builds an ordinary object.
- `enum Status: PENDING`, a single name after the colon, keeps its accepted
  reading, the name `enum` followed by a typed declaration, so a single
  member uses the block form. `enum` stays an ordinary name everywhere else,
  and class bodies keep every `enum` spelling as before. Canonical source
  writes `enum Fit:TIGHT=-1,REGULAR=1,LOOSE=2`. See the authoritative
  [enum declarations](../nucleoid.spec.md#enum-declarations) section.

### Null and undefined

- Any `null` dependency yields `null`.
- Reading something undefined yields `null` and re-evaluates when it arrives.
- `value ?? fallback` supplies a default for a null or undefined value; see
  [Nullish coalescing](#nullish-coalescing).

### Deletion

- `delete` removes a variable and returns whether anything was removed.
- Dependents of a deleted variable become `null`.
- Using a deleted variable raises a reference error.
- Temporary undefined reads end when the deletion's propagation finishes, including deletions performed by a standing rule.

```
base = 10
tax = base * 0.1
total = base + tax

delete base
```

- `tax` and `total` are `null`; using `base` raises `ReferenceError("base is not defined")`.

Full detail: [NUC 2](nuc-0002.md).

---

## 3. Expressions

### Literals

- Numbers, including negatives and fractions.
- Strings in single quotes, double quotes, or backticks.
- Template literals interpolate with `${...}` and track their dependencies.
- Quoted strings interpolate `${...}` and `$name` too, and `f` or `F` before a
  quote makes an f-string; see
  [F-strings and string templates](#f-strings-and-string-templates-nuc-177).
- A quoted string also reads `{{expression}}` as an f-string reads
  `{expression}`; see
  [Mustache string interpolation](#mustache-string-interpolation-nuc-187).
- `true`, `false`, `null`. Python's `True` and `False` read as `true` and
  `false` where nothing binds the name
  ([Python-style True and False](#python-style-true-and-false)), and `None`
  is `null`, as is `nil` where nothing binds the name
  ([Nil as null](#nil-as-null)).
- Lists in brackets, whose rows a semicolon may separate, as in `[a, b; c, d]`
  ([Semicolon-separated list rows](#semicolon-separated-list-rows)); objects in
  braces, with quoted or bare keys.
- Regular expressions between slashes.

```
host = "localhost"
port = 8080
url = `http://${host}:${port}`
```

- After `port = 9090`, `url` is `"http://localhost:9090"`.

### F-strings and string templates (NUC 177)

- Python's f-strings and Kotlin's string templates interpolate beside
  template literals, whose behavior is unchanged.
- `f` or `F` directly before a single- or double-quoted string makes an
  f-string. Each `{expression}` interpolates, `{{` and `}}` are literal
  braces, and `$` is text.
- A single- or double-quoted string interpolates `${expression}` and
  `$name`, the longest run of letters, digits and underscores after the `$`:
  `"$a.b"` reads `"${a}.b"`. `\$` is a literal dollar sign, and a `$`
  before anything else stays text, as in `"$5"`.
- Escapes read as in quoted strings, so `\{` and `\}` are literal braces in
  an f-string. An interpolation is parsed as a template interpolation is,
  but holds exactly one expression without a top-level assignment: a token
  after it, as in `f"{x:.2f}"`, `f"{x!r}"`, `f"{x=}"` or
  `f"{a if c else b}"`, raises
  `SyntaxError("Unexpected ':' in f-string expression")` and its kin, and
  `f"{(a if c else b)}"` groups the conditional. Template literals keep
  ignoring those tokens.
- Interpolations stay live as template interpolations do, in assignments,
  conditions and class-level rules. Values render as in templates, except
  that a list, an object or an instance renders as JSON; see
  [Interpolated lists and objects as JSON](#interpolated-lists-and-objects-as-json-nuc-178).
- Parameter and enum defaults and object keys keep a quoted string's text:
  `{"$a": 1}` has the key `$a`.

```
first = "Ada"
count = 3
greeting = f"Hi {first}, you have {count} new messages"
note = "$first has ${count * 2} points"
```

- After `count = 4`, `greeting` is `"Hi Ada, you have 4 new messages"` and
  `note` is `"Ada has 8 points"`.

Full detail: [NUC 177](nuc-0177.md).

### Interpolated lists and objects as JSON (NUC 178)

- In an f-string or a quoted string template, an interpolated list, object
  or instance renders as compact JSON, as JavaScript's `JSON.stringify`
  writes it: `f"{[[2, 2], [2, 3]]}"` is `"[[2,2],[2,3]]"`. Template
  literals keep rendering `2,2,2,3` and `[object o]`, and every other value
  renders as before, so a string interpolates its text without quotes.
- Inside the JSON, numbers read as in templates, `2` and not `2.0`, strings
  are JSON strings with `JSON.stringify`'s escapes, and an object keeps its
  own key order. An instance renders `id` first, then its properties in the
  order they were first stored.
- `undefined`, functions and classes are `null` in a list and left out of an
  object, NaN and the infinities are `null`, `-0` is `0`, a date is the
  string of its `toJSON()` and a regular expression is `{}`.
- The string reads every entry it shows, as an object spread does, so a
  pushed item or a changed, added or deleted property reaches it. A
  declaration's rendering leaves out the property it assigns.
- An object that contains itself raises
  `TypeError("Converting circular structure to JSON")`, and lists and
  objects nested more than 192 deep raise
  `TypeError("Maximum expression depth exceeded")`.

```
scores = [[2, 2], [2, 3]]
item = {name: "pen", tags: ["blue"]}
message = f"Scores: {scores}"
summary = "Item: $item"
```

- `message` is `"Scores: [[2,2],[2,3]]"`
  and `summary` is `'Item: {"name":"pen","tags":["blue"]}'`. After
  `item.tags.push("red")`, `summary` is
  `'Item: {"name":"pen","tags":["blue","red"]}'`.

Full detail: [NUC 178](nuc-0178.md).

### Mustache string interpolation (NUC 187)

- A single- or double-quoted string reads `{{expression}}`, the double
  braces of Mustache, Handlebars and Jinja, as an f-string reads
  `{expression}`: `'Hi {{name}}'` and `"Hi {{ name }}"` are
  `f'Hi {name}'`. Values render as in f-strings, so a list renders as JSON.
- A `{{` interpolates only when the text up to its closing `}}` holds
  exactly one expression where the string stands, read as an f-string's
  `{...}` is. The closing `}}` is the first `}` that balances nothing,
  found as an f-string finds it, with a second `}` right after it. Every
  other brace is text, and none raises an error: single braces, as in
  `'Hi {name}'`, JSON text such as `'{"x":1}'`, an empty `{{}}`, and groups
  such as `{{a b}}`, `{{x:.2f}}` and `{{a if c else b}}`.
- A group that cannot be read where it stands keeps its text too: inside an
  `if`, `'{{(every Order)}}'` is the text `{{(every Order)}}`, where its
  f-string raises `Use all instead of every inside if`. Each group is
  decided on its own, so one that keeps its text never changes another.
- A group is read only when its `}}` begins within 1,000 bytes of its
  `{{`, it holds at most 32 tokens, and it and the code and interpolations
  around its string nest at most 24 levels. A larger group keeps its text;
  write `f'...'` for it.
- A quoted string without a mustache interpolation reads as it did, every
  brace included, and so does the text between interpolations: single
  braces and a `{{` or `}}` that opens or closes nothing are text.
- `\{`, `\}` and `\$` are literal characters, so `'\{{a}}'` is the text
  `{{a}}`. `${expression}` and `$name` keep their reading and come first at
  a `$`, so `'\${{x}}'` is a dollar sign before an interpolation of `x`.
- F-strings, where `{{` and `}}` are literal braces, template literals, and
  parameter and enum defaults and object keys keep their behavior:
  `def g(x = "{{a}}")` defaults to the text `{{a}}`.

```
scores = [[2, 2], [2, 3]]
name = "Lions"
message = 'Scores: {{scores}}'
label = "{{name}}: {{scores.length}} games"
json = '{"games":2}'
```

- `message` is `"Scores: [[2,2],[2,3]]"`, `label` is `"Lions: 2 games"`
  and `json` keeps its text. After `scores.push([3, 3])`, `label` is
  `"Lions: 3 games"`.

Full detail: [NUC 187](nuc-0187.md).

### Object-property shorthand (candidate)

- In this isolated [Draft NUC 17](nuc-0017.md) candidate, an ordinary identifier
  field `amount` in an object-literal expression means exactly `amount: amount`.
- Explicit fields may mix with shorthand, nest in objects and lists, and keep
  the existing comma, trailing-comma, newline, and semicolon rules.
- The identifier must be followed by a comma or closing brace, looking through
  only the existing newline/semicolon separators; this shorthand qualification
  is unchanged by the NUC 44 explicit-property separator rule below.
- Quoted and numeric keys need explicit values; keywords, `$Class`, dotted
  paths, and computed keys do not become bare shorthand keys.
- Canonical source remains quoted and expanded, such as `{"amount":amount}`.
- Values use the same scope, parameter/receiver bindings, object aliases,
  dependencies, duplicate-key replacement, snapshots, and rollback.
- A missing value name inside an object raises
  `ReferenceError("missing is not defined")`, not a silent `null` field.
- `.value` snapshots still need explicit fields, such as `amount: amount.value`.
- Statement-leading `{ amount }` stays a block; named `def wrap(amount) =>
  { amount }` returns an object, while anonymous `amount => { amount }` stays
  a block and needs `amount => ({ amount })` to return an object.
- This does not add closure capture, indentation inside unparenthesized braces,
  colon continuation, new key grammar, or destructuring.

```
amount = 4
unit = "C"
reading = { amount, unit }

assert(reading.amount, 4)
assert(reading.unit, "C")

amount = 6

assert(reading.amount, 6)
```

- The executable counterpart is `Object property shorthand` in
  `tests/reference.md`; the five paired specification entries in NUC 17 cover
  the runtime behavior.
- These isolated prototype forms await independent evaluation and integration;
  they are not a change to the accepted reference.

### Comma-free explicit properties

- [NUC 44](nuc-0044.md) makes an explicit-property comma
  optional only after parsing the preceding value's entire ordinary expression.
  `{kind: kind lane: lane(urgent) active: true}` has the same complete ordered
  AST as `{kind: kind, lane: lane(urgent), active: true}`.
- Keep an existing comma first. Without one, after only the original
  newline/semicolon skipping, inspect the next two unconsumed tokens:
  an existing string, ordinary identifier or number key immediately followed
  by `:` continues the same object. The guard consumes nothing and never
  speculatively parses, stops early or reinterprets a value.
- The number-led spelling below adds a key/number continuation
  only after the entire original whole-input retry sequence fails.
- Operators, assignments, postfixes, function/arrow bodies and nested objects
  retain priority. Lists, calls, parameters, statement blocks and key grammar
  do not change. No new brace indentation or colon continuation is added.
- Shorthand still needs its own comma-or-closing-brace lookahead.
  `{amount, unit: "C" active: true}` is valid, but `{amount unit: "C"}` and
  `{amount: 1 unit}` are not. Keep commas around shorthand where its original
  rule needs them; trailing commas and mixed explicit separators remain valid.
- Duplicate keys retain every ordered value evaluation before replacement.
  Numeric keys use the same formatting; canonical source remains quoted and
  comma-separated. Actual dependencies, aliases, scopes, receivers, `.value`
  snapshots, whole caught errors, rollback and resource limits are unchanged.

```
def lane(urgent):
    if urgent: return "fast"
    return "normal"
kind = "invoice"
urgent = false
summary = {kind: kind lane: lane(urgent) active: true}
assert(summary.kind, "invoice")
assert(summary.lane, "normal")
urgent = true
assert(summary.lane, "fast")
kind = "alert"
assert(summary.kind, "alert")
```

- This is the exact `Nucleoid builds compact routing records` executable
  counterpart in `tests/reference.md`, paired with its accepted comma form.
  The five appended [specification entries](../nucleoid.spec.md#comma-free-explicit-object-properties)
  trace live construction, keys/replacement, nesting, snapshots and rollback.
- A failed guard keeps the original closing-brace diagnostic.
  Exact `record = { amount: 1 next }` retains
  `SyntaxError("Expected '}' but found identifier 'next'")` at line 1, column 22.
  `record = { amount other }` retains
  `SyntaxError("Expected ':' but found identifier 'other'")` at line 1, column 19.
- `record = { amount\n: amount }` still raises
  `SyntaxError("Expected ':' but found end of line")` at line 1, column 12;
  unparenthesized `record = {\n    amount: amount,\n}` still raises
  `SyntaxError("Expected a key but found an indented block")` at line 2, column 5.
  Existing computed-key writes, exporter splitting and receiver-frame limits
  are not repaired.

### Colon-free number-led values (NUC 168)

- [NUC 168](nuc-0168.md) makes a property colon optional only when
  its unchanged identifier, string or numeric key immediately precedes a
  number token. An explicit colon still takes the original path.
- Parse the complete ordinary object-item expression, not merely the first
  number. Nonnumeric results, ordered duplicates, item marking, live reads,
  scopes, class rules, snapshots and rollback retain their original behavior.
- Preserve every successful original whole-input parse, including all word,
  comprehension, receiver, self-parameter, section, newline-list and range
  retries, even if execution would fail. Only then try the number-led
  fallback with the same retry order and inherited interpolation modes.
- No newline or semicolon is skipped after a key. Other value starts still
  require colons. Shorthand, spread, statement-leading braces, anonymous
  arrow blocks, invalid keys and canonical colon rendering do not change.

```
def pack(delta) => ({first 1 + delta, nested: {second 2 + delta}, rows: [{third 3 + delta}]})
seed = 2
packet = pack(seed)
assert(packet.first, 3)
assert(packet.nested.second, 4)
assert(packet.rows[0].third, 5)
seed = 5
assert(packet.first, 6)
assert(packet.nested.second, 7)
assert(packet.rows[0].third, 8)
1
```

- This is `Nucleoid keeps number led object values reactive` in
  `tests/reference.md`, paired with its frozen explicit-colon control.
  The [normative case](../nucleoid.spec.md#colon-free-number-led-object-values)
  also covers quoted/numeric keys and duplicate replacement.

### Object spread entries

```
defaults = {theme: "light", size: 12}
prefs = {size: 14}
settings = {...defaults, ...prefs}
assert(settings.theme, "light")
assert(settings.size, 14)
prefs.theme = "dark"
defaults.font = "mono"
assert(settings.theme, "dark")
assert(settings.font, "mono")
delete prefs.size
settings.size
```

- This is the complete `Nucleoid derives records with spread entries`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `12`.
- [NUC 81](nuc-0081.md) adds spread entries to object literals:
  `...SOURCE` copies the entries of the object `SOURCE` holds, in insertion
  order. They are the entries an entry loop visits: an instance's `id` first,
  `null` values included, undefined slots left out. A copy is shallow, so a
  nested object or list is the same value in both records.
- Entries apply from left to right, and each source is evaluated once. A
  later entry for a key the object already holds replaces its value and keeps
  the key's first position, so `{...point, x: 5}` lists `x` first and
  `{x: 9, ...point}` takes `x` from `point`.
- A spread is three adjacent dots wherever a key may begin. A keyed entry may
  follow it without a comma, as in `{...base qty: 1}`; a spread after a value
  or another spread needs one. Statement-leading braces and anonymous arrow
  bodies in braces stay blocks, so `({...a})` and `lambda p: {...p}` write
  objects. `[...xs]`, `f(...xs)` and `{x, ...rest} = p` keep their syntax
  errors.
- A `null` source or an undefined property copies nothing. Reading a `null`
  source is an ordinary null read, so the declaration is `null` until its
  source holds an object, while copied `null` values never settle it. Any
  other value raises `TypeError("<source> is not an object")`.
- A declaration that spreads stays live. It depends on every entry it copies,
  except one a later keyed entry replaces, and observes its source's set of
  entries, so a changed, deleted or added entry and a rebound source
  re-evaluate it. `why` lists the dependencies of the explicit record that
  names the same entries, `--graph` shows the observation as
  `observes {...<object id>}`, and rollback restores entries, their order and
  observations together.
- While a property declaration evaluates its value, a spread of the object
  that owns the property leaves that property out, so
  `$Order.view = {...$Order, paid: false}` never nests an older view. Two
  class-level rules that spread the same receiver read each other and raise
  `TypeError("Circular Dependency")` when an instance applies both.
- [NUC 196](nuc-0196.md) adds `**SOURCE`, the spelling of Python's
  dictionary displays and Ruby's hash literals, as the same spread entry:
  `{**defaults, **prefs}` is `{...defaults, ...prefs}`, and the spellings
  mix. It stands where three dots may begin a spread, and renderings show
  it with three dots. After a value `**` stays the power operator, so
  `{b: 3 **o}` reads `3 ** o` and `{**a **b}` spreads `a ** b`; call
  arguments keep the operator section `f(**3)`, and statement-leading
  braces stay blocks. A mustache group reads only the accepted forms, so a
  group that merges writes three dots.
- The authoritative contract is the
  [object spread entries](../nucleoid.spec.md#object-spread-entries) and
  [double-star spread entries](../nucleoid.spec.md#double-star-spread-entries)
  sections.

### Object keys, values, and entries

```
swaps = {flour: null, butter: "oil"}
names = Object.keys(swaps)
assert: names, ["flour", "butter"]
swaps.oil = "lard"
delete swaps.butter
assert: names, ["flour", "oil"]
names = null
[names, Object.values(swaps), Object.entries(swaps)]
```

- This is the complete
  `Nucleoid lists ingredient swaps with Object keys, values, and entries`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns
  `[null,[null,"lard"],[["flour",null],["oil","lard"]]]`.
- [NUC 268](nuc-0268.md) adds three calls that list the entries of an object:
  `Object.keys(object)` their names as texts, `Object.values(object)` their
  values, and `Object.entries(object)` a list `[name, value]` for each. They
  list what the spread `{...object}` copies, in the same order: an instance's
  `id` first, `null` values included, undefined slots left out. Every call
  makes a new list, and a listed object is the same object, not a copy.
- A declaration that lists an object stays live. An added or deleted entry and
  a new object evaluate it again. `Object.values` and `Object.entries` also
  follow every value that they list, while a list of names is not evaluated
  again for a new value under a known name.
- Without an argument, or for `null` or an undefined value, a call gives
  undefined, so a declaration waits as `null` until its object exists. Any
  other value raises `TypeError("<argument> is not an object")`.
- While a property declaration evaluates its value, the calls leave out that
  property, as a spread does: `p.size = Object.keys(p).length` counts every
  other entry of `p`. Two rules that write into one object from its values
  read each other and raise `TypeError("Circular Dependency")`.
- The calls answer under `Object` as `Math.max` does under `Math`: a variable
  or parameter named `Object` hides them, and a class or function of that name
  does not. They are not values to pass around, so write
  `rows.map(row -> Object.keys(row))`.
- To act once on every entry, use an entry loop: `for name, count of stock:`
  is what JavaScript writes as
  `for (const [name, count] of Object.entries(stock))`. A loop with one name
  visits only the instances in a list, so `for name of Object.keys(stock):`
  never runs its body. A comprehension visits every item:
  `[name for name in Object.keys(stock) if stock[name] > 2]`.
- The authoritative contract is the
  [Object keys, values, and entries](../nucleoid.spec.md#object-keys-values-and-entries)
  section.

### Property picks

```
class Person
ann = Person(name="Ann", age=36, city="Oslo")
card = ann.{name, age}
assert: card, {name: "Ann", age: 36}
ann.age = 37
card
```

- This is the complete
  `Nucleoid picks properties of an instance into a live record` program in
  `tests/reference.md`, without its title and expected-return metadata; it
  returns `{"name":"Ann","age":37}`.
- [NUC 201](nuc-0201.md) adds property picks: `RECEIVER.{NAME, NAME, ...}`
  builds a new object with one key per name, in the order written, each
  holding what the member read `RECEIVER.NAME` reads. `ann.{name, age}` is
  `{name: ann.name, age: ann.age}`, and it leaves `city` out. A name written
  twice gives one key, in its first position.
- The receiver is evaluated once, before any name is read, so
  `Order.find(o -> o.urgent).{code, total}` searches the orders once. A pick
  stands wherever a member read may follow its receiver and chains like one,
  as in `ann.{name, age}.age`.
- Each name is one identifier, words such as `is`, `type` and `length`
  included, and commas separate the names. A comma may follow the last
  name, and line breaks may stand where an object literal allows them, but
  never in place of a comma. Every other `.{` keeps the accepted
  `SyntaxError("Expected a property but found '{'")`: an empty pick,
  keyword, quoted, number and computed names, renamed entries, values,
  nested paths and braces, spreads, names without commas and, outside
  parentheses and brackets, an indented line. `.{name}` without a receiver
  and `o?.{name}` keep `SyntaxError("Unexpected '.'")`.
- A declaration or class-level rule that holds a pick stays live exactly as
  its spelled literal does: `card` follows `ann.name` and `ann.age`, and
  `$Person.card = $Person.{name, age}` gives every person a record that
  follows its own properties. A `null` receiver, a missing property, `why`,
  `affects`, `--graph` and rollback behave as they do for the spelled
  literal.
- The name `value` reads what `RECEIVER.value` reads, the receiver's
  current value without a dependency on it. A declaration or class-level
  rule whose pick holds `value` is stored as its spelled literal with that
  snapshot taken when it is stored, so `r = o.{a, value}` follows `o.a`,
  keeps the object `o` held then, and explains as
  `r = {"a":o.a,"value":obj:0}`.
- A pick is a value, not a target, and each target form treats it as it
  treats a call result: `o.{a} = 2` and `delete o.{a}` parse and raise
  `SyntaxError("Cannot assign to o.{a}")` and
  `SyntaxError("Cannot delete o.{a}")` when they run, compound assignments
  and `:=` raise their accepted errors at the operator, and `r = o.{a}++`
  raises `SyntaxError("Unexpected end of line")`, as `r = f()++` does.
- Braces after a pick open a block, as after a member read:
  `r = o.{a}{x = 2}` declares `r` and then runs the block.
- Picks are read only after every accepted reading of an input has failed.
  Template and f-string interpolations and the `${...}` interpolations of
  string templates read them. A `$name` holds only its name, and a mustache
  group never reads one, so a group that needs a pick writes the spelled
  literal.
- The authoritative contract is the
  [property picks](../nucleoid.spec.md#property-picks) section.

### Operators

- Arithmetic: `+`, `-`, `*`, `/`, `%`, and exponentiation `**`; see below.
- Compound assignment: `+=`, `-=`, `*=`, `**=`, `/=`, `%=`; each operator is one token.
- Logical compound assignment: `&&=`, `||=`; adjacent characters form
  one token. `&& =`, `|| =`, `and=`, and `or=` do not form compound operators.
- Member compound assignment: `.=`, one token, as in `x .= trim()`; see
  [member compound assignment](#member-compound-assignment). A `.` that
  directly follows another `.` never forms it, so `0..=3` stays a range.
- Comparison: `==`, `!=`, `<`, `>`, `<=`, `>=`.
- Lua inequality: `~=`, adjacent characters, a second spelling of `!=`; see
  [Lua-style inequality](#lua-style-inequality).
- Comparison words: `is` and `is not`, spellings of `==` and `!=` with a bare
  word rule; see [is and is not comparisons](#is-and-is-not-comparisons).
- Membership: `item in collection` and `item not in collection`, also
  written `item !in collection` as in Kotlin, for lists, classes and
  strings, at the level of `<`; see [membership tests](#membership-tests)
  and [negated membership with `!in`](#negated-membership-with-in).
- Ranges: `start..<end` and `start..=end` list consecutive integers, on one
  level between the comparisons and `+` and `-`; see
  [integer range literals](#integer-range-literals).
- Logical: `and` / `&&`, `or` / `||`, `not` / `!`.
- Abbreviated comparisons: after `and`, `or`, `&&` or `||`, a comparison may
  leave out the left operand of the comparison written last, as in
  `x > 0 and < 10`; see
  [abbreviated combined comparisons](#abbreviated-combined-comparisons).
- Abbreviated membership tests: after `and`, `or`, `&&` or `||`, a
  membership test may leave out the left operand of the comparison written
  last, as in `x in xs or in ys`; see
  [abbreviated membership tests](#abbreviated-membership-tests).
- Conditional: `condition ? consequent : alternate`,
  `consequent if condition else alternate` or
  `if condition then consequent else alternate`; see below.
- Nullish coalescing: `left ?? right`; see below.
- Noun queries: `sum of xs`, `max of xs`, `min of xs` and `mode of xs`, prefix
  operators that mean exactly `xs.sum()` and so on; see
  [noun list queries with `of`](#noun-list-queries-with-of).
- Parentheses override precedence.
- `+` concatenates when an operand is a string.

```
assert(a + b * c, 14)
assert((a + b) * c, 20)
```

- A comparison may be assigned directly: `alarm = reading > threshold`.

### Conditional expressions

- `condition ? consequent : alternate` and Python's
  `consequent if condition else alternate` are one expression. The condition
  is evaluated once with the truthiness of `if`, then only the selected branch.
- A declaration that uses one stays live: it re-evaluates when the condition or
  the selected branch's inputs change and switches branches when the condition
  changes. The unselected branch has no effects, errors or dependencies.
- A falsy consequent such as `0` is still selected, unlike in `c && 0 || 5`.
- Both spellings share one right-associative level between assignment and `|>`:
  `x = c ? a : b` assigns the result, `a || b ? c : d` tests `a || b`, and
  `a ? b : c ? d : e` groups to the right.

```
stock = 3
status = stock > 0 ? "available" : "sold out"
badge = "low" if stock < 5 else "plenty"
assert(status, "available")
assert(badge, "low")
stock = 0
assert(status, "sold out")
assert(badge, "low")
stock = 8
assert(status, "available")
assert(badge, "plenty")
status
```

- This is the complete `Nucleoid chooses values with conditional expressions`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `"available"`.
- The existing assignment rules apply: a stored declaration whose condition read
  a null binding settles to `null`, as `x = flag || 2` does, and `.value` is
  frozen in every branch when the declaration is stored. Class-level rules
  validate names and cycles in both branches when they are declared.
- Statement `if` rules are unchanged, including an `if` written after an
  expression on the same line: the Python spelling applies only when `else`
  directly follows its condition.
- `lambda` stays a name at the top level of a `?` consequent and of a Python
  condition. The Python spelling is not recognized at the top level of a
  template interpolation, whose trailing tokens are ignored; write
  `` `${c ? a : b}` `` or `` `${(a if c else b)}` `` there.
- Both spellings render canonically as `(condition?consequent:alternate)`.
  Grammar, errors and edge cases are in the authoritative
  [conditional expressions](../nucleoid.spec.md#conditional-expressions)
  section.

Full detail: [NUC 59](nuc-0059.md).

### If-then-else statements and expressions

- `then` may follow the condition of an `if`. `if C then S` is the statement
  `if C: S`, with a body on the same line, in braces or indented, and
  `if C then A else B` is the expression `C ? A : B`. Each builds the tree of
  its accepted spelling, so it stays live, renders and fails as that does.
- A chain goes on with `else if C then`, `elif C then` or any alternative with
  a colon. After a branch that `then` opens, `else` needs no colon. An `elif`
  condition with neither a `then` nor a colon, as in `elif b y = 2`, is an
  error.

```
visitors = {then: 980, now: 1250}
if visitors.now > visitors.then then trend = "up" else trend = "down"
assert: trend, "up"
visitors.then = 1400
trend
```

- This is the complete
  `Nucleoid compares the visitors then and now with an if then else rule`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `"down"`.
- `then` is no keyword. Here it also names a property, and variables,
  parameters and classes may have the name. It opens a branch only where a
  whole condition can end, and only in a source that no accepted reading
  takes, so every accepted program keeps its meaning.
- The expression stands wherever a whole `?:` can: in assignments, `is`
  values, arguments, list items, object entries, `return` values, function
  bodies and interpolations. It needs its `else`, stays on one line outside
  parentheses and brackets, and needs parentheses as an operand, as in
  `1 + (if c then 1 else 2)`, and inside another condition.
- An assignment in the condition, as in `if x = 3 then y = 1`, raises
  `SyntaxError("Expected '==' but found '='")` unless it stands in
  parentheses, as in `if (x = 3) then y = x`.
- The guards of loops and quantifiers, the filters of comprehensions, `while`
  and `until` take no `then`. Grammar, errors and limits are in the
  authoritative
  [if-then-else statements and expressions](../nucleoid.spec.md#if-then-else-statements-and-expressions)
  section.

Full detail: [NUC 274](nuc-0274.md).

### Conditional list items and object entries

- A list item `VALUE if CONDITION`, or a keyed object entry
  `KEY: VALUE if CONDITION`, written without `else`, is a member of its
  literal only while the condition holds. The condition is evaluated first,
  with the truthiness of `if`, and the value only when it holds.
- A left-out member leaves nothing: no item, no key and no hole. The other
  members keep their written order, and a declaration that holds the literal
  stays live as its conditions change.
- Any list item may be conditional, also on a line of its own or in a
  semicolon row, and any keyed entry, also beside comma-free entries, as
  long as another member stands in the same literal or row. `[2 if c]` and
  `{a: 1 if c}` keep their errors; write `c ? [2] : []` and
  `c ? {a: 1} : {}`. Shorthand and spread entries, call arguments, groups,
  subscripts, comprehensions, assignment targets and template
  interpolations take no conditional members.

```
stock = 0
labels = ["low" if stock < 5, "sold out" if stock == 0]
item = {stock, sale: 20 if stock > 10}
assert: labels, ["low", "sold out"]
assert: item, {stock: 0}
stock = 3
assert: labels, ["low"]
stock = 12
[labels, item]
```

- This is the complete
  `Nucleoid includes list items and object entries only while their conditions hold`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `[[],{"sale":20,"stock":12}]`.
- `VALUE if CONDITION else OTHER` stays a conditional expression, also across
  a line break, and `[0, 1 if c else 2 if d]` keeps its error; write
  `[0, (1 if c else 2) if d]`. A `?:` value needs no parentheses. A
  member's `if` may begin the next line of a list literal, as that
  conditional's `if` may, but not of an object literal.
- `[A, B if C, D]` behaves as `[A].concat(C ? [B] : [], [D])` and
  `{a: A, b: B if C}` as `{a: A, ...(C ? {b: B} : {})}`, but a conditional
  member renders as written, `2 if c`. Grammar, errors and edge cases are in
  the authoritative
  [conditional list items and object entries](../nucleoid.spec.md#conditional-list-items-and-object-entries)
  section.

Full detail: [NUC 222](nuc-0222.md).

### Nullish coalescing

- `left ?? right` yields `left` unless it is null, and otherwise evaluates and
  yields `right`. `left` is null exactly when a declaration of it alone would
  store `null`: its value is null or undefined, or evaluating it read a null.
- Falsy values such as `0`, `""` and `false` are kept, unlike with `||`, and a
  null read inside `left` no longer settles the declaration to `null`.
- `right` is evaluated only when `left` is null; otherwise it has no effects,
  errors or dependencies. A declaration that uses `??` stays live and switches
  between the value and the default as `left` changes.
- One right-associative level sits between conditional expressions and `|>`,
  below `||`: `a || b ?? c` is `(a || b) ?? c`, `a ?? b == c` is
  `a ?? (b == c)`, and `a ?? b ? c : d` tests `a ?? b`. Write `(x ?? 0) > 5`
  to compare a default.

```
stock = null
count = stock ?? 0
label = stock ?? "unknown"
assert(count, 0)
assert(label, "unknown")
stock = 0
assert(count, 0)
assert(label, 0)
stock = 4
assert(count, 4)
assert(label, 4)
count
```

- This is the complete `Nucleoid supplies defaults with nullish coalescing`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `4`.
- An undefined name is still an error: `missing ?? 5` raises
  `ReferenceError("missing is not defined")`. Class-level rules validate both
  operands when they are declared, and an undefined read that `??` replaced
  with its default does not make a class-level `if` stand aside.
- `??` is one token and renders canonically as `(left??right)`. `??=`, `?.`
  and `?:` are not added. Grammar, errors and edge cases are in the
  authoritative [nullish coalescing](../nucleoid.spec.md#nullish-coalescing)
  section.

Full detail: [NUC 60](nuc-0060.md).

### Abbreviated combined comparisons

- After `and`, `or`, `&&` or `||`, a comparison may leave out its left
  operand when the comparison written last before the logical operator has
  the same one, as COBOL writes its abbreviated combined conditions:
  `x > 0 and < 10` is `x > 0 and x < 10`, `t < 30 || > 90` is
  `t < 30 || t > 90` and `kind == 1 or == 2` is `kind == 1 or kind == 2`.
- The abbreviation starts with `<`, `<=`, `>`, `>=`, `==`, `!=`, `===` or
  `!==` on the logical operator's line and continues the comparison
  written last: `x > 0 and < 10 and != 5` is `x > 0 and x < 10 and x != 5`,
  while in `x > 0 and y > 1 or < 5` the `< 5` reads `y < 5`. It binds as
  the written-out comparison does, so `x < 0 or > 10 and < 20` is
  `x < 0 or (x > 10 and x < 20)`.

```
class Room
den = Room(temp=21.5)
hall = Room(temp=18.5)
comfy = all room in Room: room.temp >= 18 and <= 24
alert = any room in Room: room.temp < 12 || > 30
assert: [comfy, alert], [true, false]
den.temp = 31.5
[comfy, alert]
```

- This is the complete `Nucleoid abbreviates combined comparisons` program
  in `tests/reference.md`, without its title and expected-return metadata;
  it returns `[false,true]`.
- The parser builds the written-out comparisons, so declarations, rules,
  `why`, graph keys and rendering are those of the written-out form, and
  the left operand is evaluated again by each comparison:
  `f() > 0 and < 10` calls `f` twice when `f() > 0` holds.
- `is` and `is not` comparisons, parenthesized comparisons, comparisons
  whose left operand is a `not` operation and the operand of an operator
  section are not continued, so `x is 1 or == 5` and
  `xs.filter(> 4 && < 9)` keep their errors, while `x is 1 or is 5` keeps
  its reading and a mustache group keeps its text. Membership tests are
  continued and abbreviated as
  [abbreviated membership tests](#abbreviated-membership-tests) describes,
  as in `x in xs or > 5`. A program that also
  needs the argument rows of a call is read by no run. Grammar, limits and
  edge cases are in the authoritative
  [abbreviated combined comparisons](../nucleoid.spec.md#abbreviated-combined-comparisons)
  section.

Full detail: [NUC 241](nuc-0241.md).

### Is and is not comparisons

- `left is right` and `left is not right` are spellings of `==` and `!=`,
  with their loose equality and precedence, for numbers, strings, booleans,
  null and property reads: `count is 3`, `ready is true`,
  `order.status is "SHIPPED"` and `a.x is not b.x`.
- A quoted right operand is a string in either quote. A right operand that is
  one bare word, such as `EXACT`, reads the local, variable, class, function or
  built-in of that name when one exists, and otherwise compares with its own
  text, `"EXACT"`. Keywords, `$Class` references, paths, calls and
  parenthesized operands are ordinary operands, so `value is (EXACT)` still
  needs `EXACT` to be defined, and so does `value is @EXACT`, the
  [at variable](#at-variables) spelling.
- A comparison with a word depends on that name even while nothing defines
  it: defining, changing or deleting the variable re-evaluates every
  declaration, `if` rule and class-level rule that uses it.
- `is` is an operator in conditions, parentheses, call arguments, lists,
  object values, subscripts, `?` consequents, Python-style conditions and the
  first operand of `assert:`, and in callbacks written there. Where a
  statement can follow, such as directly
  after `flag =` or `return` or in a named arrow body, `is` stays an ordinary
  name and starts the next statement, as before; write
  `flag = (value is EXACT)`. At the start of a statement, `value is EXACT`
  is an [is assignment](#is-assignments).

```
value = "EXACT"
if value is "EXACT":
    double = "yes"
if value is 'EXACT':
    single = "yes"
if value is EXACT:
    bare = "yes"
assert([double, single, bare], ["yes", "yes", "yes"])
changed = (value is not EXACT)
assert(changed, false)
EXACT = "OTHER"
assert(changed, true)
assert: value is EXACT, false
assert(value is "EXACT", true)
changed
```

- This is the complete `Nucleoid compares values with is and is not` program
  in `tests/reference.md`, without its title and expected-return metadata; it
  returns `true`.
- A word comparison renders as `(value is EXACT)`, so it never shares a graph
  key with `value == EXACT`; every other `is` renders as `==` or `!=`.
  Malformed forms report the errors of their `==` spellings. Grammar, the
  exact set of positions and edge cases are in the authoritative
  [is and is not comparisons](../nucleoid.spec.md#is-and-is-not-comparisons)
  section.

Full detail: [NUC 86](nuc-0086.md).

### Equals method aliases

```
user = "guest"
roles = ["viewer"]
admin = user.equals("admin")
editor = roles.Equals(["viewer", "editor"])
assert: [admin, editor], [false, false]
user = "admin"
roles.push("editor")
[admin, editor, roles.length.equals(2)]
```

- [NUC 261](nuc-0261.md) adds the equality methods `equals(other)` of
  Java, Kotlin and Scala and `Equals(other)` of C# to numbers, strings,
  booleans and lists, as names of the accepted strict equality
  `value === other`: values of different kinds are never equal, numbers
  compare as numbers and lists compare item by item.
- Only a call with exactly one argument compares. With none, or with two or
  more such as Kotlin's `ignoreCase` argument, a call keeps its accepted
  reading, the error of an unknown method. `admin` and `editor` are
  declarations, so the new user and the pushed role compare again, and the
  last line holds `[true, true, true]`.
- A call of an alias is the accepted comparison: the same result, reads,
  liveness and rollback. Calls render as written: after
  `admin = user.equals("admin")`, the rule that `why` shows is
  `admin = user.equals("admin")`.
- Only numbers, strings, booleans and lists change. Objects and instances
  keep their routing, so a class's own `equals` method still runs and a
  missing member still reads undefined; class names, dates, functions and
  regular expressions keep their errors; and reads such as `user.equals`
  without a call stay undefined.
- These are the source languages' names with Nucleoid's equality: `1`
  equals `1.0`, as Nucleoid has one number type, and `NaN` equals nothing,
  as with `===`, where the `Double` methods of Java, Kotlin and C# treat
  `NaN` as equal to itself.
- This is the executable entry
  `Nucleoid keeps a login check live with equals and Equals`
  in `tests/reference.md`. The
  [root contract](../nucleoid.spec.md#equals-method-aliases) and
  its three entries define the results, liveness and rollback.

### Lua-style inequality

```
stock = 4
wanted = 4
short = stock ~= wanted
assert: [short, 1 ~= "1", "a" ~= "b"], [stock != wanted, 1 != "1", "a" != "b"]
stock = 3
[short, 1 ~= "1", "a" ~= "b"]
```

- [NUC 278](nuc-0278.md) adds Lua's inequality operator `~=` as a second
  spelling of the accepted loose inequality `left != right`, with its
  precedence, evaluation order, liveness and rollback. `short` is a
  declaration, so the new stock compares again, and the last line holds
  `[true, false, true]`: `1 ~= "1"` is `false`, as `1 != "1"` is, where
  Lua compares values of different types as unequal.
- `~=` stands wherever `!=` does, operator sections such as
  `xs.filter(~= 2)`, operator functions such as `(~=)` and abbreviated
  comparisons such as `x > 1 and ~= 3` included, and in the interpolations
  of templates, f-strings and `"${...}"` string templates. It never
  assigns: `x ~= 1` compares, as `x != 1` does.
- A source is read as before first. Only when that reading fails and the
  source holds `~=` is it read once more, with each `~=` in code taken as
  `!=`, so every accepted source keeps its reading, and a source that
  neither reading accepts keeps its accepted error. A `~` that does not
  stand directly before one `=`, as in `a ~ = b` or `a ~== b`, raises
  `SyntaxError("Unexpected character '~'")` at the tilde, as before.
- `~=` keeps its text in strings, `$name` templates, template and f-string
  text, regular expressions and comments, and a mustache group that holds
  it stays text, so `"{{1 ~= 2}}"` gives `{{1 ~= 2}}`. Rules render with
  `!=`: after `short = stock ~= wanted`, the rule that `why` shows is
  `short = stock!=wanted`.
- Typed into the native REPL or workspace, a line holding `~=` in code is
  handled as a line holding a lone `~` is: it never opens a block or keeps
  a braced function body open, Ctrl+J after it keeps the current
  indentation, and Tab indents rather than completes after it. A `~=` line
  inside a block opened by an accepted header joins that block, and each
  submitted input reads `~=`.
- This is the executable entry
  `Nucleoid compares values with the Lua inequality ~=`
  in `tests/reference.md`. The
  [root contract](../nucleoid.spec.md#lua-style-inequality) and
  its three entries define the results, liveness and rollback.

### Exponentiation

- `base ** exponent` raises a number to a power and yields exactly the value
  of `Math.pow(base, exponent)`, including its coercions, NaN, infinities and
  signed zeros. It does not read the name `Math`, so a variable named `Math`
  changes `Math.pow` calls but never `**`.
- `**` binds tighter than `*`, `/` and `%` and groups to the right:
  `2 ** 3 ** 2` is `512` and `3 * x ** 2` is `3 * (x ** 2)`.
- As in Python, a prefix operator written before the base applies to the
  whole power: `-x ** 2` is `-(x ** 2)`, and `not`, `!`, `+`, `typeof`,
  `delete`, noun queries such as `sum of` ([NUC 75](nuc-0075.md)) and prefix
  stages such as `why` behave the same way. Write
  `(-x) ** 2` to raise a negative base. The exponent may carry its own sign:
  `2 ** -1` is `0.5`.
- `target **= exponent` is the compound spelling of
  `target = target ** (exponent)`, with every rule of compound arithmetic
  assignment.
- A declaration that uses `**` stays live, settles to `null` after a null
  read and freezes `.value` operands when it is stored, as other arithmetic
  does.

```
side = 3
volume = side ** 3
tower = 2 ** side ** 2
assert(volume, 27)
assert(tower, 512)
side = 2
assert(volume, 8)
assert(tower, 16)
rate = 0.5
growth = 16
growth **= rate
assert(growth, 4)
rate = 3
assert(growth, 64)
volume
```

- This is the complete
  `Nucleoid raises values to live powers with exponentiation` program in
  `tests/reference.md`, without its title and expected-return metadata; it
  returns `8`.
- `**` and `**=` are one token each and render canonically as
  `base**exponent`, parenthesizing an operand where needed so the text reads
  back as the same expression, such as `(-x)**2`. Each `**` takes one level
  of the expression nesting budget. Grammar, errors and edge cases are in the
  authoritative [exponentiation](../nucleoid.spec.md#exponentiation) section.

Full detail: [NUC 64](nuc-0064.md).

### Membership tests

- `item in collection` tests whether a list, a declared class's instances
  or a string holds `item`, and `item not in collection` tests that it does
  not. Over lists, classes and strings they give the results of
  `collection.includes(item)` and `!collection.includes(item)`: list items
  and instances match on their contents, as in `assert`, and a string holds
  the text of `item`, so `"ee" in "green"` is `true`.
- A null or undefined collection yields undefined in both forms, which a
  declaration stores as `null`, so a rule over a list that is not yet set
  waits for it. Any other value, such as a number
  or an object, raises `TypeError("<collection> is not a collection")`, as a
  quantifier does, so `"a" in {a: 1}` is an error rather than `undefined`.
- They stand at the level of `<` and `>`: `x + 1 in xs` adds first,
  `x in xs and y in ys` tests both, and `not x in xs` is `(not x) in xs`, as
  `not x < y` is; write `x not in xs`, or `x !in xs` as Kotlin does, to
  negate the test.
- A declaration that uses one stays live: it follows the list, the string
  or the class's population, and whatever `item` reads.

```
palette = ["red", "green"]
color = "green"
listed = color in palette
banned = color not in ["black"]
assert([listed, banned], [true, true])
palette = ["red"]
assert(listed, false)
assert("ee" in "green", true)
class Tag
urgent = Tag()
assert(urgent in Tag, true)
listed
```

- This is the complete `Nucleoid tests membership with in` program in
  `tests/reference.md`, without its title and expected-return metadata; it
  returns `false`.
- Both forms render as `(item in collection)` and
  `(item not in collection)`. `in` keeps its loop, comprehension, quantifier
  and property readings, and at the top level of a template interpolation
  it stays an ignored token: `` `${x in xs}` `` renders `x`, while
  `` `${(x in xs)}` `` tests membership. Grammar, errors and edge cases are
  in the authoritative [membership tests](../nucleoid.spec.md#membership-tests)
  section.

Full detail: [NUC 97](nuc-0097.md).

### Negated membership with !in

```
palette = ["red", "green"]
color = "blue"
unlisted = color !in palette
assert(unlisted, true)
palette.push("blue")
assert(unlisted, false)
assert(["z" !in "green", "ee" !in "green"], [true, false])
class Tag
urgent = Tag()
assert([urgent !in Tag, "late" !in Tag], [false, true])
assert(color !in palette, color not in palette)
unlisted
```

- This is the complete `Nucleoid negates membership tests with !in` program
  in `tests/reference.md`, without its title and expected-return metadata;
  it returns `false`.
- `item !in collection` is Kotlin's spelling of `item not in collection`:
  the same test, at the same level of `<`, over the same lists, classes and
  strings, with the same `null` waiting and `TypeError`. A declaration that
  uses it stays live, as `unlisted` follows `palette`.
- `!` and `in` are written together, on one line, as Kotlin writes them.
  `x ! in xs` and a `!` at the end of a line keep their syntax errors, and
  `!` before anything else keeps its prefix reading, so `!inx` negates
  `inx`.
- The test renders as `(item not in collection)` in rules, `why`, `affects`
  and `--graph`. At the top level of a template interpolation `!` stays an
  ignored token, as `not` does: `` `${x !in xs}` `` renders `x`, while
  `` `${(x !in xs)}` `` tests membership. Grammar, errors and edge cases are
  in the authoritative
  [negated membership with !in](../nucleoid.spec.md#negated-membership-with-in)
  section.

Full detail: [NUC 135](nuc-0135.md).

### Abbreviated membership tests

```
palette = ["red", "green"]
custom = ["teal"]
retired = ["green"]
color = "teal"
known = color in palette or in custom
usable = color in palette and not in retired
assert: [known, usable], [true, false]
color = "green"
assert: [known, usable], [true, false]
retired = []
usable
```

- This is the complete `Nucleoid abbreviates membership tests` program in
  `tests/reference.md`, without its title and expected-return metadata; it
  returns `true`.
- After `and`, `or`, `&&` or `||`, a membership test may leave out its left
  operand when the comparison written last before the logical operator has
  the same one: `color in palette or in custom` is
  `color in palette or color in custom`. `not in` and `!in` abbreviate as
  `in` does, as in `x in ys and !in xs`. A membership abbreviation may
  also continue a symbolic comparison, as in `port >= 1024 and in free`,
  and a symbolic abbreviation may continue a membership test, as in
  `x in xs or > 5`.
- The abbreviation follows the rules of
  [abbreviated combined comparisons](#abbreviated-combined-comparisons): it
  starts on the logical operator's line, continues the comparison written
  last and binds as the written-out test does. The parser builds the
  written-out tree, so `why`, rules and rendering are those of the
  written-out form, and the left operand is evaluated again by each test.
  `is` and `is not` comparisons are never continued, so `x is 1 or in ys`
  keeps its error.
- At the top level of a template interpolation membership tests are not
  read, and neither are their abbreviations: `` `${x in xs or in ys}` ``
  renders the value of `x`, while `` `${(x in xs or in ys)}` `` tests both
  lists. A mustache group keeps its text. Grammar, limits and edge cases
  are in the authoritative
  [abbreviated membership tests](../nucleoid.spec.md#abbreviated-membership-tests)
  section.

Full detail: [NUC 255](nuc-0255.md).

### Integer range literals

```
first = 2
last = 5
exclusive = first..<last
inclusive = first..=last
assert([exclusive, inclusive], [[2, 3, 4], [2, 3, 4, 5]])
last = 3
assert([exclusive, inclusive], [[2], [2, 3]])
first = 4
assert([exclusive, inclusive], [[], []])
first = -1
assert([exclusive.sum(), inclusive.length], [2, 5])
inclusive
```

- This is the complete `Nucleoid writes consecutive integers as range literals`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `[-1, 0, 1, 2, 3]`.
- `start..<end` lists the integers from `start` up to, but not including,
  `end`, and `start..=end` lists them through `end`, in ascending order. A
  range with no integer between its bounds is empty, as `4..<3` and `4..=3`
  are. A declaration that holds a range stays live: it follows its bounds,
  and `$Shift.hours = $Shift.start..<$Shift.end` holds for every shift.
- A range is an ordinary list, so list methods, membership tests,
  equality, indexing and JSON treat it as they treat a list literal:
  `(1..=4).sum()` is `10` and `2 in 0..<3` is `true`. Like every list, a
  range is truthy even when it is empty, so `while a..<b:` runs until the
  loop limit raises `Loop did not terminate`.
- Both bounds must be integers within `Number.MAX_SAFE_INTEGER` of zero,
  or the range raises `TypeError("Range bounds must be integers")`, and a
  range of more than 100,000 items raises `TypeError("Range is too large")`.
  An undefined bound, such as a missing property, makes the range
  undefined, which a declaration stores as `null`.
- The two dots and the `<` or `=` are written together, with nothing
  between them; spaces around the operator are free. Ranges bind more
  loosely than `+` and `-` and more tightly than comparisons and membership
  tests: `0..<n + 1` is `0..<(n + 1)` and `x in 1..=5` is `x in (1..=5)`.
  They do not chain, so `a..<b..<c` is a syntax error.
- Ranges are read only in a run of the parse passes that starts after every
  accepted pass, the section run and the
  [newline-separated list](#newline-separated-list-elements) run included,
  has failed, so every input the accepted grammar reads keeps its reading.
  That run separates list elements by line breaks too when it needs to, so
  a list written one element per line can hold ranges.
- A range is not read at the top level of a subscript's index, slice bound
  or step, of a `for` statement's source or of a `repeat` statement's
  count: `xs[0..<2]`, `for i in 0..<3:` and `repeat 0..<3:` keep their
  syntax errors. Write `xs[0:2]` for positions, and map a range,
  `(0..<3).map(i -> i * i)`, use a comprehension, `[i * i for i in 0..<3]`,
  or use `repeat 3:` to run over integers.
- Bare `..` and `...`, open ranges such as `..<n`, steps and descending
  ranges are not added. A range renders as `first..<last`. Grammar, errors
  and edge cases are in the authoritative
  [integer range literals](../nucleoid.spec.md#integer-range-literals)
  section.

Full detail: [NUC 148](nuc-0148.md).

### Indexing, slicing, and length

- Lists and instance lists index with brackets; the index may be a variable.
- Object bracket access has the same null, undefined, and dependency behavior as a dotted property read.
- A range is written `[start:end]`; either bound may be omitted, and a negative bound counts from the end.
- A range on a class's instance list, such as `Task[-2:]` or `Task[:]`, returns its instances in population order with the same bound rules, and depends on the population ([NUC 61](nuc-0061.md)).
- Both slice bounds are expressions whose references are checked when a class-level rule is declared.
- A step after a second colon, `[start:stop:step]`, takes every step-th item, and a negative step walks backward, as in Python: `xs[::2]`, `xs[1::2]` and `s[::-1]` ([Stepped slices](#stepped-slices), [NUC 125](nuc-0125.md)).
- A range literal is not read at the top level of an index, a slice bound or a step, so `xs[0..<2]` stays a syntax error; `xs[(0..<2)]` indexes by a list, which converts to a number as any index does ([Integer range literals](#integer-range-literals), [NUC 148](nuc-0148.md)).
- One subscript may hold several axes, an index or a slice each, applied from the outside in: `grid[r, c]` is `grid[r][c]`, and `grid[:, c]` is column `c` ([Multi-axis subscripts](#multi-axis-subscripts), [NUC 180](nuc-0180.md)).
- `.length` is a dependency on the collection.

```
meeting.time[-17:]
```

- The last 17 characters.

Full detail: [NUC 10](nuc-0010.md).

### Multi-axis subscripts

```
grid = [[1, 2, 3], [4, 5, 6]]
def column(c) => grid[:, c]
assert: [column(0), column(2)], [[1, 4], [3, 6]]
grid.push([7, 8, 9])
column(1)
```

- This is the complete `Nucleoid reads a column that a function parameter chooses with a multi-axis subscript` program in `tests/reference.md`, without its title and expected-return metadata; it returns `[2, 5, 8]`.
- [NUC 180](nuc-0180.md) adds multi-axis subscripts `value[axis, axis, ...]`, the axis-per-comma subscripts of NumPy, Julia, MATLAB and C#. Each axis is an index or a slice, steps included, and the axes apply from the outside in: `grid[r, c]` is `grid[r][c]`, `grid[r, a:b]` is `grid[r][a:b]`, and a slice that other axes follow applies them to every item it takes, so `grid[:, c]` is column `c` and `grid[a:b, c:d]` the block of rows `a` up to `b` and columns `c` up to `d`.
- `column(c)` reads the column that its parameter chooses. A callback cannot read the parameters of an enclosing function, so `def column(c) => grid.map(row -> row[c])` raises `ReferenceError("c is not defined")` when it is called, while the axes of a subscript are evaluated once, in the scope where the subscript stands. Each call reads the grid as it is, so after the push `column(1)` holds three items.
- Over lists, `value[a:b, axes]` gives what `value[a:b].map(item -> item[axes])` gives, and a stored declaration whose subscript reads through a `null` item settles to `null`, as that callback does. A string slice applies the following axes to its characters, so with `word = "abc"`, `word[1:, 0]` is `["b", "c"]`, and a slice of any other value gives undefined. A declaration or class-level rule that holds a multi-axis subscript is live: it follows the value, the axes and every element that it read.
- The `[` touches the value it subscripts: it follows a name, a `$Class` reference, a keyword other than the null keyword, `)`, `]` or `}` without a space. So `xs [0, 1]` with a space, `const [a, b] = pair` and a list line that starts with `[` keep their accepted syntax errors, a trailing comma or an empty axis stays a syntax error, and `(value)[r, c]` subscripts any other operand. Only inputs that the accepted parser rejects are read with multi-axis subscripts, so every accepted program keeps its reading; an input that it rejected may now report another error, the one where the final reading stops further.
- Up to its first slice axis a multi-axis subscript is the chain of single subscripts, and it renders as that chain, as `grid[2][1]`, in `why`, in the standing conditions that `--graph` lists and in error messages; a slice that other axes follow renders as written without spaces, as `grid[:,3]`. Assigning to either raises `SyntaxError("Cannot assign to <target>")` with that rendering. See the authoritative [multi-axis subscripts](../nucleoid.spec.md#multi-axis-subscripts) section.

Full detail: [NUC 180](nuc-0180.md).

### Semicolon-separated list rows

```
a = 2
grid = [a, 0; 0, a]
assert: grid, [[2, 0], [0, 2]]
a = 5
grid
```

- This is the complete `Nucleoid writes a grid row by row with semicolons and keeps it live` program in `tests/reference.md`, without its title and expected-return metadata; it returns `[[5, 0], [0, 5]]`.
- [NUC 199](nuc-0199.md) separates the rows of a list literal with semicolons, as MATLAB, Octave and Julia write a matrix: `[a, b; c, d]` is the list of rows `[[a, b], [c, d]]` and `[a; b]` is the column `[[a], [b]]`. A final semicolon closes the last row, so `[a, b;]` is the one row `[[a, b]]`, and a row may end with a comma, as a list may. Rows may differ in length, stand on lines of their own and hold any item that a list holds, lists of rows included.
- A list of rows is the nested list that it spells, so `grid[1][0]` and `grid[1, 0]` read a cell, and its cells stay live: `grid` follows `a`. It renders as that nested list, as `[[a,0],[0,a]]`, in the rule that `why` reports, in the condition nodes that `--graph` lists and in error messages.
- A list reads as rows only when a semicolon stands directly inside its brackets, and only inputs that the accepted parser rejects are read with rows, so every accepted program keeps its reading. A row holds at least one cell, so `[;]` and `[1; ; 2]` raise `SyntaxError("Unexpected ';'")`, and an input that the accepted parser rejected may now report another error, the one where the final reading stops further. A mustache group never reads rows. See the authoritative [semicolon-separated list rows](../nucleoid.spec.md#semicolon-separated-list-rows) section.

Full detail: [NUC 199](nuc-0199.md).

---

## 4. Types and Instances

### Declaring a type

- `class Entity` declares an empty type without a placeholder body.
- The explicit `class Entity:` form with an indented `pass` remains valid.
- A bare header ends at a statement boundary and does not adopt the next statement as a constructor.
- An indented body still requires a colon. Inheritance keeps its colon grammar and may also be spelled with `extends`, as [Subtypes](#subtypes) shows.
- `$Name` is the type; `Name` is the list of its instances.
- `typeof $Name` is `Class`; `typeof Name` is `List`.
- Every declared type is added to the global `Class` list.
- Assignments reading `Class.length` update when a type is declared; re-declaring a type does not increase the count.

```
class Entity
```

### Constructors

- Parameters may be declared on the type, with optional annotations.
- A bodyless header may keep the same parameter list, such as `class Shell(code: int)`; parameters alone do not create or assign properties.
- A parameter written `this.name` or `self.name` also assigns the property it names, so `class Shape(this.type: str)` declares the first form below; see [Initializing constructor parameters](#initializing-constructor-parameters).
- An equivalent form declares attributes plus an `init` function.
- A missing argument leaves the attribute `null`.

```
class Shape(type: str):
    this.type = type
```

```
class Shape:
    type: str

    def init(type: str):
        this.type = type
```

### Default named constructors

- Ordinary typed and untyped class headers support positional arguments,
  names in any order, and positional arguments followed by names. There is no
  star marker or named-only class mode.
- Labels do not read or assign caller variables. Values run once in source
  order, then bind by declared name; omitted parameters without literal
  defaults remain `null`.
- The values remain constructor snapshots, not new reactive relationships.
  Binding validation precedes all RHS evaluation, including `.value` reads.
- `class Point` can adopt an ordinary `def init(x, y):` body and parameter
  list. Binding a declared parameter by name adds no automatic fields or
  defaults; a label that names no parameter becomes a property, as
  [Unknown constructor arguments as properties](#unknown-constructor-arguments-as-properties)
  describes, and scalar defaults have their own
  [bounded contract](#literal-parameter-defaults).
- Named shared class-rule construction also sees the declaration caller's
  parameters; legacy positional shared construction keeps its existing scope.
- Inheritance uses the nearest nonempty constructor body's signature; a child
  can forward positional, named or mixed values with `super(...)`.
- This revision intentionally removes star headers and changes bare
  constructor `name=value` from caller assignment to label binding.
  `Legacy((b=2), (a=1))` explicitly preserves positional assignment effects.
  Compound and member assignments remain positional. Functions, methods,
  built-ins and direct `init` calls keep assignment-expression behavior.
  Class aliases gain no construction route.
- Duplicate bindings (including positional plus named) and positional
  arguments after labels raise explicit `TypeError`s before value effects or
  instance creation. Star headers raise the ordinary
  parameter `SyntaxError`; existing transactions still restore partial
  construction and graph/class state on failure.
- This is the exact paired `Nucleoid constructs an object with named parameters`
  example in `tests/reference.md`.

```
class Point(x, y):
    this.x = x
    this.y = y
point = Point(y=4, x=3)
assert(point, {"id": "point", "x": 3, "y": 4})
```

- Exact binding/error rules are in the authoritative
  [default named constructors](../nucleoid.spec.md#default-named-constructors)
  section; [NUC 47](nuc-0047.md) records this isolated candidate revision.

### Unknown constructor arguments as properties

```
class Shape(type):
    this.type = type
shape1 = Shape(type="SQUARE", color="RED")
assert(shape1, {"id": "shape1", "type": "SQUARE", "color": "RED"})
shape1.color
```

- A constructor label that names no parameter of the effective constructor
  becomes a property ([NUC 136](nuc-0136.md)). The call acts as if that
  constructor declared the name as one more parameter and its statements
  were followed by `this.<name> = <name>`, so `shape1` is the instance that
  `class Shape(type, color):` with `this.type = type` and
  `this.color = color` would build.
- Every constructor takes such labels: bodyless and parameterless headers,
  inherited constructors, `super(...)`, adopted `def init` and
  `def __init__(self, ...)`, initializing parameters, defaults, rest
  parameters, `new`, nested and collection instances, shared class rules
  and `is` assignments.
- The assignments run after the constructor's own statements, so the
  statements can read the name and a label replaces a property they set.
  They run however the statements end, after an early `return` too, so an
  expression-bodied `def init(...) => value` keeps its labels; that is the
  one deliberate difference from the written-out spelling. A failing
  statement still rolls back the whole instance.
- Values are snapshots evaluated once in source order, labels never assign
  caller variables, and class-level rules still apply after construction.
- Positional values never fill these labels. A repeated label, a positional
  argument after a label and a label naming a rest parameter still raise
  their `TypeError`s before any value runs. A misspelled label is no longer
  an error: it becomes a property of its own.
- Functions, methods, built-ins and direct `init` calls keep their
  assignment-expression arguments, and no syntax is added.
- This is the exact
  `Nucleoid builds an instance from unknown constructor arguments` example
  in `tests/reference.md`. The authoritative
  [root section](../nucleoid.spec.md#unknown-constructor-arguments-as-properties)
  and its eight appended entries define the behavior.

### Instances from object entries

```
class Order
$Order.total = $Order.qty * $Order.price
quotes = [{sku: "pen" qty: 3 price: 2}, {sku: "ink" qty: 1 price: 9}]
order = Order.from(quotes.find(q -> q.price > 5))
quotes[1].qty = 4
[order, quotes[1]]
```

- This is the complete `Nucleoid creates an instance from the entries of the object a query finds`
  program in `tests/reference.md`, without title or expected-return metadata;
  its expected return is
  `[{"id":"order","price":9,"qty":1,"sku":"ink","total":9},{"price":9,"qty":4,"sku":"ink"}]`.
- `Name.from(source)` ([NUC 218](nuc-0218.md)) creates one new instance of
  the declared class `Name` from the entries of the object `source` and
  returns it, exactly as the constructor call with those entries as named
  arguments, in entry order, creates it: `order` is the instance that
  `order = Order(sku="ink", qty=1, price=9)` would build.
- An entry whose key names a parameter of the effective constructor binds
  it, and every other entry becomes a property, as an unknown label does.
  The entries are those that `for key, value of source` visits, each value
  as it stands, so the instance keeps its values when the source changes,
  and an instance's `id` is never copied.
- The call names the instance wherever the constructor call would, when its
  receiver is the class's name or a variable that holds it: in an
  assignment such as `order = ...`, in an `is` assignment and in a property
  assignment, which makes it a nested instance. Anywhere else, and with a
  receiver such as `$Order`, it is anonymous. Class-level rules apply, the
  population grows, and a failure rolls the instance back.
- In a class-level rule such as `$Order.item = Item.from(d)`, each order
  gets its own nested instance, which a change of what the rule reads
  replaces, while `$Order.item = Item(sku=d.sku)` creates one shared instance
  when it is declared. An error that the call raises for an order is raised
  by the statement that creates the order. A rule that copies the instance
  itself, `$Order.copy = Item.from($Order)`, skips its own `copy` entry, as
  `{...$Order}` does.
- A source that is not an object raises
  `TypeError("from expects an object")`, and a key that no named argument
  can spell, such as `"first name"`, raises
  `TypeError("Cannot use 'first name' as a property")`. Only calls of
  `from` on a receiver that reads a declared class change. See the
  [entries contract](../nucleoid.spec.md#instances-from-object-entries).

### Population find-or-create

```
class Customer
class Order
$Order.customer = Customer.findOrCreate({name: $Order.buyer})
Order(buyer="Bo Chen").buyer = "Ann Lee"
[Order[0].customer == Order(buyer="Ann Lee").customer, Customer.length]
```

- This is the complete `Nucleoid gives the orders of one buyer the one customer that it finds or creates`
  program in `tests/reference.md`, without title or expected-return metadata;
  its expected return is `[true,2]`.
- `Name.findOrCreate(match)` and `Name.findOrCreate(match, defaults)`
  ([NUC 227](nuc-0227.md)) return the first instance of the declared class
  `Name` whose properties equal every entry of the object `match`, compared
  as `==` compares. When none does, they create one from the entries of
  `match` followed by those of `defaults`, exactly as `Name.from` creates
  it, and return it, so only a created instance gets `defaults`.
- The call gives what
  `Name.find(x -> x.K1 == m.K1 and ... and x.Kn == m.Kn) ?? Name.from({...m, ...d})`
  gives after `m = match` and `d = defaults`, with every argument evaluated
  once. The instance it creates is always anonymous: it is never named
  after an assignment target or nested in the owner of a class-level rule.
- In the class-level rule each order runs the call, so orders with equal
  buyers share one customer. The first order creates the customer of
  `"Bo Chen"`; when its buyer changes to `"Ann Lee"`, it moves to a new
  customer for that buyer, which the next order finds.
  Like its twin, a standing call reads the population and each compared
  property of the instances it tests up to the first match, but nothing of
  an instance it creates.
- A `match` that is not an object, and `defaults` that are neither omitted,
  `null`, undefined nor an object, raise
  `TypeError("findOrCreate expects an object")`, and a key that no named
  argument can spell raises `TypeError("Cannot use '<key>' as a property")`,
  both before the search. Only calls of `findOrCreate` on a receiver that
  reads a declared class change. See the
  [find-or-create contract](../nucleoid.spec.md#population-find-or-create).

### Comma-free named arguments

```
class Order
tea = Order(qty=2 price=3)
due = Order.sum(order -> order.qty * order.price)
assert: due, 6
tea.qty = 4
Order(
    qty=1
    price=5
)
due
```

- This is the complete `Nucleoid separates named arguments by spaces or line breaks`
  program in `tests/reference.md`, without title or expected-return metadata;
  its expected return is `17`.
- A named argument may follow another named argument without a comma
  ([NUC 175](nuc-0175.md)), as an explicit object property follows another:
  `Order(qty=2 price=3)` means exactly `Order(qty=2, price=3)`, on one line
  or with each argument on a line of its own inside the parentheses.
- The rule applies to the calls whose `NAME=value` arguments are labels when
  the callee is a class: a call of a bare name, also grouped, after `new` or
  written as an at variable, and `super(...)`. The call builds the argument
  list of its comma spelling, so a class binds the labels and a function,
  method or built-in receives positional assignment expressions, exactly as
  with commas.
- Only the boundary between two named arguments loses its comma. A
  positional argument after a named one, a named argument after a positional
  one, `b`, `b==2`, `b.c=2` and `b+=2` after a named argument, and the
  arguments of member and method calls, such as `S().m(b=1 a=5)`, keep their
  accepted errors. See the
  [comma-free named argument contract](../nucleoid.spec.md#comma-free-named-arguments).

### Semicolon-separated argument rows

```
class Room
Room(
    beds=2, rate=40;
    beds=1, rate=30
).sum(room -> room.beds * room.rate)
```

- This is the complete `Nucleoid separates the argument rows of a call with semicolons`
  program in `tests/reference.md`, without title or expected-return metadata;
  its expected return is `110`.
- A call may take several rows of arguments separated by `;`
  ([NUC 229](nuc-0229.md)), as a list literal takes rows since
  [NUC 199](nuc-0199.md): `Room(beds=2, rate=40; beds=1, rate=30)` means
  exactly `[Room(beds=2, rate=40), Room(beds=1, rate=30)]`, one call per
  row, in order, and the list of their results.
- Rows follow a callee written as a name chain: a name, `this` or `self`,
  or a `$Class` reference, with any number of `.name` steps, also after
  `new` or grouped. Each row is an argument list of its own: rows may
  differ in length, a comma may end a row, a final `;` closes the last one,
  and line breaks inside the parentheses never separate rows.
- A `;` after any other callee, in `super(...)`, in a grouping such as
  `(1; 2)` and in a parameter list keeps its accepted error, and an empty
  row, as in `f(;)` or `f(1; ; 2)`, is an error. See the
  [argument row contract](../nucleoid.spec.md#semicolon-separated-argument-rows).

### Initializing constructor parameters

- A constructor parameter written `this.name` or `self.name` declares the
  parameter `name` and assigns it to the new instance's property `name`, as
  Dart's initializing formals and TypeScript's parameter properties do
  ([NUC 87](nuc-0087.md)).
- `class Point(this.x, this.y)` declares exactly the class that
  `class Point(x, y):` with the indented `this.x = x` and `this.y = y`
  declares: the same parameters, constructor statements, binding, `why`
  rules, graph keys and canonical rendering.
- The prefix applies to the parenthesized list of a class header in every
  header form, bodyless, with a colon body, with a colon parent or with
  `extends`, and to the parenthesized list of a `def init` written in a
  class's indented body. Annotations, literal defaults, labels and a final
  rest parameter keep their meanings.
- The assignments run first, in parameter order, before every written
  statement, including a leading `super(...)`, which may assign the same
  property again. A header with a prefixed parameter therefore has a
  nonempty constructor even without a body, and a bodyless subclass header
  with one is its own nearest nonempty constructor.
- Parameters without the prefix still create no properties. Every other
  parameter list, every bare signature and every other spelling after
  `this` keep their accepted errors.
- This is the exact
  `Nucleoid initializes properties from constructor parameters` example
  in `tests/reference.md`.

```
class Point(this.x, this.y)
class Box(this.width, self.height):
    this.area = width * height
p = Point(3, 4)
b = Box(2, 5)
assert(p, {"id": "p", "x": 3, "y": 4})
assert([b.width, b.height, b.area, Box.length], [2, 5, 10, 1])
b.area
```

- Exact rules are in the authoritative
  [initializing constructor parameters](../nucleoid.spec.md#initializing-constructor-parameters)
  section.

### Python-style self parameters

- A method written with `def` directly in a class's indented body may
  declare its receiver as a leading `self` parameter, as Python methods do
  ([NUC 107](nuc-0107.md)). `def deposit(self, amount):` declares exactly
  what `def deposit(amount):` declares, and a call passes no receiver:
  `account.deposit(5)`.
- `def __init__(self, ...)` declares the class's `init` constructor:
  `def __init__(self, balance):` is exactly `def init(balance):`, so
  `Account(100)` runs it. The parameters after the receiver keep their
  prefixes, literal defaults, annotations and a final rest parameter. A
  `def __init__` without the receiver stays an ordinary method of that name.
- The receiver is `self` or `this`, first in the list and followed by `,` or
  `)`, in a block, same-line or arrow method. It adds no binding: the body
  reads the receiver through `self` or `this` as every method does, and
  canonical source writes the method without it.
- Only methods directly in a class's indented body take the receiver.
  Functions, function literals, arrows, lambdas, `function` declarations,
  same-line class bodies, class headers and bare signatures keep the
  accepted `Expected a parameter but found keyword 'this'` error, and so do
  a receiver with an annotation, a default or a prefix, a second receiver
  and a receiver that is not first.
- `super().__init__(...)` keeps its accepted behavior and passes no
  arguments to the parent's constructor, so a subclass forwards them with
  `super(...)`. `class Dog(Animal):` still declares a constructor parameter;
  `class Dog extends Animal:` names the parent.
- This is the exact
  `Nucleoid accepts self parameters in methods and constructors` example
  in `tests/reference.md`.

```
class Counter:
    def __init__(self, start):
        self.count = start
    def add(self, step):
        self.count = self.count + step
        return self.count
    def doubled(self) => self.count * 2
counter = Counter(3)
assert(counter.add(4), 7)
assert([counter.count, counter.doubled()], [7, 14])
counter.doubled()
```

- Exact rules are in the authoritative
  [Python-style self parameters](../nucleoid.spec.md#python-style-self-parameters)
  section.

### Python-style True and False

```
ready = True
done = False
status = "go" if ready and not done else "wait"
def toggle(flag = False) => not flag
assert([status, toggle(), toggle(True)], ["go", true, false])
done = True
assert(status, "wait")
True = "yes"
assert([ready, True], [true, "yes"])
delete True
[True, typeof False]
```

- [NUC 234](nuc-0234.md) reads Python's `True` and `False` as the booleans
  `true` and `false`, as `None` already reads as `null`. They stay names:
  a read gives the boolean exactly where it would otherwise raise
  `ReferenceError("True is not defined")`, in every value position, so
  `typeof True` is `"boolean"` and `True == true` is `true`.
- Every binding wins, as for any name: parameters, loop names, variables,
  classes, enums and functions named `True` or `False`. After
  `True = "yes"`, `True` reads `"yes"` until `delete True`, while `ready`,
  declared from the boolean, keeps `true`: the read records no dependency.
  Properties such as `o.True` and `{True: 1}` keys are not names.
- Parameter defaults and enum member values take them as literals, even
  when a binding named `True` exists: `def toggle(flag = False)`,
  `class Flag(this.on = True)` and `enum Mode: ON = True, OFF = False`.
- Word positions keep their text: `state is True` stores `"True"`, and
  `flag is True` compares with that text, so it is `false` for every
  boolean. Write `flag is true` or `flag == True` there.
- This is the executable entry
  `Nucleoid reads Python's True and False as booleans until a binding takes the name`
  in `tests/reference.md`; it returns `[true, "boolean"]`. The
  [root contract](../nucleoid.spec.md#python-style-true-and-false) and its
  five entries define deferred reads, other paths such as `True()` and
  `$True`, which keep their errors, and the near misses.

### Nil as null

```
reply = nil
shown = reply ?? "waiting"
def upper(name) => nil if name == "" else name.toUpperCase()
assert([shown, upper(""), upper("ada"), typeof nil], ["waiting", null, "ADA", "null"])
nil = "bound"
assert([reply, shown, nil], [null, "waiting", "bound"])
reply = "hi"
assert(shown, "hi")
delete nil
[nil, typeof nil]
```

- [NUC 237](nuc-0237.md) reads `nil`, which Ruby, Go, Swift and Lua write
  for the absent value, as `null`, as Nucleoid already reads `None` and
  `undefined`. It stays a name: a read gives `null` exactly where it would
  otherwise raise `ReferenceError("nil is not defined")`, in every value
  position, so `typeof nil` is `"null"` and `nil == null` is `true`.
- Every binding wins, as for any name: parameters, loop names, variables,
  classes, enums and functions named `nil`. After `nil = "bound"`, `nil`
  reads `"bound"` until `delete nil`, while `reply`, declared from `nil`,
  keeps `null`: the read records no dependency. Properties such as `o.nil`
  and `{nil: 1}` keys are not names.
- Parameter defaults and enum member values take it as the literal
  `null`, even when a binding named `nil` exists:
  `def greet(name, title = nil)`, `class Contact(name, phone = nil)` and
  `enum Slot: EMPTY = nil, FULL = 1`.
- Word positions keep their text: `state is nil` stores `"nil"`, and
  `value is nil` compares with that text, so it is `false` when `value` is
  `null`. Write `value is null` or `value == nil` there.
- This is the executable entry
  `Nucleoid reads nil as null until a binding takes the name` in
  `tests/reference.md`; it returns `[null, "null"]`. The
  [root contract](../nucleoid.spec.md#nil-as-null) and its four entries
  define deferred reads, other paths such as `nil()` and `$nil`, which
  keep their errors, and the near misses.

### Instance keywords

- `this` and `self` are interchangeable keywords for the current instance in constructors, methods, and class-level rules.
- Either spelling reads and writes the same properties; both may be mixed in one body without declaring a receiver parameter.
- A method may still declare its receiver as a leading `self` parameter, which adds no binding; see [Python-style self parameters](#python-style-self-parameters).
- Neither keyword may be rebound. Using either without a current instance raises `ReferenceError("this is not defined")`; rebinding either raises `TypeError("Cannot assign to 'this'")`.

### Instances

- Creating an instance registers it in the type's list and returns it.
- The variable name becomes the instance `id`.
- An instance created without a variable name gets a generated `id`.
- Instances are addressed by index `Name[0]`, by id `Name["id"]`, or by query `Name.find(...)`.
- `Name[1:]`, `Name.at(-1)`, `Name.list()` and `Name.all()` read them by range, by position from either end, and all at once, in population order ([NUC 61](nuc-0061.md)).
- `Name.first()` and `Name.last()` are the first and latest created instances, exactly `Name.at(0)` and `Name.at(-1)`, and `Name.first(predicate)` and `Name.last(predicate)` are `Name.find(predicate)` and `Name.findLast(predicate)` ([NUC 117](nuc-0117.md)).

### Population instance removal

```
class Robot(name, battery):
    this.name = name
    this.battery = battery
$Robot.low = $Robot.battery < 20
r1 = Robot("r1", 80)
r2 = Robot("r2", 15)
r3 = Robot("r3", 10)
charging = Robot.filter(robot -> robot.low).map(robot -> robot.name)
assert([Robot.length, charging], [3, ["r2", "r3"]])
Robot.remove(r2)
assert([Robot.length, charging], [2, ["r3"]])
r1.battery = 5
assert(charging, ["r1", "r3"])
charging.length
```

- This is the complete `Nucleoid removes an instance with every property it holds through its class`
  program in `tests/reference.md`, without title or expected-return metadata;
  its expected return is `2`.
- `Name.remove(instance)` ([NUC 162](nuc-0162.md)) removes an instance in `Name`'s own population, the one `Name.length` counts, in one statement. It deletes every property the instance holds, the most recently added first, so `r2.low`, which a class-level rule derived, goes before `r2.battery` and `r2.name`, and then the instance, which leaves its population as `delete Robot[1]` removes it. The variable named by its id, `r2`, is unbound.
- `delete` keeps its rule: `delete r2` alone raises `TypeError("Cannot delete object 'r2'")` while `r2` holds a property.
- Population counts, mappings, filters and class-level rules follow the removal, and a failure later in the statement or its transaction restores the instance, its properties, the variable and every dependent.
- Any other first argument, a subclass instance through its parent class among them, raises `TypeError("remove expects an instance of <Name>")` before anything is deleted, and the call is undefined. A subclass instance leaves through its own class. See the [removal contract](../nucleoid.spec.md#population-instance-removal).

### Population clearing

```
class Alarm(zone, level):
    this.zone = zone
    this.level = level
$Alarm.urgent = $Alarm.level > 2
Alarm("dock", 3)
Alarm("gate", 1)
urgent = Alarm.filter(alarm -> alarm.urgent).map(alarm -> alarm.zone)
assert([Alarm.length, urgent], [2, ["dock"]])
Alarm.clear()
assert([Alarm.length, urgent], [0, []])
Alarm("yard", 4)
urgent
```

- This is the complete `Nucleoid clears every instance of a class with the properties they hold`
  program in `tests/reference.md`, without title or expected-return metadata;
  its expected return is `["yard"]`.
- `Name.clear()` ([NUC 167](nuc-0167.md)) removes every instance in `Name`'s own population, the one `Name.length` counts, in one statement, in population order. Each instance leaves as `Name.remove(instance)` removes it: its properties first, the most recently added first, so `urgent`, which a class-level rule derived, goes before `level` and `zone`, and then the instance.
- Population counts, mappings, filters and class-level rules follow the clearing, and instances created later join the emptied population. A failure later in the statement or its transaction restores every instance, its properties, its variable and every dependent.
- Subclass instances belong to their own classes' populations, so they stay, and a subclass's `clear` removes only its own instances. An empty population is left as it is, the arguments are evaluated and ignored, and the call is undefined. See the [clearing contract](../nucleoid.spec.md#population-clearing).

### Predicate population removal

```
class Session(user, idle):
    this.user = user
    this.idle = idle
limit = 30
$Session.stale = $Session.idle > limit
Session("ana", 45)
Session("bo", 10)
Session("cy", 35)
users = Session.map(session -> session.user)
assert([Session.length, users], [3, ["ana", "bo", "cy"]])
Session.removeWhere(session -> session.stale)
assert([Session.length, users], [1, ["bo"]])
Session("di", 50)
users
```

- This is the complete `Nucleoid removes the instances of a class that meet a condition with the properties they hold`
  program in `tests/reference.md`, without title or expected-return metadata;
  its expected return is `["bo","di"]`.
- `Name.removeWhere(predicate)` ([NUC 172](nuc-0172.md)) removes every instance in `Name`'s own population for which the predicate holds, in one statement. The predicate is called as `Name.filter` calls its callback, once for each instance and before anything is removed, so the call removes exactly what `Name.filter(predicate)` selects. Each selected instance then leaves as `Name.remove(instance)` removes it: its properties first, the most recently added first, so `stale`, which a class-level rule derived, goes before `idle` and `user`, and then the instance.
- Population counts, mappings, filters and class-level rules follow the removal. The call removes once, where it runs, so instances created later join the population whether the predicate holds for them or not, as the stale `di` does. A failure later in the statement or its transaction restores every removed instance, its properties, its variable and every dependent.
- Subclass instances belong to their own classes' populations, so they stay, and a subclass's `removeWhere` removes only its own instances. A predicate that holds for no instance leaves the population as it is, anything but a function raises `TypeError("removeWhere expects a function")` before anything is removed, and the call is undefined. See the [predicate removal contract](../nucleoid.spec.md#predicate-population-removal).

### Subtypes

- A subtype names its supertype after the colon; `super(...)` invokes its constructor.
- `super(...)` advances from the constructor currently executing; subtypes without constructors use the nearest ancestor constructor.
- Class-level rules on the supertype apply to subtype instances.
- Direct or indirect inheritance cycles are rejected when the type is declared or re-declared.

```
class Truck: Vehicle
    def init make, payload:
        super(make)
        this.payload = payload
```

- `extends` is an optional spelling of the parent, as JavaScript, TypeScript, Java, PHP, Dart, Scala and Groovy write it ([NUC 78](nuc-0078.md)). It follows the class name and the optional parameter list: `class Truck extends Vehicle:` and `class Truck(make, payload) extends Vehicle:` take the same indented or same-line body as the colon spelling.
- Without a colon, `class Van extends Vehicle` is a bodyless subtype, exactly `class Van: Vehicle` with an indented `pass`. Like `class Entity`, it ends at a statement boundary and does not adopt the next statement as a constructor; an indented body still requires the colon.
- Every spelling declares the same class: parent, constructors, `super`, populations, class-level rules, graph keys and canonical rendering are unchanged, and canonical source keeps the colon spelling.
- `extends` is not a keyword. Only `extends` directly after a class name or its parameter list starts the clause; variables, properties, parameters, functions, methods and classes named `extends` keep their meanings.

```
class Truck extends Vehicle:
    def init make, payload:
        super(make)
        this.payload = payload
class Van extends Vehicle
```

### Bare zero-argument super calls

- Bare `super` is the primary expression `super()`; it always passes zero arguments and returns `null` on success.
- The parent's constructor runs on the same receiver, without adding an instance to the parent's population.
- In a constructor, resolution advances from the constructor currently executing; in a method, it falls back to the actual receiver's class.
- A receiver with no parent makes the call a no-op returning `null`; missing parent parameters remain `null`.
- Without an instance receiver, either spelling raises `ReferenceError("super is not defined")`.
- An immediate `(` still introduces explicit arguments, including when whitespace precedes it; `super(arguments...)` is unchanged.
- A logical newline or semicolon is not skipped to find arguments; `super` followed by `(7)` on the next logical line is a zero-argument call and then a separate expression.
- Line breaks already suppressed inside `(` or `[` retain their existing meaning; `(super` followed by `(7))` inside the same parentheses is still the explicit call `super(7)`.
- Existing postfix and operator grammar applies; bare `super` is also usable in assignments, returns, and expression bodies.
- The existing adjacent-statement grammar is unchanged: `super amount` parses as a zero-argument call followed by the expression `amount`, not an argument-bearing call.

```
class Parent:
    def init():
        this.ready = true

class Child: Parent
    def init():
        super
        this.code = 7

child = Child()

assert(child.ready, true)
assert(child.code, 7)
```

### Redefining and deleting

- Re-declaring a type preserves the class list and existing instances.
- New attributes are `null` on existing instances.
- `delete` removes an instance and returns whether anything was removed.
- Deletion is refused while the instance still has properties.
- `Name.remove(instance)` deletes an instance's properties and then the instance in one statement; see [Population instance removal](#population-instance-removal) ([NUC 162](nuc-0162.md)).
- `Name.clear()` removes every instance in a class's own population, each as `Name.remove(instance)` removes it; see [Population clearing](#population-clearing) ([NUC 167](nuc-0167.md)).
- `Name.removeWhere(predicate)` removes every instance in a class's own population for which the predicate holds, each as `Name.remove(instance)` removes it; see [Predicate population removal](#predicate-population-removal) ([NUC 172](nuc-0172.md)).
- `Name.from(source)` creates one new instance of a class from an object's entries, as the constructor call with those entries as named arguments does; see [Instances from object entries](#instances-from-object-entries) ([NUC 218](nuc-0218.md)).
- `Name.findOrCreate(match, defaults)` returns the first instance of a class whose properties equal an object's entries, or creates one from them and the defaults as `Name.from` does; see [Population find-or-create](#population-find-or-create) ([NUC 227](nuc-0227.md)).
- A variable name is reusable after its instance is deleted.

Full detail: [NUC 3](nuc-0003.md); accepted compact headers: [NUC 14](nuc-0014.md); candidate bare calls: [NUC 16](nuc-0016.md); extends clauses: [NUC 78](nuc-0078.md); initializing constructor parameters: [NUC 87](nuc-0087.md).

---

## 5. Properties

- A property is created by assigning to it, and behaves like a variable assignment.
- A property may be assigned from one that does not exist yet; the result is `null` until it does.
- Assigning again replaces the relationship; self-reference reads the current value.

```
order1.upc = "04061" + order1.barcode
```

- `null` until `order1.barcode` is set, then `"0406194067"`.

### Chains through references

- A property may read through another instance, and the dependency follows the reference.
- Replacing the referenced instance re-points the dependency.
- Writing through a reference records the rule on the referenced instance.

```
user1.plan = basic
user1.bill = user1.plan.rate * 12
```

- `120`; after `user1.plan = pro`, `360`; after `pro.rate = 40`, `480`.

### Null, value, and deletion

- Reading through a missing link yields `null`; writing through one raises.
- `value` may not be used as a property name.
- Deleting a property makes its dependents `null` and leaves others untouched.

Full detail: [NUC 4](nuc-0004.md).

### Transitive property paths

```
class Player
cy = Player()
bo = Player(next=cy)
ana = Player(next=bo)
cy.next = ana
turns = ana.next*
after = ana.next+
assert: [turns, after], [[ana, bo, cy], [bo, cy, ana]]
dee = Player(next=ana)
cy.next = dee
[turns.length, after.length]
```

- This is the complete `Nucleoid follows a ring of references around to its start with transitive paths` program in `tests/reference.md`, without its title and expected-return metadata; it returns `[4, 4]`.
- [NUC 179](nuc-0179.md) adds the transitive property paths `OBJECT.NAME+` and `OBJECT.NAME*`, SPARQL's `:next+` and `:next*`. `ana.next+` lists every value that following `next` one or more times from `ana` reaches, nearest first and each value once, and `ana.next*` lists `ana` first and then the same values without repeating it. Around the ring, `ana.next+` ends with `ana` itself, which `cy.next` reaches.
- The walk is breadth first. A list-valued property fans out to its items in order, `null` and undefined end their branch, and a value already reached is not followed again, so a path ends on cycles and on chains of any length, where a recursive helper or rule raises `TypeError("Maximum expression depth exceeded")` or `TypeError("Circular Dependency")`.
- A path is live: it records every link it reads, so `turns` and `after` follow the new player into the ring, and `$Person.ancestors = $Person.parent+` keeps every person's ancestors. A `null` link ends its branch without settling the declaration to `null`.
- The suffix stands directly after the property name. Only inputs that the accepted parser rejects are read with paths, and only where no operand follows, so `a.parent+ 1` still adds. A member access follows a path directly, as in `a.parent+.length`, except where `.length` reads an implicit receiver; an index or a call needs parentheses, as in `(a.parent+)[0]`. See the authoritative [transitive property paths](../nucleoid.spec.md#transitive-property-paths) section.

### Multi-property transitive paths

```
class Room
attic = Room()
den = Room()
hall = Room(doors=[den], stairs=attic)
den.doors = [hall]
rooms = hall.(doors, stairs)+
assert: rooms, [den, attic, hall]
roof = Room()
attic.stairs = roof
rooms.length
```

- This is the complete `Nucleoid follows doors and stairs around a ring of rooms back to its start with a multi-property path` program in `tests/reference.md`, without its title and expected-return metadata; it returns `4`.
- [NUC 226](nuc-0226.md) adds the transitive paths over several properties `OBJECT.(NAME, NAME, ...)+` and `OBJECT.(NAME, NAME, ...)*`, SPARQL's alternative paths `(:doors|:stairs)+` and `(:doors|:stairs)*`. `hall.(doors, stairs)+` lists every value that following `doors` or `stairs` one or more times from `hall` reaches, nearest first and each value once, and `hall.(doors, stairs)*` lists `hall` first and then the same values without repeating it.
- The walk is [NUC 179](nuc-0179.md)'s, with each step reading every named property of each value in the order written: from `hall`, its `doors` lead to `den` and its `stairs` to `attic`, and `den`'s doors lead back to `hall`, which is listed last. A list-valued property fans out to its items, `null` and undefined end their branch, and a value already reached is not followed again, so the walk ends on cycles.
- A path over several properties is live: it records every link it reads, so `rooms` reaches `roof` once the attic's stairs lead there, although the attic has no doors.
- The names are identifiers separated by commas, with an optional final comma, and `+` or `*` stands directly after the closing parenthesis. A single name in parentheses is the single-property path: `a.(next)+` is `a.next+`. Only inputs that the accepted parser rejects are read with these paths, and a group without `+` or `*`, such as `a.(doors, stairs)`, keeps its error. A member access follows the suffix as it follows a single-property path. See the authoritative [multi-property transitive paths](../nucleoid.spec.md#multi-property-transitive-paths) section.

### Implicit receiver properties

```
class Order(price, qty):
    this.price = price
    this.qty = qty
$Order.total = .price * .qty
order = Order(4, 5)
order.label = `${.qty} for ${.total}`
assert([order.total, order.label], [20, "5 for 20"])
order.qty = 6
order.price = 5
order.label
```

- This is the complete `Nucleoid reads properties of the assigned object with a leading dot` program in `tests/reference.md`, without its title and expected-return metadata; it returns `"6 for 30"`.
- [NUC 102](nuc-0102.md) reads a `.` that begins an operand, directly followed by a name, in the value of an assignment to a property path as that property of the path's object, the receiver. `$Order.total = .price * .qty` is `$Order.total = $Order.price * $Order.qty`, `order.customer.label = .first` reads `order.customer.first`, and `this.area = .w * .h` reads `this.w` and `this.h`.
- The forms are `=`, `:=`, `??:=`, `&&:=` and every compound assignment. The target is a plain path whose last link is a property, rooted in a name, `$Class`, `every Class`, `all Class` or `any Class`, `this` or `self`; a variable, a destructuring pattern or a computed target such as `xs[0].p` has no receiver.
- The read continues as member access does, so `.a.b`, `.a[0]`, `.a()` and `.a@first` work, in every operand of the value: operators, `?:` and Python-style conditionals with their conditions, lists, objects, subscripts, lambda and function bodies and template interpolations. The innermost assignment decides, so in `o.p = (q.r = .a)` the dot reads `q.a`.
- The parser builds the written-out member path, so evaluation, dependencies, `why`, `affects`, graph keys, rendering and rollback are those of that path, and `why` reports `$Order.total = $Order.price*$Order.qty`.
- These keep their accepted readings and errors: a call argument that starts with `.`, which is a selector or its error, apart from a [generator argument](#generator-arguments), as in `$Order.fee = sum(.rate * line.price for line in Line)`; `is` assignments; a statement or target that starts with `.`, apart from the [implicit targets](#implicit-targets-in-class-level-conditionals) of class-level conditionals; a dot after a name, such as `x .a`; the values of variables and destructuring declarations; and every position without a property target.
- Because `is` is a name and `not` a keyword, `o.p = (1 is .a)` keeps its error while `o.p = (1 is not .a)` reads `o.a`, as `(1 is not o.a)`. Without grouping, `o.p = 1 is not .a` is the three statements `o.p = 1`, `is` and `not .a`, and keeps its error.
- Receivers are read only in a final parse that runs after every accepted parse has failed, so every input the accepted grammar reads keeps its reading. See the authoritative [implicit receiver properties](../nucleoid.spec.md#implicit-receiver-properties) section.

### Implicit receivers in method bodies

```
class Rect(this.w, this.h):
    def area() => .w * .h
    def label():
        return `${.w}x${.h}`
r = Rect(2, 3)
a = r.area()
assert([a, r.label()], [6, "2x3"])
r.w = 5
[a, r.label()]
# return: [15, "5x3"]
```

- [NUC 113](nuc-0113.md) reads a `.` that begins an operand, directly followed by a name, in the code of a class body as that property of the instance, `this`: `def area() => .w * .h` is `def area() => this.w * this.h`. `tests/method_receivers.rs` runs this program, which returns `[15, "5x3"]`.
- The code is that of the methods a class declares with `def` or `function` in every parameter form, `self` parameters included, its `def init` and `def __init__` constructors and the statements of its own body, in subclasses too, with expression and indented bodies, every statement in them and template interpolations.
- A property assignment keeps its own receiver, so in a method `other.p = .q` reads `other.q`, while the values of variables, label arguments and destructuring declarations read `this`. Computed, indexed and versioned targets give no receiver.
- `this` is not defined in the lambdas, arrows, `function` expressions, operator sections, nested declarations and comprehension elements and conditions of a method, so their dots keep their errors; a comprehension's source and a quantifier's condition read the instance.
- These keep their accepted readings and errors: a call argument that starts with `.`, which is a selector or its error; `is` values; a statement or target that starts with `.`, since a class body gives no class to [implicit targets](#implicit-targets-in-class-level-conditionals); a dot after a name; and every dot outside a class body, such as `def f() => .a`, object functions and class-level rules.
- A read builds the written-out `this.NAME`, so values, dependencies, live updates, `why`, `affects`, rendering, rollback and errors are those of that spelling, and only inputs that were syntax errors at the accepted revision change. See the authoritative [implicit receivers in method bodies](../nucleoid.spec.md#implicit-receivers-in-method-bodies) section.

---

## 6. Class-Level Rules

- `$Name.property = ...` states a rule for every instance of the type.
- Rules apply to instances created before and after them.
- Rules may chain, read variables, and read through references into other types.

```
class Human(name: str):
    this.name = name

$Human.mortal = true
```

- Every `Human` has `mortal` `true`.
- [NUC 98](nuc-0098.md) spells `$Name` as `every Name` wherever an operand
  begins outside an if statement, so `every Human.mortal = true` and
  `every Order.big = every Order.total > 10` are class-level rules. Names
  stay exact: `every human` is `$human`. `every Name in` begins a
  [quantifier](#quantifiers) instead, and `every is ...` and `every Name:`
  outside a header keep their accepted readings, as does `every` at the top
  level of a template interpolation.
- Inside an if statement, in its condition and in the bodies of its `if`,
  `elif` and `else` clauses with everything nested in them, `every Name`
  raises `SyntaxError("Use all instead of every inside if")` at its `every`
  before the program runs (NUC 98 revision 2). Write `any Name` in the
  condition and `all Name` in the body, as below. The quantifier
  `every v in xs: v > 0` and the other readings of `every` stay valid there.
- The statement `$Human is mortal`, or `every Human is mortal` outside an if
  statement, states `$Human.mortal = true` and renders as it. It needs
  exactly one name after `is`, followed by the end of the line, a `;`, the
  end of a block or of the input, `else` or `catch`. `$Order is 5`,
  `$Human is "mortal"`, `$Human is not mortal` and `$Human is mortal x = 1`
  keep their accepted readings as juxtaposed statements, and
  `$Human.kind is mortal` still stores the word `"mortal"`.

```
class Human(name: str):
    this.name = name

every Human is mortal
```

- This states the same rule as the program above.
- [NUC 104](nuc-0104.md) spells `$Name` as `any Name` and `all Name`
  wherever `every Name` spells it and inside if statements too, so a
  condition about a class reads with `any` and the rule it guards with
  `all`. They are spellings of `$Name`, not quantifiers: each instance is
  tested on its own, so here only `b` turns red, and instances created or
  changed later follow the rules.

```
class Object(number):
    this.number = number

every Object.label is square

if any Object.number > 4:
    all Object.color is red

a = Object(3)
b = Object(7)
```

- `all Human is mortal` and `any Human is mortal` are the predicate sentence
  `$Human is mortal`. `any Name in` and `all Name in` still begin
  [quantifiers](#quantifiers), and `all is ...`, `all Name:` outside a
  header and the top level of a template interpolation keep their accepted
  readings, as for `every`; see the authoritative
  [any and all class references](../nucleoid.spec.md#any-and-all-class-references)
  section.

### Conditionals, order, and overriding

- `if`, `else if`, and `else` may be written over `$Name`; each instance is evaluated independently.
- Instances whose inputs are missing are left untouched.
- Rules on the same type apply in the order received; when several assign the same property, the last matching one wins.
- Assigning the property on one instance overrides the rule for that instance only.
- A rule on a subtype overrides the supertype's.
- Parent rule changes also apply to existing subtype instances, while subtype property rules retain precedence over inherited assignments.
- Rules validate references and dependency cycles before instances exist, including expressions nested inside collections, templates, and slices.

```
if $Grade.score > 89:
    $Grade.letter = "A"
else if $Grade.score > 79:
    $Grade.letter = "B"
else:
    $Grade.letter = "C"
```

### Implicit targets in class-level conditionals

```
class Tile
t = Tile(wall=true, size=2)
if $Tile.wall:
    .color is gray
    .layer is 2
    .label = "brick"
    .cost is .size * 3
    .blocks is yes
u = Tile(size=4)
assert: [t.color, t.layer, t.label, t.cost, t.blocks, u.color, u.layer], ["gray", 2, "brick", 6, "yes", undefined, undefined]
u.wall = true
[u.color, u.cost]
```

- This is the complete `Nucleoid writes the properties a class level conditional sets with a leading dot` program in `tests/reference.md`, without its title and expected-return metadata; it returns `["gray", 12]`.
- [NUC 188](nuc-0188.md) reads an assignment statement that begins with a dot directly followed by a name, in a suite of a class-level conditional, as a statement about the class that its condition reads: under `if $Tile.wall:`, `.color is gray` is `$Tile.color is gray` and `.cost is .size * 3` is `$Tile.cost is $Tile.size * 3`.
- The forms are `=`, `:=`, `??:=`, `&&:=`, every compound assignment and `is`, bare words and `is not` included, and the target continues as member access does. The value reads leading dots as the written-out target's value does, `is` values included, where a dot directly after `is` begins the value.
- The class is the first class reference that the condition reads, `$Name`, `any Name` or `all Name`. An `else` takes the class of its `if`; an `elif`, `else if` or direct alternative takes its own condition's class or keeps the one it continues; nested `if`s without a class reference and the suites of loops, `try` and `suppose` keep it. Function and class bodies stop it: an `if` in a function body has only its own condition's class, and an `if` in a class body's code has none.
- These keep their accepted errors: a dot-led statement in a suite without a class, a dot-led statement that is not an assignment, such as `.items.push(1)`, a dot-led target inside an expression or a destructuring, and dots in conditions. Written-out `is` targets keep their readings, so `$Obj.h is .h * 2` still runs as two statements.
- The parser builds the written-out statement, so values, dependencies, liveness, `why`, `affects`, rendering, rollback and errors are those of `$CLASS.NAME ...`, and only inputs that failed to parse at the accepted revision change. See the authoritative [implicit targets in class-level conditionals](../nucleoid.spec.md#implicit-targets-in-class-level-conditionals) section.

### Aggregation

- A rule may aggregate another type's list.

```
$Category.revenue = Product.filter(p => p.category == $Category).reduce((sum, p) => sum + p.price, 0)
```

- With [NUC 68](nuc-0068.md), `Product.filter(p => p.category == $Category).sum(p => p.price)`
  states the same total.

Full detail: [NUC 5](nuc-0005.md).

### Fixed per-instance state anchors

- Draft NUC 55 extends NUC53 histories to class self-anchors. In the isolated
  prototype, `$Counter.x = $Counter.x@first - step` uses each receiver's first
  recorded `x`, even when its current value changed before declaration.
  `@0` is identical to `@first`; numeric positions are also fixed anchors.
- Re-evaluation recomputes from that same entry, not from the last result.
  Missing fixed self-entries defer the assignment without writing a placeholder.
  A real recorded Null retains normal Null semantics.
- Conditional anchors observe their property slots through deletion/recreation;
  non-self numeric/newest/previous history readers remain live. Ordinary
  instance overrides and class order/subtype behavior are unchanged.
- Moving `@last`/`@previous` self-reads in an imperative conditional body keep
  their accepted effects and history order; guard reactivation can therefore
  change the result again. Unlike fixed anchors, missing moving entries retain
  ordinary deferred-Null assignment behavior. Direct moving self-rules still
  raise `TypeError("Circular Dependency")`, as do genuine graph cycles.
- `.value` keeps its explicit snapshot meaning. Version destinations remain
  read-only, and histories/rules/observers roll back together.
- The executable reference case is `Class state anchors preserve independent
  first recorded values`. The root contract is **Class-level state version
  anchors** in `nucleoid.spec.md`; the complete orientation example includes
  `this.orientation = orientation`.
- Four new self-contained `dataset\nucleoid.synth.35.jsonl` records illustrate
  the appended normative contract, bringing the synthesized corpus from 1,133 to
  1,137 records without changing historical records.

```
class Counter(seed):
    this.x = seed
step = 1
first = Counter(10)
$Counter.x = $Counter.x@first - step
second = Counter(30)
assert([first.x, second.x], [9, 29])
step = 2
assert([first.x, second.x], [8, 28])
assert([first.x@0, second.x@first], [10, 30])
```

- With [NUC 85](nuc-0085.md), a rule may also read another property of its
  own receiver at a fixed position, as in `$Point.x = $Point.y@first`. A class
  cycle whose every read is such a fixed anchor, or a fixed self-anchor,
  settles and is not a circular dependency; one live or moving read on the
  cycle still raises `TypeError("Circular Dependency")`.
- Fixed anchors stay tracked: deleting the slot they read makes them read
  null, and recreating it makes them follow its new first entry. Only reads
  written directly on `$Class` count; helpers, `this` and other objects keep
  their existing checks. A missing entry of another property reads null.
- The executable reference case is `Class state anchors exchange properties
  through fixed cross anchors`. The root contract is **Fixed cross-property
  class anchors** in `nucleoid.spec.md`.

```
class Point(x, y):
    this.x = x
    this.y = y
$Point.x = $Point.y@first
$Point.y = $Point.x@first
p = Point(1, 5)
assert([p.x, p.y], [5, 1])
```

---

## 7. Blocks and Scope

- A block is written with braces and introduces a scope.
- A name first assigned inside a block is local to it and does not survive it.
- Dependencies carried through a local do survive.
- Blocks nest; an inner block sees enclosing locals.
- A local shadows an outer name; lookup takes the lowest enclosing binding.

```
h = 1

{
    value = h * 2
    j = value * 2
}
```

- `j` is `4`; after `h = 2`, `j` is `8`.

### Instances, guards, and return

- Instances may be created in a block and assigned outward.
- A local may hold an instance from the state; properties assigned through it are recorded on that instance.
- `return` yields a value; the first `return` reached wins.
- A block may return a local, a property of a local, or an inline object or list.

```
{
    device = Device.find(d => d.code == "A0")
    if not device:
        throw "INVALID_DEVICE"
    return device
}
```

Full detail: [NUC 6](nuc-0006.md).

---

## 8. Control Flow

### Conditionals

- A conditional is a standing rule, re-evaluated when its condition or its branches change.
- To do something once each time a condition turns true, use an
  [event rule](#event-rules), `when CONDITION: SUITE`, instead.
- To choose a value inside an expression instead of running a branch, use a
  [conditional expression](#conditional-expressions). An `if` rule replaces an
  earlier one with the same condition, but
  [none that only looks alike](#look-alike-if-rules); conditional expressions
  belong to the declarations that contain them.
- A false condition leaves the target untouched rather than clearing it.
- Re-declaring a conditional replaces it.
- Conditionals apply in the order received; when several match, the last one holds.
- Re-evaluating one conditional does not move it after the others.
- A conditional can run again when an input changes later in the same cascade. An unchanged write does not restart feedback.
- [NUC 274](nuc-0274.md) lets `then` stand for the colon of an `if`,
  `else if` or `elif` header before every body, and `else` needs no colon
  after such a branch: `if x > 3 then y = 1 else y = 2`. See
  [If-then-else statements and expressions](#if-then-else-statements-and-expressions).
- Accepted [NUC 34](nuc-0034.md) makes the colon after a final `else` optional
  only before a genuine indented suite. The unchanged `else:` spelling is
  equivalent; final `else`/`elif` remains unconditional.
- The [conditional-suite contract](../nucleoid.spec.md#colon-free-indented-conditional-suites)
  also allows the colon to be omitted after an initial `if condition`, explicit
  `else if condition`/`elif if condition`, or an accepted direct alternative.
  Only a genuine indented body qualifies; every colon-bearing spelling remains
  supported. [NUC 49](nuc-0049.md) describes this source-only addition.
- Require immediate newline/indent after `else` and a real indent after only
  normal newline/semicolon layout. Blank/comment lines create no indent;
  same-line statements, semicolons and braces cannot qualify for omission.
- Reuse the whole existing body and nested/dangling-else association. Inline,
  semicolon-separated and braced alternatives retain their required colon,
  except after a `then` branch.
  Unrelated headers, canonical rendering, live rules, scopes, returns, throws,
  rollback and limits remain unchanged.

```
if toy1.color == "RED":
    toy1.shape = "CIRCLE"
```

- `null` until `toy1.color` is `"RED"`.

The executable reference's `Nucleoid preserves live property relationships in
indented else suites` counterpart covers both branches and later input changes:

```
class Signal
signal = Signal()
signal.enabled = false
base = 4
if signal.enabled:
    signal.output = base
else
    signal.output = -base
assert(signal.output, -4)
base = 6
assert(signal.output, -6)
signal.enabled = true
assert(signal.output, 6)
base = 8
assert(signal.output, 8)
```

- `if false: pass\nelse` raises
  `SyntaxError("Expected ':' but found end of input")` at line 2, column 5.
  A final newline, comments-only body or unindented `pass` instead raises
  `SyntaxError("Expected ':' but found end of line")` at line 2, column 1.
- `if false: pass\nelse;\n    pass` raises
  `SyntaxError("Expected ':' but found ';'")` at line 2, column 5.
  Same-line `else pass` and `else { pass }` retain their missing-colon errors.
- The authoritative [colon-free indented else suites](../nucleoid.spec.md#colon-free-indented-else-suites)
  section records layout, exact inherited diagnostics and executable traces.
- The CLI buffers initial colon-bearing and lexical colon-free `if` headers,
  including lexical comments and balanced condition delimiters. Explicit and
  direct alternatives autoindent only in that same submission; blank-line
  commit/EOF still uses the real parser and exposes missing-body or other errors.
- [NUC 43](nuc-0043.md) also permits `else condition:` or
  `elif condition:` in an existing chain, only with a complete balanced
  condition header and a genuine indented suite. Both lower exactly to
  the nested conditional of `else if condition:`.
- `elif` is still the lexical alias for `else`. Explicit `elif if` works
  just like `else if`; unconditional `elif:` and colon-free indented final
  `elif` keep their accepted behavior. No new keyword or standalone
  alternative statement is introduced.
- Direct conditions cannot use inline/braced bodies, `:;` or header separators;
  `elif condition then` takes every body.
  The colon is optional only at genuine indentation. A non-consuming balanced
  token scan ignores nested colons and checks the existing real-indent predicate.
  Failed qualification
  leaves the final-else parser and original-source diagnostics untouched;
  qualified conditions and bodies report ordinary parsing errors.
- The document/JSONL exporter retains complete `else` and `elif` keywords
  with their top-level chain for spaced, tabbed and lexer-supported compact
  headers, including balanced multiline conditions and comments. Identifier
  prefixes such as `elsewhere`, `else1` and `elif_name` remain independent
  statements. The parser alone validates the grammar; canonical AST rendering
  remains unchanged. Generated specification coverage includes a direct
  top-level `else` class rule.
- First-match order, short-circuit reads, reactive dependency replacement,
  per-instance rules, scopes, returns, frozen functions and rollback remain
  unchanged. Inherited queued-method receiver failures are not repaired.
  The five new specification entries and
  `Nucleoid routes records through direct alternatives` in the executable
  reference cover the [normative contract](../nucleoid.spec.md#direct-conditional-alternatives).

### Truthiness

- A condition need not be a comparison; a bare value is tested for presence.
- `null`, an undefined property, and `0` are false; a non-empty value is true.
- An instance is true, so a query result can be tested directly.
- `not` inverts the test.
- Conditional expressions use the same test; see
  [Conditional expressions](#conditional-expressions).
- `??` tests whether a value is null rather than whether it is true, so `0`
  and `""` are kept; see [Nullish coalescing](#nullish-coalescing).
- `all` and `any` quantifiers test each member's condition the same way; see
  [Quantifiers](#quantifiers).
- An [event rule](#event-rules) tests its condition the same way.
- A `while` loop tests its condition the same way before every iteration; see
  [while](#while). A repeat-until loop tests its condition the same way after
  every iteration; see [repeat until](#repeat-until).

```
if $Device.profile:
    $Device.active = true
```

- Only devices that have a profile become active.

### Event rules

- [NUC 289](nuc-0289.md) adds `when CONDITION: SUITE`. An event rule carries out
  its suite once each time its condition turns true, and not again while the
  condition goes on holding:

```
class Loan
reminders = []
when $Loan.left < 0: $Loan.left += 7; reminders.push($Loan.id)
novel = Loan(left=0)
atlas = Loan(left=-10)
for loan in Loan: loan.left -= 7
[reminders, novel.left]
```

- This is the complete `Nucleoid sends one reminder each time a loan runs late`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `[["atlas","novel"],0]`. A loan with less than 0 days
  left gets a reminder and seven more days. `novel` is in time when it is
  created. `atlas` is ten days late, so it gets its reminder at that moment. It
  then has -3 days left and still is late.
- After the week that the loop takes off, `novel` is late too and gets a
  reminder. `atlas` has been late all along and gets no second one.
- Choose the statement by what you want to say:

| What you want to say | Write |
| --- | --- |
| This fact always follows from others. | `total = price * qty` |
| This always holds while a condition holds. | `if temp > 30: fan = "on" else: fan = "off"` |
| This happens each time a condition turns true. | `when temp > 30: alerts += 1` |
| Set this fact now, once. | `total := 5` |
| Change these facts now, all at once. | `together:` with an indented suite |

- A rule that mentions `$Class` stands for every instance, present and future,
  and each instance starts it on its own. `when all Order.paid: ...` is another
  spelling of `when $Order.paid: ...`, while `when all o in Order: o.paid: ...`
  waits until all orders are paid. That is also true while there are no orders,
  so a rule that is stated before them needs `Order.length > 0 and` in front.
- A condition that holds already when the rule is stated, or when an instance is
  created, turns true at that moment.
- Event rules act when the laws have followed a change, so a condition never
  sees a fact that a law is about to correct. When several conditions have
  turned true, the rule that was stated first goes first. Its suite can start
  other event rules, and it can keep a later one from acting by making its
  condition false.
- They act after each statement, also in a loop, a function or a method. A
  function that changes two facts one after the other shows them the state in
  between:

```
pump = false
valve = false
alarms = 0
when pump and not valve: alarms += 1
def start():
    pump = true
    valve = true
start()
alarms
```

- This returns `1`, because the pump runs for a moment while the valve is shut.
  With the two assignments in a `together:` suite it returns `0`; see
  [Simultaneous updates](#simultaneous-updates). A standing `if` that changes
  both facts in its branch is one change too.
- An expression belongs to its statement, so `[Door(locked=true).open]` reads
  the new door before its event rules have acted. Create it in a statement of
  its own to read what they did.
- The suite is an action. `=`, `+=` and `:=` store values there and state no
  law, an `if` is carried out once, and nothing that the suite reads or writes
  starts it again. When it makes its own condition false, as above for `novel`,
  the rule is ready for the next time. The laws follow each of its statements,
  so it reads derived facts that are up to date.
- When the condition also reads a fact that all instances share, settle the
  instance in the suite as well. Under
  `when $Order.wanted and stock > 0: stock -= 1`, the order that takes the last
  item makes its own condition false, and the next delivery starts its rule
  again. With `$Order.wanted = false` in the suite each order is served once.
- An error in the suite refuses the change that started it, and a `try` around
  that change catches it.
- A rule with the same condition replaces the suite, and `when CONDITION: pass`
  retires a rule.
- An event rule stands only at the top level of a program and needs its colon.
  Everywhere else `when` is an ordinary name, and every accepted line keeps its
  reading.
- Rules that keep starting each other raise
  `TypeError("Propagation did not settle")`.
- The authoritative contract is the
  [event rules](../nucleoid.spec.md#event-rules) section.

### Look-alike if rules

- An `if` rule stands for its condition and its class. Stated again with the
  same condition, it replaces the earlier rule. With any other condition it is
  another rule, also when both look alike in the graph, which shows every arrow
  function as `function()` ([NUC 295](nuc-0295.md)):

```
class Tank
if Tank.some(t -> t.level > 90): throw "too full"
if Tank.some(t -> t.level < 10): throw "too empty"
north = Tank(level=50)
said = []
try: north.level = 95
catch limit: said.push(limit)
if Tank.some(t -> t.level > 90): pass
north.level = 95
try: north.level = 5
catch limit: said.push(limit)
[north.level, said]
```

- This is the complete `Nucleoid lifts one of two limits that look alike`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `[95,["too full","too empty"]]`. The upper limit is
  stated again with `pass` as its branch, which lifts it. The lower limit goes
  on holding.
- `pass` is enough there, because the limit is a rule of the model as a whole.
  It is enough as well for a rule whose condition names its class, such as
  `if $Tank.level > 90: $Tank.valve = 1`. Where only the branch names the class,
  as in `if on: $Tank.valve = 1`, the rule `if on: pass` names no class, so the
  class keeps its own. `if on: $Tank.valve` lifts it, because its branch names
  the class and changes nothing.
- The same condition is the same expression. `a - (b - c) > 0` and
  `a - b - c > 0` are two conditions, and so are `xs.some(x -> x > 5)` and
  `xs.some(x -> x > 6)`. To change a limit inside a condition, lift the old one
  as above and state the new one.
- A rule for a class and one for its subclass are two rules, also with the same
  condition. An instance of the subclass follows both. Define the classes first:
  a rule that is stated before its class belongs to the model as a whole, where
  a later one with the same condition replaces it.
- In the graph, in `affects` and in error traces, a further rule that looks the
  same has a number, as in `if(Tank.some(function()))#2`. The authoritative
  contract is the [look-alike if rules](../nucleoid.spec.md#look-alike-if-rules)
  section.

### for ... of / in

- `for <name> of <source>` and `for <name> in <source>` iterate a class
  population, a list of registered typed instances, or a String's Unicode
  scalars under the [NUC 51 candidate](nuc-0051.md).
- The body runs once, over the values present at the time; it does not re-run later.
- Nested conditions and blocks are part of that one-shot body, not independent standing rules.
- Primitive/null elements, unregistered objects, plain `Object()` instances and
  literal objects in lists are skipped; order and duplicates are retained.
- Loops may nest, producing the cross product.
- Explicit sources keep arbitrary expressions and inline/braced/indented suites.
- A range literal is not read at the top level of a source, so
  `for i in 0..<3:` stays a syntax error, and `for i in (0..<3):` iterates a
  list of numbers, whose primitive elements are skipped. Map a range, `(0..<3).map(i -> ...)`, use a
  comprehension or use `repeat` to run over integers
  ([Integer range literals](#integer-range-literals)).
- A String is evaluated once and fully snapshotted before the first body:
  each Unicode scalar becomes one String value, in source order. Empty
  Strings execute no bodies. No byte/UTF-16/grapheme splitting, normalization,
  trimming, coercion or automatic callable invocation is added.
- String bodies use the same temporary binding, imperative mode, enclosing
  `this`/`self`, early return and transactional rollback/recovery as other
  For bodies. Source mutation cannot extend a snapshot; no implicit return
  or standing loop declaration is introduced.
- String entries in Lists are still skipped, like all other primitive
  entries. Traversing `text.split("")` as a List is not direct String
  iteration. Accepted split/map expressions remain supported but their map
  results are not a For statement's normal `null` result.

```
for question of Question:
    Summary(question)
```

- Accepted [NUC 31](nuc-0031.md) specifies `for NAME:` with a genuine indented
  body as exactly `for it of NAME:` with that same body; `NAME` is one ordinary
  identifier source, not the iteration variable.
- The [NUC 127 draft](nuc-0127.md) permits that colon to be omitted before
  the same genuinely indented suite. The source is exactly one Rust
  `Identifier`; contextual spellings such as `while`, `enum`, `model`,
  `repeat` and `until` remain names and qualify with or without the colon.
- Require the immediate identifier and optional colon, an immediate newline or indent,
  then a real indent after only existing newline/semicolon layout. Do not skip
  header separators; a header-line `;` or `:;`, inline/braced/missing-indent shorthand and
  property/index/call/literal/class-reference/parenthesized shorthand sources
  are not added.
- Source lookup precedes binding local `it`, so `for it:` reads the outer
  source named `it`. Nested/global bindings and receivers are restored on
  completion, return and error.
- The snapshot, imperative body, return propagation, graph dependencies,
  transactions and rollback are those of the explicit form. The body is
  never re-run merely because an input or class population later changes.
- A named noniterable source, including `broken = null`, raises
  `TypeError("broken is not iterable")`; callable sources are not invoked.
- Nonqualifying `for values:` headers retain
  `SyntaxError("Expected 'of' in for statement")` at line 1, column 11;
  existing explicit-loop and body diagnostics remain unchanged.

```
for Task:
    it.done = true
```

- Named String sources keep the same scalar snapshot and local `it`.
  The colon-bearing form remains accepted with identical behavior.

```
text = "cab"
letters = []
for text
    letters.push(it)
assert(letters, ["c", "a", "b"])
assert(letters.join(""), text)
```

- Explicit `for item of SOURCE:`, `for item in SOURCE:` and two-name entry
  loops, with or without a [guard](#guarded-for-loops), retain their required
  colons and all accepted suite forms.

- [NUC 72](nuc-0072.md) adds two-name loops over an object's entries:
  `for key, value of source:` and `for key, value in source:`. A header is a
  two-name header exactly when `for` is followed by a name, a comma, a name and
  `of` or `in`; the source is any expression and the body any suite the
  explicit loop accepts.
- The source is evaluated once and must be an object; every other value raises
  `TypeError("<source> is not an object")`, and an undefined name keeps
  `ReferenceError("<name> is not defined")`.
- The loop visits the object's own entries in insertion order: literal keys as
  written, later properties when first assigned, deletions removed and
  re-added properties last. An instance lists `id` first, then its stored
  fields. `null` values are visited; undefined literal slots are not entries.
- Keys and values are snapshotted before the first body. Added entries are not
  visited, deleted ones still are, and the value binding keeps its snapshotted
  value while `source[key]` reads the current one.
- Each iteration binds the key, a string, and the value in its own scope and
  runs the body imperatively. Returns, rollback, receivers and nesting are
  those of the explicit loop. The snapshot records no dependency of its own,
  so a loop in a standing branch or block does not rerun when an entry changes.
- Rollback restores entry order: after a failed `try`, a failed statement or a
  `suppose` block, every object lists its entries exactly as before.
- Graph keys render `for key,value of source`; single-name loops, including
  `TypeError("<name> is not iterable")` for objects and the
  `Expected 'of' in for statement` diagnostics, are unchanged.

```
stock = {rice: 4, beans: 0, oil: 2}
low = []
for item, count of stock:
    if count < 2: low.push(item)
```

Normative detail: [implicit iterator indented loops](../nucleoid.spec.md#implicit-iterator-indented-loops),
[string iteration](../nucleoid.spec.md#string-iteration) and
[object entry loops with ordered rollback](../nucleoid.spec.md#object-entry-loops-with-ordered-rollback),
alongside the unchanged explicit-loop entries in the root specification.

### Guarded for loops

```
class Order
Order(total=4, paid=true)
jam = Order(total=6)
unpaid = Order.count(order -> !order.paid)
takings = 0
def collect(): for order in Order if order.paid: takings += order.total; order.total = 0
collect()
assert: [takings, unpaid], [4, 1]
jam.paid = true
assert: [takings, unpaid], [4, 0]
collect()
takings
```

- This is the complete `Nucleoid runs a guarded loop over the instances that meet its guard`
  program in `tests/reference.md`, without title or expected-return metadata;
  its expected return is `10`.
- An explicit `for` header may end with a guard, `if CONDITION`, before its
  colon ([NUC 174](nuc-0174.md)), as the `for` clause of a
  [list comprehension](#list-comprehensions) may: `for NAME in SOURCE if CONDITION:`,
  `for NAME of SOURCE if CONDITION:` and the two-name entry loops
  `for KEY, VALUE in SOURCE if CONDITION:` and `for KEY, VALUE of SOURCE if CONDITION:`.
  The suite is any suite the unguarded header takes.
- The loop is exactly its nested spelling, `for order in Order: if order.paid: ...`:
  the guard is tested once for each item, after the loop variable is bound
  and after the bodies of the earlier items have run, and the body runs only
  when it holds. So the first `collect()` takes only the paid order's
  total, and, as for every `for` loop, the loop runs once each time it is
  reached: once the other order is paid, `unpaid` follows it to `0` while
  `takings` stays `4` until `collect()` runs again and takes the new total.
- The source is read as before, so `for item in xs if c else ys:` still loops
  over the conditional `xs if c else ys`, and the guard is read as the
  condition of an `if`. A guarded loop takes no `else`, the implicit
  `for NAME:` form takes no guard, and a second `if` after the guard keeps
  its accepted error. See the [guarded loop contract](../nucleoid.spec.md#guarded-for-loops).

### while

- `while <condition>:` repeats its body while the condition holds, under
  [NUC 63](nuc-0063.md). The body is an indented block, or statements on the
  same line separated by `;`.
- The condition is tested before every iteration with the truthiness of
  `if`, so a condition that is false at the start runs no iteration.
- Each iteration's assignments, and the propagation they cause, are visible
  to the rest of the body and to the next test.
- The loop runs once, imperatively, like `for`: nested conditions and blocks
  are part of that one-shot body, nothing is filed in the graph, and the loop
  does not run again when its inputs change later.
- The body runs in the enclosing scope, like an `if` branch, with no scope
  frame per iteration. That is where it differs from a `for` body, whose
  frame per iteration shadows a name that the enclosing function or loop body
  already assigned. Parameters, enclosing loop variables, `this`/`self` and
  `return` behave as in `for` bodies.
- Each run of a loop stops after at most 100,000 iterations: a condition that
  still holds then raises `TypeError("Loop did not terminate")` and the
  transaction rolls back. Each run of a nested loop has its own budget, so
  every run terminates, but nested loops multiply and the bound is not a cap
  on total work.
- `while` is not reserved. `while NAME: TYPE`, `while assert: ...`, a
  condition whose last token is a bare `lambda`, and colon-free or braced
  headers keep their accepted readings as separate statements. A condition
  that is the name `suppose`, or an assignment whose value is that name, as
  in `while suppose: ...`, keeps its accepted reading too: `while` followed
  by a `suppose` block.

```
savings = Account(100)
years = 0
while savings.balance < 150:
    savings.balance = savings.balance * 1.1
    years = years + 1
```

- `years` is `5`; changing `savings.balance` later does not run the loop again.

Normative detail: [while loops](../nucleoid.spec.md#while-loops).

### repeat

```
class Account(balance):
    this.balance = balance
savings = Account(100)
years = 3
repeat years:
    savings.balance = savings.balance * 1.5
assert(savings.balance, 337.5)
years = 10
savings.balance
```

- This is the complete
  `Nucleoid repeats statements a counted number of times` program in
  `tests/reference.md`, without its title and expected-return metadata; it
  returns `337.5`, and setting `years` later does not run the loop again.
- `repeat <count>:` runs its body `count` times, under
  [NUC 115](nuc-0115.md). The body is an indented block, or statements on
  the same line separated by `;`.
- The count is evaluated once, before the first iteration. It converts to a
  number and then as the count of the string method `repeat` does: NaN and
  negative numbers give 0 and fractions truncate, so `2.9` runs the body
  twice, `"3"` three times, and `0`, `-1` and `null` not at all. What the body
  changes never changes the count.
- The body runs as a `while` body does: once per iteration, imperatively, in
  the enclosing scope, with no scope frame and no loop variable. A local that
  the enclosing function or loop body assigned accumulates, where a `for`
  loop over a string of the count's length would leave it unchanged.
  `return` leaves the enclosing function, as from a `while` body.
- The loop runs once, like `while`: nothing is filed in the graph, and the
  loop does not run again when its count or its inputs change later.
- Each run of a loop runs its body at most 100,000 times. A count that
  converts to more than 100,000 raises
  `TypeError("Repeat count is too large")` before the first iteration, and
  the transaction rolls back.
- `repeat` is not reserved. `repeat NAME: TYPE`, `repeat assert: ...`, a
  count whose last token is a bare `lambda`, a `suppose` count, and colon-free
  or braced headers keep their accepted readings as separate statements, and
  names, calls and properties named `repeat` and the string method
  `"ab".repeat(2)` keep working.
- A range literal is not read at the top level of the count, so
  `repeat 0..<3:` stays a syntax error rather than converting a list to a
  count ([Integer range literals](#integer-range-literals)).

Normative detail: [count-controlled repeat loops](../nucleoid.spec.md#count-controlled-repeat-loops).

### repeat until

```
days = [1, 2, 4, 5]
today = 2
open = days.includes(today)
repeat: today += 1
until open
assert([today, open], [4, true])
days.push(3)
today
```

- This is the complete
  `Nucleoid repeats statements until a condition holds` program in
  `tests/reference.md`, without its title and expected-return metadata; it
  returns `4`. Day 2 is already an opening day, yet the loop moves on to the
  next one, day 4, and opening on day 3 later does not run the loop again.
- `repeat:` followed by a body and then `until <condition>` on its own line
  after the body, at the indentation of `repeat`, runs the body until the
  condition holds, under [NUC 126](nuc-0126.md). The body is an indented
  block, or statements on the same line separated by `;`. Only blank and
  comment lines may stand between the body and `until`.
- The condition is tested after every iteration with the truthiness of `if`,
  so the body always runs at least once, also when the condition already
  holds, where a `while` loop would run no iteration.
- The body runs as a `while` body does: once per iteration, imperatively, in
  the enclosing scope, with no scope frame and no loop variable. `return`
  leaves the enclosing function, as from a `while` body, without testing the
  condition.
- The loop runs once, like `while`: nothing is filed in the graph, and the
  loop does not run again when its inputs change later.
- Each run of a loop runs its body at most 100,000 times: a condition that is
  still falsy then raises `TypeError("Loop did not terminate")` and the
  transaction rolls back.
- `repeat` and `until` are not reserved. `repeat: NAME` before a line end or
  `;` stays the typed declaration, so a same-line body cannot start with one
  bare name, and `repeat COUNT:` loops, the string method `"ab".repeat(2)`,
  and names, calls and properties named `repeat` or `until` keep working, as
  does `until X` outside a loop. A `repeat:` body that no `until` line follows
  raises `SyntaxError("Expected 'until' after 'repeat'")`.

Normative detail: [exit-controlled repeat-until loops](../nucleoid.spec.md#exit-controlled-repeat-until-loops).

### repeat as

```
class Step
repeat 3 as k: Step(n=k, prev=Step.at(-1))
assert: Step.at(-1).prev.prev.n, 0
k
```

- This is the complete
  `Nucleoid builds linked steps with an indexed repeat loop and keeps the last index`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `2`. Each step records the number of its pass and
  links to the step made before it, and `k` keeps the last number after the
  loop.
- `repeat <count> as <name>:` runs its body `count` times, as
  `repeat <count>:` does, under [NUC 195](nuc-0195.md), and before each pass
  assigns `name` the number of that pass, `0` on the first and `count - 1`
  on the last, exactly as the assignment `name = k` at the start of the body
  would. The body is an indented block, or statements on the same line
  separated by `;`.
- The count is read, converted and bounded once, before the first pass, as
  for `repeat <count>:`. The numbers come from the loop, not from the name,
  so a body that assigns the name changes it only until the next pass
  begins. A loop that runs no pass leaves the name as it was.
- The body runs as a `while` body does: imperatively, in the enclosing scope,
  with no scope frame, so a local of the enclosing function accumulates
  across passes. `return` leaves the enclosing function.
- `repeat` and `as` are not reserved, and every program that parsed before
  keeps its reading. `repeat <count> as NAME: TYPE` and the names `suppose`,
  `lambda`, `assert` and `repeat` after `as` keep their accepted readings as
  separate statements, and a range literal is still not read at the top level
  of the count.

Normative detail: [indexed repeat loops](../nucleoid.spec.md#indexed-repeat-loops).

---

## 9. Functions

- `def` defines a function in the state; a function with no `return` yields `null`.
- `def name(params) => expression` is exactly a named block containing `return expression`; methods and parameter annotations use the same form.
- [NUC 57](nuc-0057.md) accepts `->` in place of `=>` in every named and anonymous arrow, and Python-style `lambda` expressions; see [Thin arrows and Python-style lambdas](#thin-arrows-and-python-style-lambdas).
- [NUC 89](nuc-0089.md) accepts `function name(params) { body }` as an optional spelling of `def name(params):` with the same statements; see [Named function declarations](#named-function-declarations).
- Accepted [NUC 32](nuc-0032.md) optionally places that expression in a genuinely indented body after `=>`; it preserves the same sole-return block and every accepted parameter spelling.
- [NUC 18](nuc-0018.md) specifies `def name amount => expression` as exactly `def name(amount) => expression` for one untyped ordinary identifier parameter, including methods and `init`.
- [NUC 19](nuc-0019.md) specifies `def name amount:` followed by an indented suite as exactly `def name(amount):` with that same suite.
- [NUC 20](nuc-0020.md) specifies `def name amount: int => expression` as exactly `def name(amount: int) => expression` for one ordinary identifier parameter and one existing ordinary-identifier annotation, including methods and `init`.
- [NUC 24](nuc-0024.md) describes `def name amount: int:` followed by a real indented suite as exactly `def name(amount: int):` with that same suite, including methods and `init`.
- [Accepted NUC 27](nuc-0027.md) adds optional `def name left, right => expression`, exactly equivalent to `def name(left, right) => expression`, including methods and `init`.
- [NUC 28](nuc-0028.md) adds optional `def name left, right:` with a real indented body, exactly equivalent to `def name(left, right):` with that same body, including methods and `init`.
- [NUC 29](nuc-0029.md) adds optional typed/mixed multiple-parameter named arrows, for example `def name left: int, right: int => expression`, exactly equivalent to `def name(left: int, right: int) => expression`, including methods and `init`.
- [NUC 30](nuc-0030.md) separately adds optional typed/mixed multiple-parameter indented blocks, for example `def name left: int, right:` with exactly the body of `def name(left: int, right):`, including methods and `init`.
- The legacy comma-bearing multiple-parameter arrow guard requires the complete immediate sequence `Identifier (Colon Identifier)? (Comma Identifier (Colon Identifier)?)+ Arrow` on the same logical header line. At least one annotation identifies NUC29's new typed/mixed forms; entirely untyped comma lists remain NUC27 behavior. The linear non-consuming guard allocates nothing and skips no separators, indentation or comment-induced logical breaks.
- [NUC 37](nuc-0037.md) adds an additional, optional untyped bare-arrow guard: after unchanged `Def Identifier`, the entire prefix must be `Identifier Identifier Identifier* Arrow`. Require at least two ordinary names with no annotations or commas, consuming nothing, allocating no parameter names and skipping no logical layout. This does not replace or relax NUC27's comma grammar or any typed/mixed/block guard.
- The multiple-parameter block guard shares the complete-list scan: NUC28's untyped lists and NUC30's separate typed/mixed lists may end in the suite `Colon`. Its complete immediate grammar is `Identifier (Colon Identifier)? (Comma Identifier (Colon Identifier)?)+ Colon`. Require immediate `Newline` or `Indent` and then a real `Indent` after only normal newline/semicolon layout; `:;` never qualifies. The final colon and all layout/body tokens are left for the existing suite parser.
- A final untyped parameter's following colon belongs to the suite, not the parameter's annotation parser. A final typed parameter has a separate annotation colon/name and suite colon. Failed complete lookahead consumes nothing; existing malformed parenthesized annotations keep their diagnostics.
- The single-parameter typed-arrow guard requires immediate `Identifier`, `Colon`, `Identifier`, `Arrow` tokens after the required definition name. The parameter name and `type_name: Some(annotation)` metadata are unchanged; the annotation is not a resolved variable or a new runtime type constraint.
- The typed-block guard requires immediate `Identifier`, `Colon`, `Identifier`, `Colon` tokens. The next token is `Newline` or `Indent`, and the first other token after only newline/semicolon layout is `Indent`; the guard consumes nothing before the existing parameter and suite parsers.
- For the single-parameter untyped forms, a bare identifier must be immediately followed by `=>`, or by `:` whose body starts with a logical newline/indent and supplies a real `Indent` after normal newline/semicolon layout. The colon guard only looks ahead; the existing suite parser consumes the body.
- No logical newline, semicolon or comment-induced logical break is skipped within a bare header. Blank/comment lines before an indented body retain the existing layout rules.
- All parenthesized definitions remain available, including `def add(left, right) => left + right`, `def add(left: int, right: int) => left + right` and typed/untyped `def add(left, right):` alternatives with the same indented body. Nullary, multiline-parameter, inline and brace-suite definitions keep their parentheses, as do calls; typed single/multiple-parameter indented blocks have the optional spellings below.
- Bare inline/braced or missing-indent blocks, trailing bare commas, bare defaults, bare destructured or variadic parameters, dotted/union/generic/nullable/keyword/dollar/literal annotations, anonymous colon blocks, return annotations and call-parenthesis omissions are not added. Parenthesized scalar defaults, final rest parameters and destructured list parameters are specified separately below.
- NUC18/20 single-parameter arrows and NUC19/24's exact untyped/typed indented-colon guards are unchanged; named return-block lowering, parameter metadata/order, argument binding, runtime behavior and canonical rendering remain those of the parenthesized counterparts.
- Braces after a named arrow are object literals, not statement blocks. Parenthesized expressions may span physical lines, starting either on the header line or in the optional NUC32 real-indented body.
- A call in an assignment depends on the function and its arguments.
- Redefining a function updates existing dependents.
- A named function and a variable binding under the same name replace one another; reads and calls both use the latest binding.
- Named function references stay live when aliased, returned, or passed as callbacks.
- Static Math method reads are not callable references; `Math.clamp` retains
  that limitation, as specified by [NUC 21](nuc-0021.md).
- Accepted [NUC 33](nuc-0033.md) keeps `Math.smoothstep` subject to the same
  unsupported method-read limitation.
- Accepted [NUC 35](nuc-0035.md) keeps `Math.smootherstep` subject to that same
  limitation; it adds only a static call, not a callable method value.
- Calls through variables, list items, and object properties depend on the callable's storage location.
- A null callable, an unassigned callable property, or a callable deleted during propagation leaves its dependent result null until rebound. Other non-callable values raise `TypeError`.
- `.value` freezes the function definition, not the state read when its body executes.
- Functions may recurse and may have multiple `return` statements.

### Literal parameter defaults

- Explicitly parenthesized user formals allow `name = literal` and
  `name: Type = literal` in named block/arrow functions, function expressions,
  parenthesized arrows, methods, class headers and adopted `init` methods.
- Only absent positions/constructor keys use defaults. Explicit Null,
  Undefined, false, zero, empty Strings and other supplied values retain their
  existing evaluation/value semantics; missing nondefaulted slots still bind
  Null. Required slots may follow defaults, annotations remain non-enforcing,
  and fixed-only signatures still evaluate and ignore extra arguments.
- Allowed data are finite numeric literals with one optional sign (including
  exact `-0`), quoted Strings, Booleans and null with its existing aliases.
  Arrays, objects, regexes, templates, references, calls, grouped/compound
  expressions and nonfinite numeric defaults are rejected, not evaluated.
- An unsupported/missing literal raises
  `SyntaxError("Expected a scalar literal parameter default")`; a nonfinite
  numeric token raises `SyntaxError("Parameter default must be a finite number")`.
  A scalar followed by anything other than `,` or `)` raises
  `SyntaxError("Expected ',' or ')' after parameter default")`.
- The effective literal initializes the fresh Scope slot at version zero.
  Functions, aliases, callbacks, methods and function Values share binding;
  positional/named/mixed/inherited constructors and `super` use the selected
  signature without changing label validation, evaluation order, single
  evaluation, receiver capture or parent/class-resolution timing.
- Live redefinition and rollback retain their existing State/graph boundary.
  Frozen/historical function Values retain their own definition/defaults.
  Locals remain nontransactional and noncapturing; constructor/invocation
  frame isolation, snapshots, namespace-history restrictions and serializers
  are unchanged.
- Bare/comma-free signatures gain no default syntax. Function argument
  assignments are still positional expressions, not named arguments.
  Automatic named constructors without formal slots and native built-ins
  are unchanged. See the authoritative
  [literal parameter defaults](../nucleoid.spec.md#literal-parameter-defaults)
  contract and `Literal parameter defaults preserve supplied names` in
  `tests/reference.md`.

### Final rest parameters

- [NUC 74](nuc-0074.md) adds an optional final `...name` or
  `...name: Type` to explicitly parenthesized user-defined signatures:
  named functions, function expressions, arrows, methods, class headers
  and adopted `init` methods. Bare signatures and lambdas gain no rest form.
- Fixed slots retain their defaults, omissions, annotations and behavior.
  The rest slot starts at version zero with a fresh list of surplus
  positional values, in source order, or `[]`. A list argument remains one
  element; no call-site spread, deep copy, closure or new callback argument
  is introduced. Receivers never enter the list.
- Require one final rest slot, without a default and with a name distinct
  from fixed formals. A trailing comma is allowed. Other fixed-name
  duplication retains its accepted behavior.
- Constructor labels still address fixed slots only; named-only calls bind
  an empty rest list, and mixed calls keep the ordinary fixed-prefix binding.
  A named rest argument raises
  `TypeError("Rest parameter '<name>' cannot be a named constructor argument for <class>")`
  before any values run. Other label errors and inherited/`super` selection,
  `init` adoption, named pinning and delayed positional selection are unchanged.
- Arguments still run once, left to right, per invocation. Fresh local
  lists shadow state without becoming graph nodes or captures; contained
  objects retain identity. Live callers, frozen/historical Function Values,
  `.value` settlement, nontransactional locals and State/graph rollback keep
  their existing boundaries. Fixed-only signatures and their canonical
  rendering remain unchanged.
- Invalid rest signatures raise `SyntaxError("Rest parameter must be last")`,
  `SyntaxError("Rest parameter cannot have a default")` or
  `SyntaxError("Rest parameter '<name>' duplicates a fixed parameter")`.
  See the authoritative [rest contract](../nucleoid.spec.md#final-rest-parameters)
  and `Final rest parameters collect ordered surplus arguments` in
  `tests/reference.md`.

```
def collect(head = 1, ...tail) => [head, tail]
assert(collect(), [1, []])
assert(collect(2, 3, 4), [2, [3, 4]])
```

```
def generate number => number * 10

random = 10
number = generate(random)
```

- `100`; after `random = 20`, `200`.

```
def double amount => amount * 2
```

- `double(3)` is `6`; `double(5)` is `10`, with the same named return-block AST and canonical rendering as `def double(amount) => amount * 2`.

### Destructured list parameters

```
cups = [[1, 2], [1, 3]]
total = cups.reduce(([a, b], [c, d]) -> [a * d + c * b, b * d])
assert: total, [5, 6]
cups.push([1, 4])
total
```

- This is the complete `Nucleoid adds fractions with destructured list parameters` program in `tests/reference.md`, without its title and expected-return metadata; it returns `[26, 24]`.
- [NUC 182](nuc-0182.md) adds list patterns as parameters: `[a, b]` takes one argument and binds `a` to what `argument[0]` reads and `b` to what `argument[1]` reads. A pattern stands in every parenthesized parameter list of an arrow lambda, a `function` literal, a `def` or `function` declaration and a method, alone or beside ordinary, annotated, defaulted and rest parameters, and as the bare single parameter of an arrow, as in `pairs.map([a, b] -> a - b)`.
- `reduce` passes the running total and the next fraction, so both parameters of its callback are patterns and the sum reads as the formula is written, without `p[0]` or `q[1]`. `total` follows the list: after the push it adds the third fraction too, unreduced.
- The names are locals of each call, exactly as parameters are: they shadow variables of the same names and leave them unchanged, they are gone after the call, and a callback nested in the body cannot read them. The items are read once, when the function is called; an item that the argument does not have reads as undefined, as `argument[i]` reads it, and a string gives its characters.
- A pattern gives what its index spelling `p -> ... p[0] ... p[1] ...` gives, apart from what follows from binding parameters at the call: a stored declaration records the reads of every item, a `null` argument settles it to `null` even when the body never reads the names, a name bound to a `null` item settles it when the body reads it, as a parameter holding `null` does, and a class argument gives the instances it has at the call.
- Class headers, constructors, bare `def` headers, `lambda`, `for` headers, comprehension and quantifier binders and assignments take no pattern, and a pattern holds names only, so `class P([a, b])`, `lambda [a, b]: a`, `for [a, b] in pairs:`, `([a, [b, c]]) -> a` and `def f({x, y}) => x` keep their accepted syntax errors. Only inputs that the accepted parser rejects are read with list patterns, so every accepted program keeps its reading; an input that it rejected may now report another error, the one where the final reading stops further.
- A pattern is binding metadata, as a default is, so `why` shows it: after `f = ([a, b]) -> a - b`, the rule of `f` is `f = ([a,b])=>a-b`. See the authoritative [destructured list parameters](../nucleoid.spec.md#destructured-list-parameters) contract and `Nucleoid adds fractions with destructured list parameters` in `tests/reference.md`.

### Bare multiple parameter named arrows

```
scale = 1
def area width height => width * height * scale
width = 3
height = 4
result = area(width, height)
assert(result, 12)
scale = 2
assert(result, 24)
width = 5
assert(result, 40)
```

- This is the executable reference's exact paired `Nucleoid preserves bare multiple parameter arrow relationships` example using NUC37's optional comma-free header; `def area width, height => width * height * scale` and `def area(width, height) => width * height * scale` remain valid and behavior-equivalent.
- Reuse the existing named return block and expression-body parser, with no new lexer/public AST/runtime types, capture, parameter-count bound or canonical spelling.
- `def f left, right, => left`, missing types such as `def f left, right: => left`, multiple-parameter blocks without real indentation, bare inline/braced suites and logical header breaks retain `SyntaxError("Expected '(' but found identifier 'left'")` at line 1, column 7; unsupported prefixes are not consumed. NUC30 separately adds real-indented typed/mixed blocks without changing this arrow guard.
- `def f left, right =>` gives `SyntaxError("Unexpected end of input")` at line 1, column 21; a final newline without a real body gives `SyntaxError("Unexpected end of line")` at line 2, column 1. Named-arrow braces remain objects; the existing inline body beginning with `(` may span physical lines. NUC32 separately permits the real-indented body below.
- Full grammar and error positions are in the authoritative [bare multiple-parameter named arrows](../nucleoid.spec.md#bare-multiple-parameter-named-arrows) section.

### Comma-free bare named arrows

```
scale = 1
def area width height => width * height * scale
width = 3
height = 4
result = area(width, height)
assert(result, 12)
scale = 2
assert(result, 24)
width = 5
assert(result, 40)
```

- This is the exact executable `Nucleoid preserves comma-free named arrow relationships` counterpart in `tests/reference.md`, paired with the unchanged accepted comma-bearing program.
- Consume only checked untyped names and reuse the entire named-arrow body path: ordered untyped parameters and the same named sole-return block, canonical source, graph and runtime. NUC32's indented expression, leading objects and header-line parentheses remain available.
- Methods, `init`, nesting/redefinition, binding/arity, receivers/super/adoption, noncapture, locals, aliases/snapshots, reactive dependencies, transactions/rollback and resource limits are unchanged; no new parameter cap, lexer, public AST or API is added.
- This optional arrow form does not add mixed comma/whitespace separators, comma-free typed/mixed lists, parenthesized or anonymous comma omission, class/call changes, defaults/rest/destructuring, return annotations or bare nullary definitions. NUC37 itself adds no colon suites; the separate NUC40 section below adds their wholly untyped real-indented counterpart. Existing comma/typed/parenthesized/block forms remain supported.
- Unsupported prefixes such as `def f left right, third => left`, `def f left right: int => left` and `def f left right: return left` fall through at the original `left`, retaining `SyntaxError("Expected '(' but found identifier 'left'")` at line 1, column 7.
- Exact `def f left right =>` gives `SyntaxError("Unexpected end of input")` at line 1, column 20; a final newline without a real body gives `SyntaxError("Unexpected end of line")` at line 2, column 1. Body grammar and diagnostics remain inherited; only physical columns shortened by an omitted comma move.
- Full grammar, exact errors and executable traces are in the authoritative [comma-free bare named arrows](../nucleoid.spec.md#comma-free-bare-named-arrows) section. The implementation was independently accepted with no per-case token increase.

### Bare typed single parameter named arrows

```
def increment amount: int => amount + 1
def text value: str => value

assert(increment(4), 5)
assert(text("ok"), "ok")
```

- This is the executable reference's paired typed-arrow example; `def increment(amount: int) => amount + 1` and `def text(value: str) => value` remain valid and behavior-equivalent.

### Bare typed multiple parameter named arrows

```
scale = 2
def area width: number, height: number => width * height * scale
result = area(3, 4)
assert(result, 24)
scale = 3
assert(result, 36)
```

- This is the executable reference's exact paired `Nucleoid preserves bare typed multiple parameter arrow relationships` example; `def area(width: number, height: number) => width * height * scale` remains valid and exactly equivalent.
- Any annotation positions may mix with untyped identifiers in a list of at least two parameters; `def scaled left: number, right, factor: number => (left + right) * factor` keeps each existing `Some(annotation)`/`None` in order. Only ordinary `Colon Identifier` annotations qualify.
- The complete-list guard consumes nothing before the existing parameter parser and named return-block lowering. It adds no type checking, capture, parameter cap, public AST/runtime/generator/API or resource-bound change.
- `def f left: int, right, => left`, missing annotations, logical breaks and bare inline/braced blocks retain `SyntaxError("Expected '(' but found identifier 'left'")` at line 1, column 7. NUC29 itself adds no blocks; NUC30 separately extends the shared scanner to typed/mixed blocks with real indentation. NUC28 untyped blocks and all single guards remain exact.
- `def f left: int, right =>` gives `SyntaxError("Unexpected end of input")` at line 1, column 26; a final newline without a real body gives `SyntaxError("Unexpected end of line")` at line 2, column 1. Leading named-arrow braces remain objects; a parenthesis beginning on the header line may continue over physical lines. NUC32 separately permits a real-indented expression without changing this header guard.
- Arity/shadowing, null callable deferral, non-callable errors, receivers/init/super, reactivity, live aliases, `.value` snapshots, redefinition, graph dependencies, rollback and inherited noncapturing errors are unchanged.
- Full grammar, exact errors and positions are in the authoritative [bare typed multiple-parameter named arrows](../nucleoid.spec.md#bare-typed-multiple-parameter-named-arrows) section.

### Indented named arrow expressions

```
scale = 2
def area width: number, height: number =>
    width * height * scale
result = area(3, 4)
assert(result, 24)
scale = 3
assert(result, 36)
```

- This is the exact executable `Nucleoid preserves indented named arrow relationships` counterpart in `tests/reference.md`.
- It is exactly the accepted colon spelling `def area width: number, height: number:` with the sole body statement `return width * height * scale`; both that form and inline `=> width * height * scale` remain valid.
- Preserve parenthesized nullary/single/multiple/annotated lists and every accepted bare single/multiple spelling, including methods, nested definitions and `init`. Bare-nullary `def f =>` and `def f:` remain invalid.
- Non-consumingly require immediate newline/indent and then a real indent after only newline/semicolon layout. A same-line semicolon after `=>` cannot qualify, even before a later indent. Failed qualification preserves the original inline error and position.
- Skip normal body layout, parse one unchanged expression, skip trailing newline/semicolon layout and require its closing dedent. Semicolon-only layout lines and trailing semicolons are permitted; `value; other` or another body statement is rejected, not silently dropped.
- This is not an arbitrary statement suite or an implicit last-statement return. Colon suites and anonymous arrow/function bodies retain all their existing grammar; anonymous arrows gain no indented-body path.
- Blank/comment lines, CRLF/tabs and parenthesized multiline expressions use existing layout. Named braces remain object expressions; anonymous braced arrows remain statement blocks.
- The native REPL buffers a lexical named header ending in its only actual arrow, including a trailing comment. Blank-line commit and stdin EOF execute the complete input; structured errors allow subsequent recovery. Arrow text in literals/comments, inline arrows and direct/anonymous expressions keep their old interaction.
- Exact `def f x =>\nx` still gives `SyntaxError("Unexpected end of line")` at line 2, column 1. Exact `def f x =>\n    x\n    x + 1` instead gives `SyntaxError("Expected the end of a block but found identifier 'x'")` at line 3, column 5.
- Binding, annotations, receivers/init/super/adoption, null deferral, non-callable errors, noncapture, live references/snapshots, state propagation, graph/reasoning, transactions and resource bounds remain unchanged.
- Full layout, exact errors, legacy alternatives and executable traces are in the authoritative [indented named arrow expressions](../nucleoid.spec.md#indented-named-arrow-expressions) section.

### Bare single parameter indented block definitions

```
def double amount:
    offset = 1
    return amount * 2 + offset

assert(double(3), 7)
assert(double(5), 11)
```

- The same suite under `def double(amount):` remains valid; literal locals, multiple statements and explicit returns use the existing block behavior.
- A body without `return` yields `null`, never an implicit last-expression return.
- `def f amount:` without an indented body, `def f amount: int:` at EOF without a body, and bare inline/brace suites retain `SyntaxError("Expected '(' but found identifier 'amount'")` at line 1, column 7.

### Bare typed single parameter indented block definitions

```
def double amount: int:
    offset = 1
    return amount * 2 + offset

assert(double(3), 7)
assert(double(5), 11)
```

- This is the executable reference's exact paired example; the same suite under `def double(amount: int):` remains valid with the same complete AST and canonical rendering.
- The ordinary annotation remains `Some("int")` metadata, not a lookup, dependency or new runtime type constraint; missing/null/extra/string arguments retain their existing binding.
- Require the immediate header prefix and a real indent. Blank/comment lines and normal semicolons after the initial body newline are allowed; header-line breaks/semicolons, inline/braced bare suites and comments-only bodies do not qualify.
- The NUC19 untyped suite colon still belongs to the suite, never to an annotation. NUC18/20 arrows, explicit typed alternatives, class/anonymous lists, receivers/init/super, no implicit return, live references/snapshots, transactions and resource limits are unchanged.
- Inherited parameter-dependent local and nested noncapturing failures remain paired, not repaired by this spelling.

### Bare multiple parameter indented blocks

```
scale = 2
def area width, height:
    return width * height * scale
result = area(3, 4)
assert(result, 24)
scale = 3
assert(result, 36)
```

- This legacy colon example remains equivalent to `def area(width, height):` with the same body. The executable `Nucleoid preserves bare multiple parameter block relationships` counterpart now uses NUC32's equivalent indented arrow for this sole return; the colon syntax is still supported.
- Two or more untyped ordinary identifiers retain their order and `type_name: None`; the complete named block AST and canonical rendering are identical to the parenthesized form. There is no parameter-count cap.
- The body uses the existing suite grammar, including multiple statements, nested definitions, branches and existing inner inline/braced statements. Explicit returns, bare returns and no return keep their existing semantics; the latter two return `null`.
- `def f left, right:` without a real indent, malformed annotations, trailing bare commas, inline/braced bare suites, `:;` and logical header breaks keep `SyntaxError("Expected '(' but found identifier 'left'")` at line 1, column 7. NUC30 separately adds typed/mixed multiple indented headers, not inline/braced bare suites.
- After the qualifying header, four-space-indented `return left +)` keeps `SyntaxError("Unexpected ')'")` at line 2, column 19; `return @` keeps `SyntaxError("Unexpected character '@'")` at line 2, column 12.
- Full grammar, exact errors and positions are in the authoritative [bare multiple-parameter indented block definitions](../nucleoid.spec.md#bare-multiple-parameter-indented-block-definitions) section. Receiver/init/super behavior, shadowing, arity, live references, definition snapshots, redefinition, dependencies, graph keys, transactions and resource limits are unchanged.

### Comma-free bare indented blocks

```nuc
scale = 1
def area width height:
    return width * height * scale
width = 3
height = 4
result = area(width, height)
assert(result, 12)
scale = 2
assert(result, 24)
width = 5
assert(result, 40)
```

- [NUC 40](nuc-0040.md) adds this exact executable `Nucleoid preserves comma-free block relationships` counterpart in `tests/reference.md`. `def area width, height:` and `def area(width, height):` with the same body remain valid and equivalent; the legacy comma-bearing control above is retained.
- Require the complete `Identifier Identifier Identifier* Colon` prefix after `def` and the ordinary name, with at least two wholly untyped identifiers and every parameter comma omitted or none. Share the identifier-run scan with the arrow guard without changing its arrow-only meaning; allocate/consume/skip nothing on failure.
- Keep the required final colon for unchanged `suite()`. Its next token must be `Newline` or `Indent`, then only accepted newline/semicolon separators may precede a genuine `Indent`. Same-line `:;`, missing colon/indent and bare inline/braced suites do not qualify.
- Ordered untyped parameters, full named block AST/metadata/canonical source, explicit/bare/no returns, receiver/init/super/adoption behavior, argument binding/shadowing/noncapture, aliases/snapshots and all live graph/rollback behavior are unchanged. This does not change inherited method lookup.
- Typed/mixed lists keep commas. Mixed omission, parenthesized/anonymous/call/class comma omission, defaults/rest/destructuring, return annotations and bare nullary headers are not added; all accepted forms, including NUC37 arrows, remain available.
- `def f left right:` with no actual indented body, `def f left right: return left`, mixed separators/types and logical header breaks retain `SyntaxError("Expected '(' but found identifier 'left'")` at line 1, column 7. Body errors retain their physical positions.
- The native REPL buffers colon-suite headers with trailing comments until blank-line commit or EOF, with matching results and graph output for comma-free and comma-separated headers.
- Full grammar, exact errors and normative traces are in the authoritative [comma-free bare indented blocks](../nucleoid.spec.md#comma-free-bare-indented-blocks) section.

### Bare typed multiple parameter indented blocks

```
scale = 2
def area width: number, height: number:
    return width * height * scale
result = area(3, 4)
assert(result, 24)
scale = 3
assert(result, 36)
```

- This legacy colon example remains exactly equivalent to `def area(width: number, height: number):` with the same body. The executable `Nucleoid preserves bare typed multiple parameter block relationships` counterpart now uses NUC32's equivalent indented arrow for this sole return; the colon syntax is still supported.
- Two or more ordinary identifier parameters may annotate any position using only the existing `Colon Identifier` metadata. At least one annotation describes NUC30's new forms; entirely untyped lists retain NUC28 behavior. Arbitrary undeclared ordinary annotation names need no lookup, dependency or enforcement.
- The complete non-consuming allocation-free scan skips no logical header breaks. The suite colon needs immediate `Newline` or `Indent`, then a real `Indent` after only normal newline/semicolon layout; `:;` never qualifies. Blank/comment lines remain normal suite layout.
- Consume names and optional annotations in order, leaving the final suite colon and the entire body/layout for the unchanged suite parser. A final untyped parameter's colon is not an annotation; a final typed parameter needs both its annotation colon/name and suite colon.
- Preserve the full named block AST, metadata and canonical rendering, including local assignments, multiple statements, branches, nested definitions and ordinary inner inline/braced statements. Explicit, bare and absent returns retain their meanings; bare/absent returns yield `null`, never an implicit final-expression return.
- `def f left: int, right:` without a real indent, inline/braced bare suites, trailing commas, `:;`, logical header breaks and unsupported type/parameter syntax keep `SyntaxError("Expected '(' but found identifier 'left'")` at line 1, column 7. `def f(left: int, right:):` keeps `SyntaxError("Expected a type but found ')'")` at line 1, column 25.
- After a qualifying header, four-space-indented `return left +)` keeps `SyntaxError("Unexpected ')'")` at line 2, column 19; `return @` keeps `SyntaxError("Unexpected character '@'")` at line 2, column 12. Other lexical/body/runtime errors and positions retain their existing rules.
- Keep NUC24 single typed blocks, NUC28 untyped blocks, NUC29 arrows, every parenthesized alternative and calls. Arity/unchecked arguments, shadowing, null callable deferral/non-callable errors, noncapturing scopes, receivers/init/super/adoption/identity, reactive inputs, aliases/snapshots, redefinition, graph dependencies/reasoning, transactions/rollback and existing bounds remain unchanged.
- Full grammar and exact errors are in the authoritative [bare typed multiple-parameter indented block definitions](../nucleoid.spec.md#bare-typed-multiple-parameter-indented-block-definitions) section.

### Lambdas

- Three equivalent forms; parameters shadow outer names, including outer functions when the parameter is null or non-callable.

```
list.find(function(element) { return element == 3 })
list.find(element => { return element == 2 })
list.find(element => element == 1)
```

- Calls over class lists depend on the population and the properties they read.

### Thin arrows and Python-style lambdas

```
factor = 2
items = [1, 2, 3]
fat = items.map(item => item * factor)
thin = items.map(item -> item * factor)
python = items.map(lambda item: item * factor)
assert(thin, fat)
assert(python, fat)
factor = 10
assert(thin, [10, 20, 30])
assert(python, [10, 20, 30])
python
```

- This is the complete `Nucleoid accepts thin arrows and lambdas as arrow spellings` program in `tests/reference.md`, without its title and expected-return metadata; it returns `[10,20,30]`.
- [NUC 57](nuc-0057.md) makes adjacent `->` an exact alternative to `=>` wherever an arrow is accepted: anonymous single and parenthesized parameters, typed and literal-default parameters, braced statement bodies, and every named header (parenthesized, bare single/typed/multiple/typed-mixed/comma-free, NUC32's indented body, methods and `init`). Both spellings build the same AST and canonical source; `=>` stays canonical.
- `- >` with whitespace stays two tokens, and arrow text in strings, template text outside interpolations, regular expressions and comments is unchanged; an interpolation is an expression and accepts either arrow. Diagnostics name the arrow as written, for example `SyntaxError("Expected '(' but found '->'")` for `def f -> 1`.
- Return-annotation lookalikes are ordinary arrows: `def f() -> int` returns the value of `int`, and `def f() -> int:` with a body still fails at its colon with `SyntaxError("Unexpected ':'")`. Return annotations are not added.
- `lambda: expression`, `lambda name: expression` and `lambda first, second: expression` are exactly `() => (expression)`, `(name) => (expression)` and `(first, second) => (expression)`. Parameters are plain names; the body is one expression, where a leading brace is an object literal. Use a parenthesized arrow for annotations, defaults or statement bodies.
- `lambda` is not reserved. It stays an ordinary name at the top level of `if`/`else`/`elif`/`for` headers, subscript starts (the index or slice start inside `[...]`) and template interpolations; as a single parameter inside an object-literal value (NUC44's `{first: lambda next: 2}`); and as a single parameter whose colon starts a statement, because statement loops accept one directly after an expression: `name: Type` before a statement boundary remains a typed declaration, and `x = lambda assert: x, 1` remains an assignment followed by NUC45's `assert:` statement. Parenthesize the lambda or pass it as an argument there; a single parameter named `assert` never forms a lambda.
- Full grammar, exclusions and errors are in the authoritative [thin arrows and Python-style lambdas](../nucleoid.spec.md#thin-arrows-and-python-style-lambdas) section.

### Property selector arguments

```
class Item(name, price, stock):
    this.name = name
    this.price = price
    this.stock = stock
names = Item.map(.name)
dearest = Item.max(.price)
stocked = Item.count(.stock)
Item("pen", 3, 10)
ink = Item("ink", 9, 0)
assert(names, ["pen", "ink"])
assert(dearest, 9)
assert(stocked, 1)
ink.price = 2
ink.stock = 4
Item("cap", 5, 0)
assert(dearest, 5)
assert(stocked, 2)
names
```

- This is the complete `Nucleoid reads properties with selector arguments` program in `tests/reference.md`, without its title and expected-return metadata; it returns `["pen","ink","cap"]`.
- [NUC 79](nuc-0079.md) lets a call argument written `.name`, or a dotted path such as `.to.city`, stand for the one-parameter function that reads that path: `Item.max(.price)` is `Item.max(item -> item.price)`. A selector is a whole argument of a parenthesized argument list, the `.NAME` pairs directly followed by `,` or `)`, in any call, method call, constructor call, `new` call or `super(...)`.
- Names are those member access accepts, keywords included in their canonical spelling, so `.self` reads `this`. The selector reads only its argument, exactly as the lambda would: missing steps read undefined, a declaration that reads through `null` settles to `null`, `.value` stays the snapshot read, a missing argument is `null` and extra arguments are ignored.
- Selectors stay live and roll back like the lambda they abbreviate. They render as written, so `why` explains `dearest = Item.max(.price)`; anonymous lambdas keep rendering as `function()`.
- Anything else that starts with `.`, apart from a [subscript selector](#subscript-selector-arguments) and the element of a [generator argument](#generator-arguments), keeps its error: `f(.a + 1)`, `x = .a`, `[.a]` and `assert: .a, 1` still raise `SyntaxError("Unexpected '.'")`. A selector names at most 127 properties. See the authoritative [property selector arguments](../nucleoid.spec.md#property-selector-arguments) section.

### Subscript selector arguments

```
scores = [["ada", 80, 75], ["bo", 95, 90], ["cy", 77, 84]]
best = scores.maxBy(.[1])
mean = scores.average(.[-1])
assert(best, ["bo", 95, 90])
assert(mean, 83)
scores.push(["dee", 100, 91])
assert(best, ["dee", 100, 91])
[best[0], mean]
```

- This is the complete `Nucleoid reads items by position with subscript selectors` program in `tests/reference.md`, without its title and expected-return metadata; it returns `["dee",85]`.
- [NUC 286](nuc-0286.md) lets a call argument written `.[1]`, a dot followed by one or more subscripts, stand for the one-parameter function that subscripts its argument: `scores.maxBy(.[1])` is `scores.maxBy(score -> score[1])`. It stands where a [property selector](#property-selector-arguments) stands: a whole argument of a parenthesized argument list, its last subscript directly followed by `,` or `)`, or by `;` in an argument row.
- Each subscript reads as it reads after an operand: `.[-1]`, `.[1:]`, `.[::2]`, `.[k]`, `.[1][0]` and, with its `[` right after the dot, `.[:, 0]`. The selector reads only its argument and what its indices read, stays live and rolls back like the lambda, and renders as written, so `why` explains `best = scores.maxBy(.[1])`.
- A path is all names or all subscripts, so `.a[0]` and `.[0].a` keep `SyntaxError("Unexpected '.'")`, as do `.[0] + 1`, `.[0]()`, `.[0..<2]` and `x = .[0]`. Template interpolations read subscript selectors, mustache groups keep their text, and a `$name` template reads only the name.
- Subscript selectors are read only in a run of the parse passes that starts after every accepted pass has failed, so every input the accepted grammar reads keeps its reading, and an input that still fails reports its accepted error; such an input is read twice. A selector holds at most 127 subscripts, one fewer for each further axis, as its lambda spelling does. See the authoritative [subscript selector arguments](../nucleoid.spec.md#subscript-selector-arguments) section.

### Operator section arguments

```
prices = [12, 30, 8, 45]
limit = 10
picked = prices.filter(> limit)
doubled = picked.map(* 2)
cheap = prices.count(<= limit)
assert(picked, [12, 30, 45])
assert([doubled, cheap], [[24, 60, 90], 1])
limit = 20
assert([doubled, cheap], [[60, 90], 2])
stock = [4, null, 7]
stock.map(?? 0)
```

- This is the complete `Nucleoid writes one-parameter functions as operator sections` program in `tests/reference.md`, without its title and expected-return metadata; it returns `[4,0,7]`.
- [NUC 109](nuc-0109.md) lets a call argument that begins with a binary operator stand for the one-parameter function that applies the operator to its argument: `prices.filter(> limit)` is `prices.filter(price -> price > limit)`. A section is a whole argument of a parenthesized argument list, from the operator to the `,` or `)` that ends it, in any call, method call, constructor call, `new` call or `super(...)`.
- The operators are `==`, `!=`, `===`, `!==`, `<`, `<=`, `>`, `>=`, `*`, `%`, `**`, `&&`, `||` and `??`. `+` and `-` stay signs, so `xs.map(- 1)` passes `-1`; `!`, `/` and the words `is`, `in`, `not`, `and` and `or` do not begin a section.
- The rest of the argument is read with the usual precedence as if the parameter stood before the operator: `* 2 + 1` is `v -> v * 2 + 1` and `% 2 == 0` is `v -> v % 2 == 0`. The parameter has no name, so the rest cannot read or shadow it, and its names are read on each call, as in the lambda's body.
- The parser builds the lambda's tree, so sections stay live, explain, render as `function()` and roll back exactly as the lambda does. Grouping parentheses, list items, object values, named arguments, subscripts and pipeline stage arguments keep their accepted errors, and `xs.filter(> 4 && < 9)` raises `SyntaxError("Unexpected '<'")` at its second operator.
- Sections are read only in a run of the parse passes that starts after every accepted pass has failed, so every input the accepted grammar reads keeps its reading. See the authoritative [operator section arguments](../nucleoid.spec.md#operator-section-arguments) section.

### Operator functions

```
add = (+)
budget = [500, 120, 80]
left = budget.reduce((-))
prices = [12, 9, 100]
assert(prices.sort((-)), [9, 12, 100])
assert([add(2, 3), (-)(10, 4), left], [5, 6, 300])
budget.push(50)
left
```

- This is the complete `Nucleoid passes binary operators in parentheses as two-parameter functions` program in `tests/reference.md`, without its title and expected-return metadata; it returns `250`.
- [NUC 243](nuc-0243.md) lets a binary operator alone in parentheses stand for the two-parameter function that applies it to its arguments in order: `(+)` is `(a, b) -> a + b`, so `budget.reduce((-))` folds the budget from its first item and `prices.sort((-))` sorts numbers, where `prices.sort()` compares their string forms.
- The operators are `+`, `-`, `*`, `%`, `**`, `==`, `!=`, `===`, `!==`, `<`, `<=`, `>`, `>=`, `&&`, `||` and `??`. Spaces, line breaks and comments may stand inside the parentheses; with an operand inside, they group as before, so `(- 1)` is `-1`. `/`, the words, `!`, `|>`, the ranges, the arrows and the call parentheses of `f(+)` keep their accepted readings and errors.
- An operator function is a whole operand: it stands in call arguments, values, list items, object values, bodies, rules and interpolations, and it can be called at once, as `(-)(10, 4)` is. The parser builds the lambda's tree, so operator functions stay live, explain, render as `function()` and roll back exactly as the lambda does; a missing argument reads `null`, and extra arguments are evaluated and ignored.
- Operator functions are read only in two runs of the parse passes that start after every accepted pass has failed, so every input the accepted grammar reads keeps its reading, and an input that no run reads keeps its accepted error. See the authoritative [parenthesized operator functions](../nucleoid.spec.md#parenthesized-operator-functions) section.

### Named function declarations

```
function scale(amount, factor = 2) {
    return amount * factor
}
class Box:
    function init(size) { this.size = size }
    function grown() { return scale(this.size) }
box = Box(3)
assert(scale(4), 8)
assert(box.grown(), 6)
function scale(amount, factor = 3) { return amount * factor }
assert(box.grown(), 9)
box.grown()
```

- This is the complete `Nucleoid accepts function as the named declaration spelling` program in `tests/reference.md`, without its title and expected-return metadata; it returns `9`.
- [NUC 89](nuc-0089.md) accepts the named function declaration of JavaScript, TypeScript and PHP: `function`, a name, a parenthesized parameter list and a braced body. `function scale(amount, factor = 2) { ... }` declares exactly the function that `def scale(amount, factor = 2):` declares with the same statements, and canonical source keeps writing `def`.
- The parameter list is that of a parenthesized `def`: annotations, literal defaults, a final rest parameter and, for `init` in a class body, NUC 87's `this.name` parameters. The body is the braced block of an anonymous `function (params) { ... }` literal; its `{` follows the parameters on the same line, and `{}` returns `null`.
- The declaration is a statement wherever a statement may start, including after another statement on the same line and inside function bodies. In an indented class body it declares a method, and `function init(...)` becomes the constructor, as `def init(...)` does.
- Declarations are not hoisted: a call before the declaration runs raises `ReferenceError("<name> is not defined")`, as for `def`. Redefinition, `.value`, scopes, `why`, `affects`, graph keys and transactions are also those of `def`.
- In an expression, `function` must still be followed by `(`: `g = function f(a) { return a }` raises `SyntaxError("Expected '(' but found identifier 'f'")`. After the parameters, any token other than `{` raises `SyntaxError("Expected '{' but found <token>")`, so arrows, colon suites and return annotations are not added. The line-oriented REPL buffers a declaration until its braces close. See the authoritative [named function declarations](../nucleoid.spec.md#named-function-declarations) section.

### Comma-separated return values

```
stock = {pens: 5}
if stock.pens < 0: throw "out of pens"
def attempt(change): try: return change(), null catch: return null, error
sell = lambda: stock.pens -= 3
assert: attempt(sell), [2, null]
assert: attempt(sell), [null, "out of pens"]
stock.pens
```

- This is the complete `Nucleoid returns comma separated values as one list` program in `tests/reference.md`, without its title and expected-return metadata; it returns `2`.
- [NUC 210](nuc-0210.md) lets a return statement give back several values separated by commas, as Python, Ruby, Go and Lua write it: `return change(), null` returns the list `[change(), null]`, exactly as the bracketed spelling does, so `attempt` reports a value and an error the way Go's result pairs do. [NUC 67](nuc-0067.md)'s destructuring declarations receive such a list, as in `low, high = bounds(readings)`.
- The first sale leaves 2 pens. The second would leave -1, so the standing `if` throws, the change rolls back and the `catch` returns `null` and the error.
- It stands wherever a return statement stands: in function, method, `function` and braced lambda bodies, in every suite, one-line suites included, and at the top level. Each value is read as the single value of `return` is, so the commas inside a value's brackets, call arguments, Python lambda parameters, property picks and binder groups belong to it, and a bare `is` never compares inside a value.
- The values are evaluated once, left to right, and the statement stays live, explains, renders and rolls back as the bracketed spelling does. A value is never an assignment, no line break stands directly before or after a comma between values, trailing commas, `(a, b)` and star and spread values stay syntax errors, and the expression bodies of `=>`, `->` and Python lambdas take one value.
- Comma-separated values are read only in a run of the parse passes that starts after every accepted pass has failed, so every input the accepted grammar reads keeps its reading; mustache groups never read them. See the authoritative [comma-separated return values](../nucleoid.spec.md#comma-separated-return-values) section.

### List comprehensions

```
prices = [12, 30, 8]
limit = 10
picked = [price * 2 for price in prices if price > limit]
assert(picked, prices.filter(price => price > limit).map(price => price * 2))
assert(picked, [24, 60])
limit = 5
picked
```

- This is the complete `Nucleoid reads list comprehensions as map and filter` program in `tests/reference.md`, without its title and expected-return metadata; it returns `[24,60,16]`.
- [NUC 92](nuc-0092.md) accepts Python's list comprehensions. A list literal whose whole content is `EXPR for NAME in SOURCE`, optionally followed by one `if COND`, is exactly `SOURCE.map(NAME => EXPR)` or `SOURCE.filter(NAME => COND).map(NAME => EXPR)`, and `for NAME of SOURCE` is the same. Evaluation, liveness, `why`, `affects`, transactions and canonical source are those of the arrow spelling, which renders as `SOURCE.map(function())`.
- SOURCE is a list or a class's population, evaluated once. NAME is one plain identifier, local to the comprehension. EXPR is a full expression, including another comprehension; SOURCE ends before an `if` at its top level, so a Python-style conditional there needs parentheses; COND runs to `]`. Line breaks inside the brackets carry no layout.
- There is one `for` and at most one `if`, with no other items: a second clause or a trailing comma raises `SyntaxError("Expected ']' but found <token>")`. A NAME that is not an identifier raises `SyntaxError("Expected a name but found <token>")`, and a missing `in` or `of` raises `SyntaxError("Expected 'in' or 'of' but found <token>")`, so tuple targets are not added. Index brackets, `(x for x in xs)` and dict and set comprehensions keep their accepted errors, and so does `f(x for x in xs)`, apart from the six calls that take a [generator argument](#generator-arguments).
- The lambda limits are inherited: the lambdas read variables and their own name but not an enclosing function's or lambda's parameters, so a nested comprehension reads only its own names, `this` inside a method's comprehension raises `ReferenceError("this is not defined")`, and `[c for c in "abc"]` raises `TypeError("abc.map is not a function")`.
- Every input the accepted parser accepts keeps its parse: a source is parsed with comprehensions only after the accepted parse fails. See the authoritative [list comprehensions](../nucleoid.spec.md#list-comprehensions) section.

### Generator arguments

```
class Task(days, done):
    this.days = days
    this.done = done
Task(4, true)
paint = Task(2, false)
roof = Task(7, false)
left = sum(t.days for t in Task if not t.done)
spread = [min(t.days for t in Task), max(t.days for t in Task)]
long = any(t.days > 7 for t in Task)
planned = all(t.days > 0 for t in Task)
assert([left, spread, long, planned], [9, [2, 7], false, true])
roof.days = 8
paint.done = true
Task(0, false)
[left, spread, long, planned]
```

- This is the complete
  `Nucleoid checks and adds up the tasks of a class with generator arguments`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `[8,[0,8],true,false]`.
- [NUC 294](nuc-0294.md) adds Python's generator arguments. In the calls `any`,
  `all`, `sum`, `min` and `max`, and in the `join` of a text, the only argument
  may be an element followed by `for NAME in SOURCE` and any number of
  `if CONDITION`. It needs no brackets and no arrow.
- `left` adds up the days of the open tasks, `spread` is the shortest and the
  longest task, `long` tells whether a task takes more than 7 days, and
  `planned` whether every task takes some time. All of them stay live, so the
  longer roof, the finished paint and the new task without days change each one.
- More `for` clauses work like nested loops, the first one outermost:
  `sum(price for order in Order if order.paid for price in order.prices)`. `of`
  is the same as `in`, and a line break may stand anywhere inside the
  parentheses.
- `any` and `all` are the [quantifiers](#quantifiers), so they give
  `true` or `false` and stop at the element that decides. `sum`, `min`, `max`
  and `join` are the list methods of those names. Without elements the results
  are `false`, `true`, `0`, `Infinity`, `-Infinity` and `""`.
- A source is a list, or a class for its instances. When the first source is
  null, the result is undefined. A later one that is null gives no elements.
- The element, the conditions and the sources are read where the call stands.
  In a function they see its parameters and locals, and in a method `this` and
  `self`, which the element of a comprehension does not.
- An arrow inside the call, or the element of a comprehension there, reads its
  own names and the variables of the program, but no name of the clauses,
  parameters and loops around it. In
  `sum(ys.map(y => x * y).sum() for x in xs)` it takes a variable `x`, or raises
  an error when there is none. Write
  `sum(sum(x * y for y in ys) for x in xs)` instead.
- When the program has a function or a class of one of the five names, the call
  hands it the list of the elements. A number or another value under that name
  changes nothing, so `sum = sum(x for x in xs)` stays live.
- Limits:
  - Every other generator keeps its error: one in parentheses of its own, one
    beside another argument or before a comma, and one in any other call, such
    as `len(x for x in xs)`. Write a list there, as in
    `[x for x in xs].length`.
  - `sum(xs)` is still an error, since the five names are no functions of their
    own. Use `xs.sum()`.
  - The elements are taken at once. `min` and `max` compare numbers and take no
    `key` and no `default`.
- The authoritative contract is the
  [generator arguments](../nucleoid.spec.md#generator-arguments) section.

Full detail: [NUC 8](nuc-0008.md), [NUC 12](nuc-0012.md), [NUC 18](nuc-0018.md), [NUC 19](nuc-0019.md), [NUC 20](nuc-0020.md), [NUC 24](nuc-0024.md), [NUC 27](nuc-0027.md), [NUC 28](nuc-0028.md), [NUC 29](nuc-0029.md), [NUC 30](nuc-0030.md), [NUC 32](nuc-0032.md), [NUC 57](nuc-0057.md), [NUC 79](nuc-0079.md), [NUC 89](nuc-0089.md), [NUC 92](nuc-0092.md), [NUC 109](nuc-0109.md), [NUC 210](nuc-0210.md), and [NUC 294](nuc-0294.md).

---

## 10. Transactions

- A statement and every rule it triggers form one transaction.
- If anything throws, the whole transaction is rolled back and the state is exactly as before.
- `throw` raises a value: a string, a number, or a resolved reference. It
  is a statement, and under [NUC 200](nuc-0200.md) also an operand in the
  positions of [Throw expressions](#throw-expressions). In a catch clause,
  a bare `throw` re-raises the error being handled, under
  [NUC 270](nuc-0270.md); see
  [Bare rethrow in catch clauses](#bare-rethrow-in-catch-clauses).
- Blocks, including nested blocks, are single transactions.
- An instance rejected at creation is not registered and its name is not bound.
- Instances created earlier in a failing loop are rolled back too.
- A class-level rule that throws for any existing instance is not installed at all.
- Propagation that does not settle raises `TypeError("Propagation did not settle")` and rolls back the transaction.
- A caught failure restores the failing body's pending propagation and deletion tracking before the catch body runs. Work queued before the body is preserved, including across nested catches.
- A `suppose` block runs its statements on a savepoint that always rolls back, whether it ends normally, by a failure or by `return`; see [Hypotheticals](#hypotheticals).
- A `solve` statement tries every combination of its candidates on such a savepoint and then assigns only its answer; see [Solve statements](#solve-statements).
- `maximize` and `minimize` statements compare every combination on such savepoints and then assign only the best one; see [Maximize and minimize statements](#maximize-and-minimize-statements).
- A `ways` query runs on such a savepoint, so it changes nothing, whatever the functions do that its goal and its rules call; see [Backward chaining goal queries](#backward-chaining-goal-queries).
- A `together` statement changes several facts before any rule runs, and a rule that throws refuses all of them; see [Simultaneous updates](#simultaneous-updates).
- Rolling back restores the order of every object's entries as well as their values: a deleted property returns where it stood, an added one is removed, and an instance keeps `id` first, at every nested savepoint ([NUC 72](nuc-0072.md)). The order of graph nodes and edges that `model |> why` reflects is unchanged.

```
a = 5

if a > 5:
    throw 'INVALID_VALUE'
```

- Assigning `a = 6` throws; afterwards `a` is `5`.

### Optional colons on indented exception suites (Accepted NUC 46)

- Accepted [NUC 46](nuc-0046.md) allows `try` and a complete existing `catch`
  header to omit the suite colon independently, only before a genuine indent.
  Colon-bearing indented, inline, semicolon-separated and braced forms remain
  valid. The whole `Stmt::Try`, default `error` binding and runtime are shared.
- This is the paired executable reference entry
  `Nucleoid preserves catch bindings and mixed exception suite forms`,
  without its title comment. The inline pair keeps both colons; the two
  indented pairs demonstrate omission in each direction.

```
try: throw "INLINE"
catch issue: assert(issue, "INLINE")
try
    throw "PAREN"
catch (problem):
    assert(problem, "PAREN")
try:
    throw "DEFAULT"
catch
    assert(error, "DEFAULT")
```

- Complete parameter parsing precedes qualification. Default, ordinary-name
  and parenthesized-name headers retain their accepted meanings; no filters,
  catch expressions, multi-catch, `finally` or new scope/throw behavior.
- Existing lexer layout and `has_indented_body` decide whether a real body
  follows, before any layout is consumed. Blank/comment-only lines or a
  header-line semicolon do not suffice. Other header grammars are unchanged.
- The native REPL buffers a complete lexical bare `try` header, including a
  trailing comment, through its catch until blank-line commit or EOF. A
  standalone `catch`, literal/comment text, identifier prefix or malformed
  header does not start that buffer; committed errors are still reported.
- Savepoints restore failed-body state and pending work before recovery.
  Dependencies, rules, receivers, returns and reasoning remain the accepted
  behavior. Already implemented exceptions are baseline, not a pending NUC
  dependency. Exact grammar and errors are in the
  [root contract](../nucleoid.spec.md#colon-free-indented-exception-suites).
- Independent evaluation accepted all 611 paired cases: eight use fewer lexer
  tokens, 603 are unchanged, and none increased. All 2,763 protected assertions
  executed and all 50 explicit expected returns matched.

### Finally clauses

```
visits = []
def enter(room):
    try:
        if room == "vault":
            throw "LOCKED"
        return "open"
    catch reason:
        return reason
    finally:
        visits.push(room)
assert([enter("hall"), enter("vault")], ["open", "LOCKED"])
assert(visits, ["hall", "vault"])
visits.length
```

- This is the complete
  `Nucleoid runs finally clauses as Python, JavaScript and Java do` program
  in `tests/reference.md`, without its title and expected-return metadata;
  it returns `2`.
- [NUC 119](nuc-0119.md) adds the `finally` clause of Python, JavaScript,
  TypeScript, Java, Kotlin and C#: `finally:` and a suite, which runs
  however a complete `try`/`catch` statement ends. `finally` stays an
  ordinary name; the clause is the name and its colon at the start of the
  line after the catch suite, at the `try` statement's indentation.
- When the body or the catch suite completes, normally or by `return`, the
  `finally` suite runs and the statement then completes as that suite did,
  so `enter` returns `"open"` and `"LOCKED"` and records both rooms. A
  pending `return` keeps the value it computed.
- A failed body rolls back before the catch suite runs, as without the
  clause. A failed catch suite rolls back too, then the `finally` suite
  runs and the error propagates; when it leaves the statement, the enclosing
  rollback also undoes what the `finally` suite changed.
- A `return` in the `finally` suite replaces the pending result or error,
  and a failure of the `finally` suite propagates in its place, as in
  Python, JavaScript and Java. The catch parameter is not bound in the
  `finally` suite.
- `finally: NAME` before the end of its line stays the typed declaration of
  `finally`, a `finally` on the catch suite's own line or inside a call's
  parentheses keeps its `SyntaxError("Unexpected ':'")`, and `try` without
  `catch` still raises `SyntaxError("Expected 'catch' after 'try'")`.
- The native REPL buffers the clause with its `try` until a blank line; a
  blank line before `finally:` commits the statement first, as it does
  before a `catch`. See the
  [root contract](../nucleoid.spec.md#finally-clauses).

### Deferred suites

```
history = []
def unwind(value):
    defer:
        history.push(value * 10 + 1)
    defer:
        history.push(value * 10 + 2)
    return value
assert(unwind(0), 0)
assert(history, [2, 1])
assert(unwind(2), 2)
assert(history, [2, 1, 22, 21])
assert(unwind(-2), -2)
assert(history, [2, 1, 22, 21, -18, -19])
1
```

- This is the complete `Nucleoid unwinds deferred suites in reverse order`
  case in `tests/reference.md`, without its title and expected-return
  metadata; it returns `1`. The specification's
  [deferred-suite contract](../nucleoid.spec.md#deferred-suites) is authoritative.
- [NUC 147](nuc-0147.md) adds contextual `defer:` with a real indented
  suite. Reaching it registers work for exit of the current executable
  statement list, not necessarily the whole function. The program,
  branches, loop iterations, try/catch/finally and deferred bodies are
  separate lists; nested lists finish their cleanup before returning.
- Remaining work completes, returns or fails first. Registrations then run
  LIFO in the still-active parameter, loop, catch or receiver scope,
  reading exit-time values rather than capturing arguments or closures.
  A pending return keeps its computed value. A deferred return or failure
  replaces the pending outcome, but older registrations still run.
- A failed body rolls its state and queued work back before cleanup; a
  failed deferred suite rolls back before the next older one. These are
  NUC 119 savepoints, not snapshots of local bindings. Successful cleanup
  remains part of the enclosing transaction and rolls back if an error escapes.
- `defer` remains an ordinary name everywhere else. Typed `defer: NAME`,
  bare-name lines followed by blocks, calls, properties, keys and operator
  sections keep their old meaning. Inline/braced or layout-suppressed
  forms are not deferred suites. Ordinary `try` still requires a catch.
- The REPL's existing colon buffering holds a deferred suite until a blank
  line; cleanup belongs to that submitted program, not to the REPL session.
  No resource protocol, async operation or new loop-exit behavior is added.

### Python-style except clauses

```
def ratio(part, whole):
    try:
        if whole == 0:
            throw "EMPTY"
        return part / whole
    except Exception as reason:
        return reason
assert([ratio(3, 4), ratio(1, 0)], [0.75, "EMPTY"])
try:
    share = stock / 2
except Exception:
    share = 0
try:
    level = stock.reorder()
except:
    level = error
assert([share, level], [0, ReferenceError("stock is not defined")])
stock = 8
share
```

- This is the complete
  `Nucleoid reads Python except clauses as catch clauses` program in
  `tests/reference.md`, without its title and expected-return metadata; it
  returns `0`.
- [NUC 122](nuc-0122.md) reads Python's catch-all clause headers where a
  `catch` clause belongs: `except:` and `except Exception:` are exactly
  `catch:`, binding the error to `error`, and `except Exception as NAME:` is
  exactly `catch NAME:`. Each builds the same statement as its `catch`
  spelling, so rollback, the binding and its scope, `return`, nested `try`
  statements and a following `finally:` behave as they do with `catch`.
- The header takes its colon. `except`, `Exception` and `as` stay ordinary
  names, and every other header where `catch` belongs, such as `except e:`,
  `except ValueError:` or a colon-free `except Exception as e`, keeps
  `SyntaxError("Expected 'catch' after 'try'")`.
- Differences from Python: typed and filtered clauses, several clauses,
  `else:`, `except*` and `raise` are not added, and Nucleoid raises with
  `throw`. The bound value is the error's text, such as
  `"ReferenceError: stock is not defined"`, or the thrown value, not an
  exception object. `Exception` catches every error, since Nucleoid has no
  exits like `SystemExit` that Python's `Exception` leaves out, and an outer
  name that the clause's binder shadows keeps its value, where Python
  unbinds it. See the
  [root contract](../nucleoid.spec.md#python-style-except-clauses).

### Throw expressions

```
def inverse n => 1 / n if n else throw "no inverse of " + n
try: inverse(0) catch: [error, inverse(4)]
```

- This is the complete
  `Nucleoid throws from the else branch of an expression bodied function`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `["no inverse of 0", 0.25]`.
- [NUC 200](nuc-0200.md) lets `throw EXPR` stand as an operand: the right
  operand of `??`, `||` and `or`, either branch of `c ? a : b`, the
  alternate of `a if c else b`, and the body of a lambda or an
  expression-bodied function, wherever these stand. It raises exactly what
  the statement `throw EXPR` raises, with the same position, caught value
  and rollback, and only when its branch is taken, so `inverse(4)` returns
  `0.25`.
- The operand is the whole expression that follows, as for the statement:
  `n -> throw "x" if n <= 0 else n` always throws the value of the
  conditional, and `size = throw "x" if n <= 0 else n` keeps
  `SyntaxError("Unexpected keyword 'throw'")`, as every other position does,
  among them assignment values, `return` values, call arguments, list
  items, object values and `(throw x)`.
- Declarations and class-level rules that hold a throw expression stay live
  and roll back the changes and constructions that reach it. Only an input
  that the accepted parser and its later runs reject is read with throw
  expressions, so a juxtaposed `r = a ?? b throw "c"` still ends in a throw
  statement, and mustache groups keep their text. See the
  [root contract](../nucleoid.spec.md#throw-expressions).

### Bare rethrow in catch clauses

```
def charge(prices):
    try:
        return prices.reduce((sum, price) -> sum + price, 0) * rate
    catch e:
        if e.startsWith("ReferenceError"):
            return 0
        throw
assert(charge([4, 6]), 0)
rate = 2
assert(charge([4, 6]), 20)
try: charge("none") catch: [error, charge([1])]
```

- This is the complete
  `Nucleoid re-raises a caught error unchanged with a bare throw` program
  in `tests/reference.md`, without its title and expected-return metadata;
  it returns `["TypeError: none.reduce is not a function", 2]`.
- [NUC 270](nuc-0270.md) reads `throw` followed by the end of a statement
  as a bare throw in the body of a catch clause, under every `catch` and
  `except` header and in the blocks, loops, `try` statements, `together:`,
  `suppose` and `defer:` suites nested there. It raises the error that the
  innermost running clause caught, unchanged: the same kind, message,
  thrown value and error trace, so the `TypeError` of `"none".reduce`
  leaves `charge` as a `TypeError`, where `throw e` would throw its text
  as a thrown value without the trace.
- The bodies of functions, lambdas, methods and classes defined in a
  clause, and the clause's own `finally:` suite, keep the accepted
  `SyntaxError`, as a bare `throw` does at the top level and as an
  expression. An `if` that a clause files raises that clause's error while
  the clause runs; when it runs again later, it raises the error of the
  clause that runs then, or `TypeError("No caught error to rethrow")` when
  none does. See the
  [root contract](../nucleoid.spec.md#bare-rethrow-in-catch-clauses).

Full detail: [NUC 9](nuc-0009.md), [NUC 46](nuc-0046.md), [NUC 119](nuc-0119.md), [NUC 122](nuc-0122.md), [NUC 147](nuc-0147.md), [NUC 200](nuc-0200.md), [NUC 270](nuc-0270.md).

---

## 11. Built-in Objects

- Built-in calls participate in the dependency graph like any other expression.
- Mutating a list re-evaluates its dependents.
- `push`, `pop`, `shift` and, under [NUC 58](nuc-0058.md), `sort` change a
  writable list receiver in place; see
  [In-place list sorting](#in-place-list-sorting).
- `Math.max` and `Math.min` propagate `NaN`, including when an argument cannot be coerced to a number.
- The [NUC 137 candidate](nuc-0137.md) adds `Math.fabs(value)` as exactly
  the existing `Math.abs(value)` operation, preserving intrinsic coercion,
  the supplied-Undefined gate and all accepted call behavior. See the
  [absolute-value alias](#floating-point-absolute-value-alias).
- [NUC 163](nuc-0163.md) adds only case-sensitive
  `Math.Ceiling(value)` as exactly the existing `Math.ceil(value)` operation,
  wherever existing call resolution reaches native Math, including stored
  native namespace references. All supplied expressions still evaluate once
  left to right, with strict errors even after Undefined; the top-level
  supplied-Undefined gate includes ignored extras before intrinsic conversion
  of the first value only. Omission gives NaN; coercions, infinities, NaN and
  signed-zero behavior, dependencies, null deferral, class rules and rollback
  stay unchanged. Ordinary/shadowed receivers and native method-value reads
  keep their behavior. No .NET overloads or other Pascal-case names are added.
  See the [ceiling alias contract](../nucleoid.spec.md#ceiling-method-alias).
- [NUC 165](nuc-0165.md) adds only case-sensitive
  `Math.Sin(value)` as an optional C#-style spelling of `Math.sin(value)`.
  Both use the existing sine operation in radians, with identical intrinsic
  first-argument conversion and numeric bits. Every supplied expression
  still evaluates once left to right, including effects and strict errors
  after Undefined; any supplied top-level Undefined, including ignored
  extras, gates before conversion. Omission gives NaN; extras are not
  converted. Native namespace references, ordinary/shadowed receivers,
  non-callable method-value reads, dependencies, null/parameter deferral,
  class rules, deletion/recovery and rollback keep their behavior. This adds
  no other alias, grammar rule, algorithm or .NET numeric/type semantics.
  See the [sine alias contract](../nucleoid.spec.md#sine-method-alias).
- The [NUC 100 candidate](nuc-0100.md) adds only unshadowed static
  `Math.cot(value)`, exactly `1 / Math.tan(value)` with radians as input.
  After the existing any-supplied-Undefined gate and intrinsic first-input
  conversion, compute exactly `1.0 / first.tan()`, not cosine divided by sine
  or a rearranged formula. Omission yields numeric NaN; signed-zero inputs
  yield the corresponding reciprocal infinities. All extras still evaluate
  once left to right and retain reads, dependencies and errors without numeric
  conversion. Live-input/parameter deferral, shadowing, ordinary `.cot`
  members, unsupported `Math.cot` value reads and rollback stay unchanged.
  See the [cotangent contract](../nucleoid.spec.md#reactive-cotangent),
  `Nucleoid preserves cotangent argument dependencies` in `tests/reference.md`,
  and the [direction example](examples.md#reactive-cotangent).
- [NUC 138](nuc-0138.md) adds only native static `Math.sec(value)`, exactly
  `1 / Math.cos(value)` in radians, preserving cosine rounding followed by
  reciprocal rounding, not a pole shortcut. Both zero signs yield positive
  `1`; omission gives NaN. The supplied top-level-Undefined gate, intrinsic
  first-input conversion, eager extras, dependencies, deferral, shadowing and
  rollback remain unchanged.
  See the [secant contract](../nucleoid.spec.md#reactive-secant) and the
  [argument-dependency case](#reactive-secant-argument-dependencies).
- The [NUC 141](nuc-0141.md) adds only native static
  `Math.csc(value)`, exactly `1 / Math.sin(value)` in radians: intrinsic
  first-value conversion, rounded sine, then reciprocal. Both zero signs
  retain their signed infinities; omission gives NaN, and values near PI
  use the actual sine, without pole shortcuts. The top-level-Undefined gate,
  eager ignored extras, dependency subscriptions, live-null/parameter
  deferral, shadowing, captured values, frames and rollback are unchanged.
  Native method-value reads remain Undefined/non-callable; no global alias,
  receiver method, syntax, configuration or aggregate dispatch is added.
  See the [cosecant contract](../nucleoid.spec.md#reactive-cosecant) and the
  [argument-dependency case](#reactive-cosecant-argument-dependencies).
- [NUC 142](nuc-0142.md) adds only native static
  `Math.copySign(value, sign)`: intrinsically convert the first two values,
  retain the first magnitude and copy the second sign bit. A converted NaN
  sign, including omission, gives numeric NaN; a NaN magnitude stays NaN
  without payload/sign promises. Non-NaNs retain exact magnitude bits and
  the sign of either zero or infinity, without arithmetic rescaling.
  The top-level-Undefined gate includes ignored extras, whose effects,
  strict errors, reads and subscriptions remain eager. Literal-null coercion
  does not override live/parameter-null deferral; shadowing, captured values,
  frames, independent class rules, deletion/recovery and rollback stay
  ordinary. Native value reads remain Undefined/non-callable; no alias,
  receiver/aggregate dispatch or syntax is added. See the
  [sign-copying contract](../nucleoid.spec.md#reactive-sign-copying).

- [NUC 143](nuc-0143.md) adds only native static
  `Math.square(value)`: intrinsically convert the first value and multiply
  that converted value by itself with ordinary `f64` multiplication.
  It does not lower to exponentiation or call shadowable helpers.
  Either zero sign produces positive zero; subnormals, underflow, overflow
  and infinities follow multiplication, while NaNs match by classification.
  Omission gives numeric NaN. The supplied top-level-Undefined gate includes
  numerically ignored extras, whose effects, errors, reads and subscriptions
  remain eager and once-only, left to right. Live-input/parameter-null
  deferral, shadowing, captured values/classes, ordinary AST/graph source,
  frames, independent class rules, deletion/recovery and existing rollback
  behavior stay unchanged. Native `Math.square` property reads remain
  Undefined/non-callable; no alias, receiver/aggregate dispatch or syntax
  is added. See the [squaring contract](../nucleoid.spec.md#reactive-squaring).

- The [NUC 146 candidate](nuc-0146.md) adds only native static
  `Math.cube(value)`: intrinsically convert the first value, multiply it by
  itself, then multiply that square by the same converted value, with two
  separate ordinary `f64` multiplications. This is not an exponentiation
  alias: retain ordered rounding, negative signs, signed-zero underflow and
  overflow/nonfinite classification; NaN payload/sign is not promised.
  Omission gives numeric NaN. All arguments still evaluate once, left to
  right, even after Undefined; ignored extras are not converted and retain
  their reads, effects, errors and subscriptions. The top-level-Undefined
  gate, live/parameter-null deferral, shadowing, observation, captures,
  independent class rules, frames, deletion/recovery and existing rollback
  remain unchanged. Native method-value reads stay Undefined/non-callable.
  No aliases, receiver methods or syntax are added. See the
  [cubing contract](../nucleoid.spec.md#reactive-cubing).

- [NUC 159](nuc-0159.md) adds native static `Math.hypot(value, ...)`, the
  square root of the sum of the squares of its arguments: the length of a
  vector from its components, or the distance between two points from the
  differences of their coordinates. It takes any number of arguments, and
  `Math.hypot()` is `0`. The arguments evaluate once, left to right, the
  supplied-Undefined gate applies, and every argument then converts as the
  arguments of `Math.max` do, none ignored. An infinite argument gives
  `Infinity`, even beside NaN; otherwise a NaN gives NaN. Signs do not
  matter, so `Math.hypot(-7)` is `7` and `Math.hypot(-0)` is `0`. While the
  largest magnitude lies between 2^-450 and 2^450, the result is exactly
  `Math.sqrt(a * a + b * b + ...)`, exact for every integer Pythagorean
  tuple; outside that range the arguments are scaled by a power of two
  first, so `Math.hypot(1e200, 1e200)` stays finite and
  `Math.hypot(3e-200, 4e-200)` is `5e-200`. Dependencies, live-null
  deferral and rollback are those of every Math call, and native
  `Math.hypot` value reads stay Undefined. No alias, receiver method or
  syntax is added. See the
  [hypotenuse contract](../nucleoid.spec.md#reactive-hypotenuse).

- [NUC 233](nuc-0233.md) adds native static `Math.gcd(value, ...)` and
  `Math.lcm(value, ...)`, the greatest common divisor and the least common
  multiple of their arguments, as Python's `math.gcd` and `math.lcm`
  compute them for integers. Both take any number of arguments, and
  `Math.gcd()` is `0` and `Math.lcm()` is `1`. The arguments evaluate
  once, left to right, the supplied-Undefined gate applies, and every
  argument then converts as the arguments of `Math.max` do, none ignored.
  A NaN, infinite or fractional argument gives NaN, whatever the others
  are. Signs do not matter, so `Math.gcd(-4, 6)` is `2` and
  `Math.lcm(-4, 6)` is `12`; a zero argument makes `Math.lcm` `0`, and
  neither result is ever `-0`. `Math.gcd` is exact for every integer,
  however large, and `Math.lcm` is exact below 2^53; beyond that each of
  its multiplications rounds as IEEE multiplication does, so the result
  can depend on the order of the arguments, up to `Infinity`.
  Dependencies, live-null deferral and rollback are those of every Math
  call, and native `Math.gcd` and `Math.lcm` value reads stay Undefined.
  No alias, receiver method or syntax is added. See the
  [common divisors and multiples contract](../nucleoid.spec.md#reactive-common-divisors-and-multiples).

- [NUC 236](nuc-0236.md) adds native static `Math.sinh(value)`,
  `Math.cosh(value)` and `Math.tanh(value)`, the hyperbolic sine, cosine
  and tangent, and their inverses `Math.asinh(value)`, `Math.acosh(value)`
  and `Math.atanh(value)`, as JavaScript's `Math`, Python's `math` and C's
  `<math.h>` name them. Each takes one argument: the arguments evaluate
  once, left to right, the supplied-Undefined gate applies, and the first
  argument then converts as that of `Math.sin` does; a call without one
  is NaN. Results at zeros, infinities and the edges of the domains are
  JavaScript's: `Math.acosh` is NaN below `1` and `Math.atanh` outside
  `-1` to `1`, `Math.atanh(1)` is `Infinity`, `Math.tanh` of an infinity
  is `1` or `-1`, and `Math.sinh` and `Math.cosh` overflow to an infinity
  once the magnitude of the argument passes about `710.4758600739439`.
  `Math.sinh`, `Math.tanh`, `Math.asinh` and `Math.atanh` keep the sign
  of zero and give exactly opposite results for opposite arguments, and
  `Math.cosh` the same result; other results can differ between platforms
  in the last digit. Dependencies, live-null deferral and rollback are
  those of every Math call, and native value reads such as `Math.sinh`
  stay Undefined. No alias, receiver method or syntax is added. See the
  [hyperbolic functions contract](../nucleoid.spec.md#reactive-hyperbolic-functions).

- [NUC 246](nuc-0246.md) adds native static
  `Math.floorMod(dividend, divisor)`, the floored modulo, as Python's `%`,
  Java's `Math.floorMod` and Kotlin's `mod` compute it: a nonzero result
  has the sign of the divisor, so `Math.floorMod(-1, 3)` is `2` and
  `Math.floorMod(7, -3)` is `-2`, while `%` keeps the sign of the
  dividend. The arguments evaluate once, left to right, the
  supplied-Undefined gate applies, and the first two arguments then
  convert as those of `Math.copySign` do; the others are ignored. A zero
  divisor, a NaN argument or an infinite dividend gives NaN, a zero result
  has the sign of the divisor, and an infinite divisor returns a dividend
  of its sign unchanged and gives itself for one of the opposite sign.
  Dependencies, live-null deferral and rollback are those of every Math
  call, and native `Math.floorMod` value reads stay Undefined. No alias,
  receiver method or syntax is added. See the
  [floored modulo contract](../nucleoid.spec.md#reactive-floored-modulo).

- [NUC 262](nuc-0262.md) adds native static `Math.log1p(x)` for the
  natural logarithm of `1 + x` and `Math.expm1(x)` for the exponential
  of `x` minus one. Both retain tiny changes of either sign and preserve
  signed zero. `Math.log1p(-1)` is `-Infinity`; smaller inputs give
  `NaN`. `Math.expm1(-1 / 0)` is `-1`; positive overflow gives
  `Infinity`. Both propagate `NaN` and positive infinity.
  Arguments evaluate left to right. An Undefined argument, even an
  extra, makes the call Undefined. Otherwise only the first converts
  as for `Math.log`, with `NaN` for omission. Declarations track reads
  in all arguments. Native method names read without a call remain
  Undefined. See the
  [near-zero contract](../nucleoid.spec.md#reactive-logarithms-and-exponentials-near-zero).

### Reactive hypotenuse

```
velocity = {x: -3, y: 4, z: 12}
speed = Math.hypot(velocity.x, velocity.y, velocity.z)
dx = 5
dy = -12
ground = Math.hypot(dx, dy)
assert([speed, ground], [13, 13])
velocity.x = 6
dx = -9
assert([speed, ground], [14, 15])
speed + ground
```

- This is the complete `Nucleoid keeps Euclidean lengths live with Math.hypot`
  program in `tests/reference.md`, without title or expected-return metadata;
  its expected return is `29`.

### Reactive common divisors and multiples

```
class Gear
$Gear.cycle = Math.lcm($Gear.teeth, 12)
small = Gear(teeth=8)
large = Gear(teeth=18)
train = Math.lcm(small.cycle, large.cycle)
assert: [small.cycle, large.cycle, train], [24, 36, 72]
large.teeth = 15
[large.cycle, train]
```

- This is the complete `Nucleoid keeps common multiples of gears live with Math.lcm`
  program in `tests/reference.md`, without title or expected-return metadata;
  its expected return is `[60,120]`.
- Each gear's class-level rule keeps the number of teeth after which it
  meets a 12-tooth driver at its first contact again, and `train` is the
  least common multiple of the two gears' cycles, after which the whole
  train returns to its first contact. Changing a gear's teeth
  re-evaluates its cycle and `train`.

### Reactive hyperbolic functions

```
class Neuron
$Neuron.output = Math.tanh($Neuron.weight * $Neuron.input)
a = Neuron(weight=3, input=0)
b = Neuron(weight=-3, input=10)
out = Math.round(Math.tanh(a.output - b.output) * 100)
assert: [a.output, b.output, out], [0, -1, 76]
a.input = 10
[a.output, b.output, out]
```

- This is the complete `Nucleoid keeps the activation of every neuron live with Math.tanh`
  program in `tests/reference.md`, without title or expected-return metadata;
  its expected return is `[1,-1,96]`.
- Each neuron's class-level rule keeps its output, the hyperbolic tangent
  of its weighted input, between `-1` and `1`, and `out` keeps the tangent
  of the difference of the two outputs as a percentage. Raising `a`'s
  input to 10 saturates its output at `1`, which re-evaluates `out`.

### Reactive floored modulo

```
class Dancer
round = 5
$Dancer.spot = Math.floorMod($Dancer.start - round, Dancer.length)
lead = Dancer(start=0)
Dancer(start=1)
Dancer(start=2)
assert: lead.spot, 1
Dancer(start=3)
Dancer.map(d -> d.spot)
```

- This is the complete `Nucleoid keeps the place of every dancer in a circle live with Math.floorMod`
  program in `tests/reference.md`, without title or expected-return metadata;
  its expected return is `[3,0,1,2]`.
- Each dancer's class-level rule keeps its spot in the circle, its
  starting place moved `round` places back, wrapped by the number of
  dancers. Every new dancer changes `Dancer.length`, which re-evaluates
  the spot of every dancer: the lead moves from spot 1 to spot 3.

### Reactive logarithms and exponentials near zero

```
rate = 0.1
points = Math.round(10000 * Math.log1p(rate))
assert(points, 953)
rate = -0.2
assert(points, -2231)
1
```

- `Math.log1p converts a changing rate to logarithmic basis points`
  in `tests/reference.md` returns `1`. The declaration expresses the
  logarithmic rate in units of one ten-thousandth. A gain of 10% gives
  953 units and a loss of 20% gives −2231.

### Reactive cubing argument dependencies

```
probe = {input: 2, extra: 7}
offset = 1
observed = Math.cube(probe.input + offset, probe.extra)
assert(observed, 27)
probe.input = 3
assert(observed, 64)
delete probe.extra
assert(observed, null)
probe.extra = 0
assert(observed, 64)
offset = -2
assert(observed, 1)
probe.input = -1
assert(observed, -27)
1
```

- This is the complete `Nucleoid preserves cubing argument dependencies`
  program in `tests/reference.md`, without title or expected-return metadata;
  its expected return is `1`.

### Reactive squaring argument dependencies

```
probe = {amplitude: 3, extra: 7}
offset = 2
squared = Math.square(probe.amplitude + offset, probe.extra)
assert(squared, 25)
probe.amplitude = -4
assert(squared, 4)
delete probe.extra
assert(squared, undefined)
probe.extra = 9
assert(squared, 4)
offset = 1
assert(squared, 9)
probe.extra = Number.NaN
assert(squared, 9)
1
```

- This is the complete `Nucleoid preserves squaring argument dependencies`
  program in `tests/reference.md`, without title or expected-return metadata;
  its expected return is `1`.

### Reactive sign copying argument dependencies

```
magnitude = 3
direction = -1
gate = 1
copied = Math.copySign(magnitude, direction, gate)
assert(copied, -3)
direction = 1
assert(copied, 3)
gate = 2
assert(copied, 3)
delete gate
assert(copied, undefined)
gate = 3
assert(copied, 3)
direction = -1
assert(copied, -3)
1
```

- This is the complete new executable reference program, with its title and
  expected-return metadata omitted; its expected return is `1`.

- Accepted [NUC 56](nuc-0056.md) adds only static `Math.exp2(value)`, computing
  exactly the accepted `Math.pow(2, value)` host powf operation after intrinsic
  first-input conversion and the existing supplied-Undefined gate. The
  [base-two contract](../nucleoid.spec.md#reactive-base-two-exponentiation)
  defines numeric equivalence, ignored extras and inherited reactive behavior.
- The [NUC 50 candidate](nuc-0050.md) adds only static
  `Math.toRadians(value)`: intrinsically convert the first input, compute
  `factor = PI / 180.0`, then multiply by that factor, never multiply by PI
  before division. The [degree-conversion contract](../nucleoid.spec.md#reactive-degree-to-radian-conversion)
  defines numeric bits, omission, ignored extras and inherited call behavior.
- [NUC 21](nuc-0021.md) specifies static `Math.clamp(value, lower, upper)`;
  its proposal header records its status.
- Numeric clamping is exactly the ordered `Math.min(Math.max(value, lower), upper)`
  after existing numeric coercion, not range validation: reversed bounds yield
  the upper bound, equal bounds and infinities retain that composition's result,
  and signed zeros follow the same ordered min/max folds.
- Numbers, literal `null`, booleans, trimmed numeric strings, empty/singleton
  lists and dates retain their existing conversions; nonnumeric conversions
  and numeric `NaN` in any of the first three positions yield numeric `NaN`.
- Each omitted first/second/third argument supplies numeric `NaN`. Extra values
  are ignored numerically, but every argument expression is evaluated left to
  right and its reads remain dependencies.
- Any supplied `Undefined` value, including an extra, defers the Math call;
  a dependent assignment stores `null` until the missing property is defined.
  Existing live-null assignment handling is also unchanged; literal `null`
  still coerces numerically to zero.
- Strict unknown identifiers still throw `ReferenceError("<name> is not defined")`
  before dispatch. Existing transaction rollback and recovery remain intact.
- Static namespace shadowing and ordinary `.Math` members are unchanged;
  `Math.clamp` read as a value stays unsupported/undefined, not a callable reference.
- This capability adds no bounds error, type enforcement or grammar change;
  other Math functions/constants and their exact errors are unchanged.
- [NUC 22](nuc-0022.md) specifies static `Math.lerp(start, end, weight)`;
  its proposal header records its status.
- Interpolation intrinsically converts the first three values numerically, then
  computes `delta = end - start`, `scaled = delta * weight`, `start + scaled`,
  using exactly those ordinary `f64` operations in order. It does not call a
  shadowable `Number()` function or concatenate strings.
- Weights below zero or above one extrapolate: there is no weight clamping,
  endpoint validation/reordering, midpoint/endpoint shortcut, fused operation,
  higher precision or alternative weighted formula.
- Equal/reversed endpoints, overflow, cancellation, infinities, numeric `NaN`
  in any position and signed zeros follow that ordered arithmetic. In particular,
  `0 + Infinity * 0` and `Infinity - Infinity` yield numeric `NaN`, not endpoints.
- The existing numeric conversions above apply, including literal `null` as zero,
  booleans, trimmed strings, empty/singleton lists and millisecond dates.
  Nonnumeric conversion yields numeric `NaN`, not a new type error.
- Every omitted first/second/third interpolation input supplies numeric `NaN`.
  Extras are ignored numerically, but all supplied expressions run exactly once
  left to right and all reads remain dependencies.
- The unchanged any-`Undefined` Math gate includes extras. Live-null and
  deferred-read assignment handling, class/property recovery, strict argument
  errors and transactional rollback take precedence as before.
- Static `Math` shadowing and ordinary `.Math` members retain their existing
  resolution. `Math.lerp` read as a value is unsupported/undefined, not a
  first-class callable or alias; no `Number` lookup dependency is introduced.
- `Math.clamp`, `min`, `max`, `round`, other Math members, syntax and public
  representations are unchanged. Unknown static methods and `Math.random()`
  retain their exact inherited errors and existing pre-dispatch undefined gate.
- [NUC 23](nuc-0023.md) specifies static `Math.saturate(value)` as exactly
  ordered `Math.clamp(value, 0, 1)`,
  through the existing maximum fold followed by the existing minimum fold.
- Convert the first value intrinsically with `Value::to_number`, using numeric
  `NaN` when omitted; do not call or track shadowable `Number` or `Math.clamp`.
- The existing numeric conversions, numeric `NaN`, infinities, subnormal
  values and signed-zero bits retain that composition's behavior, without
  host `f64::clamp`, input validation or endpoint shortcuts.
- Every supplied expression runs once left to right, including numerically
  ignored extras; their reads, effects and the any-`Undefined` gate remain.
- Literal-null conversion does not override live-null/deferred assignments.
  Class rules, deletion/recovery, strict errors and rollback remain unchanged.
- Static `Math` shadowing and ordinary `.Math` members retain their lookup.
  `Math.saturate` read as a value remains unsupported/undefined, not callable.
- All other Math members, accepted syntax and public representations stay
  unchanged.
- Accepted [NUC 33](nuc-0033.md) defines only static
  `Math.smoothstep(lower, upper, value)`. Bounds precede the value; this is
  deliberately not `Math.clamp`'s value/lower/upper order.
- After the existing any-supplied-`Undefined` gate, intrinsically convert lower,
  upper and value, in order, with `Value::to_number`; each omission is numeric
  `NaN`. Do not convert unused extras or invoke/track shadowable `Number` or
  `Math.saturate`.
- Compute `numerator = value - lower`, `denominator = upper - lower`,
  `normalize = numerator / denominator`, then clamp with the existing maximum
  fold followed by minimum against numeric zero and one.
- With that `t`, compute separate `square = t * t`, `scaled = 2.0 * t`,
  `falloff = 3.0 - scaled`, then `square * falloff`. Do not fuse, reorder,
  shortcut endpoints, clamp the polynomial afterward or validate ranges.
- Equal/reversed bounds, infinities, overflow, subnormals and signed zeros
  follow the accepted normalization and cubic composition. Expected numeric
  `NaN` uses classification; non-NaN bits, including zero bits, match the host
  composition rather than a portable sign promise.
- Literal `null` converts to zero intrinsically without overriding live-null
  or parameter/deferred assignment handling. Other nonnumeric conversions
  yield numeric `NaN`, not new type errors.
- Every provided expression, including extras, runs exactly once left to right;
  effects, reads and dependencies remain. A supplied `Undefined`, even an extra,
  defers before conversion; strict later unknown identifiers still throw.
- Namespace/local shadowing, ordinary `.Math` members, wrappers, methods,
  initializers, class rules, property deletion/recovery and rollback are
  unchanged. No first-class `Math.smoothstep` alias or new lookup is added.
- The intrinsic reuses the private numeric clamp without calling public Math
  methods. All other Math behavior, accepted syntax, APIs and inherited
  scope/resource boundaries remain unchanged.

| Object | Members |
| --- | --- |
| `Object` | `Object()` -- a plain object, not an instance of any type; `Object.keys(object)`, `Object.values(object)` and `Object.entries(object)`, the names, the values and the `[name, value]` lists of an object's entries ([NUC 268](nuc-0268.md)) |
| `Boolean` | `Boolean(value)`; instance `toString()`, `ToString()` and `to_string()`, exactly `String(value)` ([NUC 219](nuc-0219.md)); instance `equals(other)` and `Equals(other)`, exactly `value === other` ([NUC 261](nuc-0261.md)) |
| `Number` | `Number.MAX_INTEGER`; instance `toString()`, `ToString()` and `to_string()`, exactly `String(number)` ([NUC 219](nuc-0219.md)); instance `equals(other)` and `Equals(other)`, exactly `number === other` ([NUC 261](nuc-0261.md)); instance `coerceIn(lower, upper)`, `coerceAtLeast(lower)` and `coerceAtMost(upper)`, exactly `Math.clamp(number, lower, upper)`, `Math.max(number, lower)` and `Math.min(number, upper)` ([NUC 266](nuc-0266.md)); instance `toFixed(digits)`, the text of the number with exactly `digits` digits after the decimal point ([NUC 285](nuc-0285.md)) |
| `Math` | `pow`, `sqrt`, `floor`, `round`, `max`, `min`, `clamp` ([NUC 21](nuc-0021.md)), `lerp` ([NUC 22](nuc-0022.md)), `saturate` ([NUC 23](nuc-0023.md)), `smoothstep(lower, upper, value)` (accepted [NUC 33](nuc-0033.md)), `smootherstep(lower, upper, value)` (accepted [NUC 35](nuc-0035.md)), `remap(start, end, targetStart, targetEnd, value)` (accepted [NUC 39](nuc-0039.md)), `copySign(value, sign)` ([NUC 142](nuc-0142.md)), `hypot(value, ...)` ([NUC 159](nuc-0159.md)) |
| `String` | `String.fromCharCode`; instance `charAt`, `length`, `lower`, `trim` and `strip`, their C# alias `Trim()` ([NUC 160](nuc-0160.md)), the one-sided trims `trimStart()` and `trimEnd()` ([NUC 253](nuc-0253.md)), `replace`, `replaceAll` (accepted [NUC 42](nuc-0042.md)), `indexOf` and `find` for the first match, `lastIndexOf` for the last ([NUC 272](nuc-0272.md)), `countMatches(needle)` for the number of matches that `replaceAll` would replace ([NUC 275](nuc-0275.md)), `repeat`, `split`, `padStart` and `padEnd` ([NUC 111](nuc-0111.md)), their padding aliases `rjust` and `PadLeft` of `padStart` and `ljust` and `PadRight` of `padEnd` ([NUC 157](nuc-0157.md)), Python's `startswith`, `endswith` and `join(items)`, with the separator as the receiver ([NUC 110](nuc-0110.md)), Rust's `starts_with(prefix)` and `ends_with(suffix)` ([NUC 132](nuc-0132.md)), Swift's `hasPrefix(prefix)` and `hasSuffix(suffix)` ([NUC 186](nuc-0186.md)), the size and emptiness methods `length()`, `size()`, `len()`, `isEmpty()`, `is_empty()` and `isNotEmpty()` ([NUC 116](nuc-0116.md)), the case conversion aliases `uppercase()`, `to_uppercase()` and `uppercased()` of `toUpperCase()`, and `lowercase()`, `to_lowercase()` and `lowercased()` of `toLowerCase()` ([NUC 118](nuc-0118.md)), the reversals `reverse()` and `reversed()`, exactly `text[::-1]` ([NUC 131](nuc-0131.md)), the character lists `chars()`, `toCharArray()` and `ToCharArray()`, exactly `text.split("")` without an argument ([NUC 225](nuc-0225.md)), and the conversions `toString()`, `ToString()` and `to_string()`, exactly `String(text)` ([NUC 219](nuc-0219.md)); the equality aliases `equals(other)` and `Equals(other)`, exactly `text === other` ([NUC 261](nuc-0261.md)) |
| `Date` | `Date()`, `Date(string)`, `Date(number)`, `Date.now()`, `Date.parse()`; instance `getTime`, `getYear`, `toDateString` |
| `List` | `push`, `pop`, `filter`, `map`, their Ruby aliases `select` and `collect` ([NUC 134](nuc-0134.md)), `flatMap` (accepted [NUC 41](nuc-0041.md)), `flat` ([NUC 103](nuc-0103.md)), `reduce`, `find`, `some`, `every`, `slice`, `reverse` (a new list in reverse order), `sort` (in place, [NUC 58](nuc-0058.md)), `join`, `length`, and the queries `at`, `includes`, `indexOf`, `lastIndexOf`, `findIndex`, `findLast`, `findLastIndex` and `concat` ([NUC 61](nuc-0061.md)), `sum` ([NUC 68](nuc-0068.md)), `max` and `min` ([NUC 69](nuc-0069.md)), `distinct` ([NUC 71](nuc-0071.md)), `count(predicate)` ([NUC 73](nuc-0073.md)), `mode` ([NUC 75](nuc-0075.md)), `maxBy` and `minBy` ([NUC 77](nuc-0077.md)), `average` ([NUC 80](nuc-0080.md)), `median` ([NUC 84](nuc-0084.md)), `sortBy` ([NUC 105](nuc-0105.md)), `partition` ([NUC 108](nuc-0108.md)), `clusters` ([NUC 291](nuc-0291.md)), `product` ([NUC 114](nuc-0114.md)), `variance` and `stdev` ([NUC 123](nuc-0123.md)), `quantile` ([NUC 124](nuc-0124.md)), `zip(other)` and `zip(other, combine)` ([NUC 129](nuc-0129.md)), `chunk(size)` ([NUC 184](nuc-0184.md)), `transpose()` ([NUC 190](nuc-0190.md)), `windows(size)` ([NUC 192](nuc-0192.md)), `repeat(count)` ([NUC 197](nuc-0197.md)), `cumsum()` and `cumsum(selector)` ([NUC 208](nuc-0208.md)), `takeWhile(predicate)` and `dropWhile(predicate)` ([NUC 209](nuc-0209.md)), `rotateLeft(count)` and `rotateRight(count)` ([NUC 211](nuc-0211.md)), the size and emptiness aliases `size()`, `len()`, `isEmpty()`, `is_empty()` and `isNotEmpty()` ([NUC 116](nuc-0116.md)), the first and last element aliases `first()`, `last()`, `first(predicate)` and `last(predicate)` ([NUC 117](nuc-0117.md)), the reversal aliases `reversed()` and `toReversed()` of `reverse()` ([NUC 131](nuc-0131.md)), the Swift alias `allSatisfy(predicate)` of `every(predicate)` ([NUC 186](nuc-0186.md)), the copy aliases `copy()`, `toList()`, `to_vec()` and `clone()` of `slice()` ([NUC 193](nuc-0193.md)), the C# LINQ aliases `Where`, `Select`, `SelectMany`, `All`, `Any`, `Count`, `Sum`, `Min`, `Max`, `Average`, `First`, `Last`, `Distinct` and `Contains` of `filter`, `map`, `flatMap`, `every`, `isNotEmpty()` or `some`, `size()` or `count`, and the queries of the same lowercase names ([NUC 212](nuc-0212.md)), the C# List aliases `Find`, `FindLast`, `FindIndex` and `FindLastIndex` of the queries of the same lowercase names, `FindAll` of `filter`, `ConvertAll` of `map`, `Exists` of `some`, `TrueForAll` of `every`, and `IndexOf` and `LastIndexOf` of `indexOf` and `lastIndexOf` with one argument ([NUC 213](nuc-0213.md)), the Kotlin list aliases `indexOfFirst` and `indexOfLast` of `findIndex` and `findLastIndex`, `joinToString` of `join` with one argument and `subList` of `slice` with two arguments ([NUC 214](nuc-0214.md)), the string conversion aliases `toString()`, `ToString()` and `to_string()`, exactly `String(list)` without an argument ([NUC 219](nuc-0219.md)), the Ruby enumerable aliases `flat_map`, `max_by`, `min_by`, `sort_by`, `find_index`, `uniq` and `detect` of `flatMap`, `maxBy`, `minBy`, `sortBy`, `findIndex`, `distinct` and `find` ([NUC 220](nuc-0220.md)), the NumPy and pandas aliases `mean`, `prod` and `unique` of `average`, `product` and `distinct` ([NUC 239](nuc-0239.md)), and the Kotlin aggregate aliases `sumOf`, `maxOf` and `minOf` of `sum`, `max` and `min` ([NUC 183](nuc-0183.md)); `sum`, `max`, `min` and `mode` also read as `sum of list` ([NUC 75](nuc-0075.md) revision 2); the equality aliases `equals(other)` and `Equals(other)`, exactly `list === other` ([NUC 261](nuc-0261.md)) |
| `Class` | the global list of declared types; `Class.length` |

```
prices = [10, 20, 30]
rate = 2
doubled = prices.map(p => p * rate)
```

- `doubled[2]` is `60`; after `rate = 3`, `90`; after `prices.push(40)`, `doubled[3]` is `120`.

- Class lists support the same functions and depend on the population. Ranges such as `Task[1:]` slice them, stepped slices such as `Task[::2]` stride them ([NUC 125](nuc-0125.md)), and `Task.list()` or `Task.all()` returns one as a list.

```
open = Task.filter(t => not t.done).length
```

- `all t in Task: t.done`, its spelling `every t in Task: t.done`, and `any t in Task: t.done` state the claims of `every` and `some` directly, and they nest; see [Quantifiers](#quantifiers).

- Regular expressions support `.test(...)` and may be used in any condition.

### Reactive literal string replacement

- Accepted [NUC 42](nuc-0042.md) adds the string-instance method
  `replaceAll(search, replacement)`, without changing accepted syntax.
- Replace literal, non-overlapping matches left to right; replacement strings
  have no regex, dollar or backslash expansion. Return a new string.
- Empty search visits Unicode scalar boundaries, including start/end; an empty
  receiver has one boundary. Existing indexing and empty `split` use the same
  scalar model, not UTF-16 units.
- Snapshot the receiver before arguments; evaluate every supplied expression
  once left to right, including extras. Then coerce the first two values as
  `replace` does; omissions spell `"undefined"`.
- Default/literal values do not imply binding reads. Actual null/undefined
  reads keep inherited deferred assignment behavior, dependencies, skipped
  arguments on nullish receivers and recovery. No simulated reads are added.
- Global/property/class rules, ordinary scopes/noncapture, frozen/live functions,
  `.value`, transactional rollback and source positions remain unchanged.
- Checked output sizing or failed output reservation raises
  `TypeError("Replaced string is too large")`, without an arbitrary cap.
- Existing `replace` stays first-only; `split`, `join` and custom functions,
  properties or instance methods named `replaceAll` retain their old behavior.
  Native method properties are not first-class. Static `String.replaceAll`
  still raises `TypeError("String.replaceAll is not a function")` after arguments.

```
labels = ["first name", "last name", "first name"]
normalized = labels.map(label => label.replaceAll(" ", "_"))
assert(normalized, ["first_name", "last_name", "first_name"])
labels.push("display name")
assert(normalized, ["first_name", "last_name", "first_name", "display_name"])
labels = ["given name", "last name"]
assert(normalized, ["given_name", "last_name"])
```

- This is the paired executable entry `Nucleoid normalizes live text records`
  in `tests/reference.md`. The normative
  [root section](../nucleoid.spec.md#reactive-literal-string-replacement) and
  its five appended entries define results, Unicode, reactivity, class rules
  and failure rollback; native regressions cover the call/coercion boundaries.

### Reactive rightmost substring search

```
class Label(text):
    this.text = text
$Label.cut = $Label.text.lastIndexOf(".")
short = Label("note")
long = Label("day.one.txt")
assert(short.cut, -1)
assert(long.cut, 7)
short.text = "a.b"
assert(short.cut, 1)
long.text = "draft"
assert(long.cut, -1)
1
```

- `The last dot in each label follows edits to its text` in
  `tests/reference.md` returns `1`. The dot is literal. Each `cut`
  follows its own label, returning `-1` when there is no dot.
- `text.lastIndexOf(needle)` returns the last start in zero-based Unicode
  scalar positions. Matches can overlap: `"ababa".lastIndexOf("aba")`
  gives `2`, where `indexOf` and `find` give `0`. An empty needle gives
  `text.length`.
- As with `indexOf`, all arguments run left to right, but only the first
  converts to text. Omission searches for `"undefined"`; literal `null`
  and `undefined` search for `"null"`. Extras do not bound the search.
  See [NUC 272](nuc-0272.md) and the
  [root contract](../nucleoid.spec.md#reactive-rightmost-substring-search).

### Reactive literal substring counts

```
class Topic(path):
    this.path = path
$Topic.depth = $Topic.path.countMatches(".")
hall = Topic("home.hall")
lamp = Topic("home.hall.lamp.on")
assert(hall.depth, 1)
assert(lamp.depth, 3)
hall.path = "home"
assert(hall.depth, 0)
lamp.path = "home.attic.lamp"
assert(lamp.depth, 2)
[hall.depth, lamp.depth]
```

- `A topic's depth follows its literal separators` in `tests/reference.md`
  returns `[0, 2]`. The dot is literal. Each `depth` follows its own topic,
  and a path without a dot has depth `0`.
- `text.countMatches(needle)` counts the matches from left to right without
  overlap, exactly those that `replaceAll` replaces:
  `"aaaaa".countMatches("aa")` gives `2`. An empty needle matches at every
  Unicode scalar boundary, both ends included, and gives `text.length + 1`.
- As with `indexOf`, all arguments run left to right, but only the first
  converts to text. Omission searches for `"undefined"`; literal `null`
  and `undefined` search for `"null"`. Extras do not bound the search.
  Lists and populations keep `count(predicate)`, which is another query.
  See [NUC 275](nuc-0275.md) and the
  [root contract](../nucleoid.spec.md#reactive-literal-substring-counts).

### Python string method aliases

```
files = ["main.py", "test_main.py", "notes.md"]
tests = files.filter(name -> name.startswith("test_"))
scripts = files.filter(name -> name.endswith(".py"))
listing = ", ".join(scripts)
assert(tests, ["test_main.py"])
assert(listing, "main.py, test_main.py")
files.push("setup.py")
assert(listing, "main.py, test_main.py, setup.py")
listing == scripts.join(", ")
```

- [NUC 110](nuc-0110.md) adds Python's spellings of three string methods.
  `text.startswith(prefix)` is `text.startsWith(prefix)` and
  `text.endswith(suffix)` is `text.endsWith(suffix)`.
- `separator.join(items)` is `items.join(separator)`, with the separator as
  the receiver, for a list or a class's instances: `", ".join(Task)` is
  `Task.join(", ")`. Any other argument, including a string, keeps raising
  `TypeError("<separator>.join is not a function")`.
- Each alias evaluates its receiver and then its arguments, as every call
  does, and stays live like its accepted spelling: `listing` follows the new
  script. `why` names the same dependencies, in the order the call reads
  them.
- Only these calls on strings change. Lists and other receivers, reads such
  as `text.startswith` without a call, functions, properties and methods of
  the same names, and `String.startswith` keep their behavior.
- The accepted methods keep their meanings where Python's differ:
  - `startswith` and `endswith` ignore a position, so
    `"abc".startswith("b", 1)` is `false`, and take no tuple of choices: a
    list converts to its text, so `"a.csv".endswith([".csv", ".tsv"])` is
    `false`;
  - `join` writes items that are not strings in their string form, so
    `"-".join(["a", 1, null])` is `"a-1-null"`, where Python raises, and
    raises for a string, where Python joins its characters;
  - `replace` replaces the first occurrence only, and `split()` without a
    separator returns `[text]` rather than splitting on whitespace.
- This is the executable entry
  `Nucleoid spells startswith, endswith and join as Python does` in
  `tests/reference.md`. The
  [root section](../nucleoid.spec.md#python-string-method-aliases) and its
  three appended entries define the results, liveness and rollback.

### Size and emptiness method aliases

```
class Task(title):
    this.title = title
inbox = ["call ana", "pay rent"]
pending = inbox.size()
clear = inbox.isEmpty()
Task("plan trip")
assert([pending, inbox.len(), Task.size(), "inbox".length()], [2, 2, 1, 5])
inbox.pop()
inbox.pop()
assert([pending, clear, inbox.is_empty(), Task.isNotEmpty()], [0, true, true, true])
pending == inbox.length
```

- [NUC 116](nuc-0116.md) adds the size and emptiness methods of Java,
  Kotlin, C++ and Rust as aliases of `length` on lists, class populations
  and strings. `size()` and `len()` are `length`, `isEmpty()` and
  `is_empty()` are `length == 0`, and `isNotEmpty()` is `length > 0`.
  Strings also take Java's `length()`, which lists and populations already
  take, and every receiver counts characters, as `length` does.
- Each alias evaluates its receiver and then its arguments, which it
  ignores, and stays live like its accepted spelling: `pending` and `clear`
  follow the pops. `why` names the same dependencies.
- Only calls on lists, populations and strings change. Other receivers keep
  their errors, as their `length()` does, so `(5).size()` still raises
  `TypeError("number.size is not a function")`. Reads such as `xs.size`
  without a call, functions, properties and methods of the same names, and
  `$Name` inside a class-level rule, where it is the instance, keep their
  behavior. On a class name the population alias wins over an instance
  method of the same name, as `Name.length()` already does.
- Kotlin's `size` and Swift's `isEmpty` read as properties, C++ writes
  `empty()` and Python `len(xs)`; none of these is added. Java counts UTF-16
  code units and C++ and Rust count bytes, where Nucleoid counts characters,
  so `"Zoë".len()` is `3`, not Rust's `4`.
- This is the executable entry
  `Nucleoid spells size, len and isEmpty as Java, Kotlin and Rust do` in
  `tests/reference.md`. The
  [root section](../nucleoid.spec.md#size-and-emptiness-method-aliases) and
  its three appended entries define the results, liveness and rollback.

### First and last element methods

```
class Job(name, done):
    this.name = name
    this.done = done
queue = ["scan", "print"]
head = queue.first()
tail = queue.last()
Job("backup", true)
Job("deploy", false)
pending = Job.first(job -> !job.done)
assert([head, tail, pending.name, Job.last().name], ["scan", "print", "deploy", "deploy"])
queue.shift()
queue.push("fax")
assert([head, tail], ["print", "fax"])
[queue.first(job -> job == "copy"), [].last()]
```

- [NUC 117](nuc-0117.md) adds the `first` and `last` methods of Kotlin,
  Rust, Swift, Ruby and C#'s LINQ as aliases on lists and class
  populations. `first()` is `at(0)` and `last()` is `at(-1)`, so a class's
  first and last instances are its first and latest created. With a
  function, `first(test)` is `find(test)` and `last(test)` is
  `findLast(test)`, as Kotlin's `orders.first { it.open }` and LINQ's
  `First(predicate)` read.
- Each alias gives what its spelling gives: undefined for an empty list,
  `null` for a class without instances, and `null` when the predicate
  accepts nothing, so the last line holds `null` and undefined. Any other
  first argument raises `TypeError("first expects a function")` or
  `TypeError("last expects a function")`, as `find` raises for it.
- Each alias evaluates its receiver and then its arguments, and stays live
  like its spelling: `head` and `tail` follow the shift and the push, and a
  predicate's reads update its declaration too. `why` names the same
  dependencies.
- Only calls on lists and populations change. Strings, whose accepted
  `find` is `indexOf`, and other receivers keep their errors, so
  `"abc".first()` still raises `TypeError("abc.first is not a function")`;
  `TEXT[0]` and `TEXT[-1]` read a string's ends. Reads such as `xs.first`
  without a call, the state versions `xs@first` and `xs@last`, functions,
  properties and methods of the same names, and `$Name` inside a
  class-level rule, where it is the instance, keep their behavior. On a
  class name the population alias wins over an instance method of the same
  name.
- Kotlin's, Java's and LINQ's `first()` and `last()` throw on an empty
  receiver or when nothing matches, and Rust's return an `Option`; the
  aliases give undefined or `null` instead. Swift's and Dart's `first` and
  `last` are properties, and Ruby's `first(n)` takes a count, which raises
  here, where `xs[:n]` reads the first `n` items. Kotlin's `firstOrNull`,
  Java's `getFirst`, C++'s `front` and `back`, and `head` are not added.
- This is the executable entry
  `Nucleoid reads first and last elements as Kotlin and Rust do` in
  `tests/reference.md`. The
  [root section](../nucleoid.spec.md#first-and-last-element-methods) and its
  three appended entries define the results, liveness and rollback.

### Case conversion method aliases

```
class User(name):
    this.name = name
$User.handle = $User.name.lowercase()
ada = User("Ada Lovelace")
email = "ADA@EXAMPLE.ORG"
inbox = email.to_lowercase()
shown = ada.name.uppercased()
assert([ada.handle, inbox, shown], ["ada lovelace", "ada@example.org", "ADA LOVELACE"])
ada.name = "Ada King"
email = "Countess@Example.org"
assert([ada.handle, inbox, shown], ["ada king", "countess@example.org", "ADA KING"])
["straße".to_uppercase(), "ÉCOLE".lowercased(), "ok".uppercase()]
```

- [NUC 118](nuc-0118.md) adds the case conversion methods of Kotlin, Rust
  and Swift as aliases on strings. `uppercase()`, `to_uppercase()` and
  `uppercased()` are `toUpperCase()`, and `lowercase()`, `to_lowercase()`
  and `lowercased()` are `toLowerCase()`, with the same full Unicode case
  mapping, so the last line holds `"STRASSE"`, one letter longer than
  `"straße"`, and `"école"`.
- Each alias evaluates its receiver and then its arguments, which it
  ignores, and stays live like its spelling: `ada.handle`, `inbox` and
  `shown` follow the writes of the name and the address. `why` names the
  same dependencies.
- An alias equals its spelling only while its receiver is a string. When a
  later write replaces the receiver of a standing call with another kind
  of value, the call reads the alias's name on that value: a number raises
  `TypeError("number.uppercase is not a function")` where the spelling
  raises `TypeError("number.toUpperCase is not a function")`, and an object
  whose `uppercase` is a function runs it where the spelling gives
  undefined.
- Only calls on strings change. Lists, populations and other receivers keep
  their errors, so `(5).uppercase()` still raises
  `TypeError("number.uppercase is not a function")`. Reads such as
  `text.uppercase` without a call, functions, properties and methods of the
  same names, and `String.uppercase()` keep their behavior.
- Kotlin's `uppercase()` and `lowercase()` use the invariant locale, as
  these aliases do, and Rust's are the same mapping. A locale argument, as
  in Java's and Kotlin's `Locale` overloads or Swift's
  `uppercased(with:)`, is evaluated and ignored, so no Turkish dotless `ı`
  mapping applies. C#'s `ToUpper()`, Rust's ASCII-only
  `to_ascii_uppercase()`, Ruby's `upcase`, Python's `casefold()`,
  `swapcase()`, `title()` and `capitalize()`, and Swift's `capitalized` are
  not added.
- This is the executable entry
  `Nucleoid converts case as Kotlin, Rust and Swift do` in
  `tests/reference.md`. The
  [root section](../nucleoid.spec.md#case-conversion-method-aliases) and its
  three appended entries define the results, liveness and rollback.

### Reversal method aliases

```
readings = [18, 21, 19]
latest = readings.reversed()
class Visit(room):
    this.room = room
Visit("lab")
Visit("hall")
recent = Visit.toReversed()
assert([latest, recent.map(visit -> visit.room)], [[19, 21, 18], ["hall", "lab"]])
readings.push(23)
Visit("roof")
assert([latest[0], recent.length, readings], [23, 3, [18, 21, 19, 23]])
["stressed".reversed(), "café".reverse(), "a😀b".reversed()]
```

- [NUC 131](nuc-0131.md) adds the reversal methods of Kotlin, Swift,
  JavaScript and Ruby as aliases. On lists and class populations,
  `reversed()` and `toReversed()` are the accepted `reverse()`, which returns
  a new list in reverse order and leaves its receiver as it is, so `latest`
  reads the newest reading first, `recent` the latest visit first, and
  `readings` keeps its order. On strings, `reversed()` and `reverse()` are
  `text[::-1]`, which reverses the characters, Unicode scalar values, so the
  last line holds `"desserts"`, `"éfac"` and `"b😀a"`.
- Each alias evaluates its receiver and then its arguments, which it
  ignores, and stays live like its spelling: `latest` and `recent` follow the
  push and the new visit. `why` names the same dependencies.
- An alias equals its spelling while its receiver is a list, a population or
  a string. When a later write replaces the receiver of a standing call with
  another kind of value, the call reads its name on that value: a number
  raises `TypeError("number.reversed is not a function")` where `reverse()`
  raises `TypeError("number.reverse is not a function")`, and a string
  written over a list turns `reversed()` and `reverse()` into its reversal,
  while `toReversed()` raises.
- Only these calls change. A string's `toReversed()`, numbers and other
  receivers keep their errors, so `(5).reversed()` still raises
  `TypeError("number.reversed is not a function")`. Reads such as
  `xs.reversed` without a call, functions, properties and methods of the same
  names, `Math.reversed()` and `reverse of xs` keep their behavior. On a class
  name the population alias wins over an instance method of the same name.
- JavaScript's `reverse()` works in place, where Nucleoid's copies, as
  `toReversed()` does. Swift's `reversed()` is a lazy view that reverses
  grapheme clusters, and Kotlin and JavaScript count UTF-16 code units, where
  the aliases reverse Unicode scalar values. Ruby's `reverse!`, Kotlin's
  `asReversed()`, Python's `reversed(xs)`, `sorted()` and `toSorted()` are
  not added.
- This is the executable entry
  `Nucleoid reverses lists, populations and strings as Kotlin, Swift and JavaScript do`
  in `tests/reference.md`. The
  [root section](../nucleoid.spec.md#reversal-method-aliases) and its four
  appended entries define the results, liveness and rollback.

### Rust string boundary method aliases

```
name = "draft_report.csv"
prefix = "draft_"
suffix = ".csv"
draft = name.starts_with(prefix)
table = name.ends_with(suffix)
assert([draft, table], [true, true])
name = "notes.txt"
assert([draft, table], [false, false])
prefix = "notes"
suffix = ".txt"
assert([draft, table], [true, true])
[draft, table]
```

- [NUC 132](nuc-0132.md) adds exactly Rust's `starts_with(prefix)` and
  `ends_with(suffix)` names on strings. They use the accepted
  `startsWith`/`startswith` and `endsWith`/`endswith` operations.
- Matching is literal, case-sensitive and not Unicode-normalized. The
  first argument converts to Nucleoid text: `null` tests `"null"`, a
  missing argument tests `"undefined"`, and a list tests its comma-joined
  text, not several patterns. Empty affixes match empty strings.
- The receiver evaluates first, then every argument left to right.
  Further arguments are evaluated and ignored, not positions; argument
  errors propagate. A null or undefined receiver skips all arguments.
- Standing declarations and class rules keep the same dependencies and
  rollback. Explanations and graph rendering retain the written names.
  Other receivers, property reads, user methods and static `String` calls
  retain their routing and errors.
- These are familiar Rust names, not Rust's pattern traits or static type
  and arity rules. All older spellings remain supported.
- This is the executable entry `Nucleoid classifies live strings with Rust
  boundary names` in `tests/reference.md`. The
  [root contract](../nucleoid.spec.md#rust-string-boundary-method-aliases)
  and its two appended entries define the behavior.

### Swift boundary and predicate method aliases

```
image = "img_042.png"
kind = [image.hasPrefix("img_"), image.hasSuffix(".png")]
readings = [21, 19]
steady = readings.allSatisfy(r -> r > 20)
assert: [kind, steady], [[true, true], false]
image = "img_042.jpg"
readings = []
[kind, steady]
```

- [NUC 186](nuc-0186.md) adds Swift's `hasPrefix(prefix)` and
  `hasSuffix(suffix)` to strings, as names of `startsWith` and `endsWith`,
  and `allSatisfy(predicate)` to lists and class populations, as a name of
  `every`. A call of an alias is its original's call: the same arguments,
  result, liveness and errors.
- The boundary checks match as `startsWith` and `endsWith` do: the argument
  converts to its text, matching is literal and case-sensitive, an empty
  affix matches, and further arguments are evaluated and ignored.
- `allSatisfy` takes any function value, as `every` does, and an empty list
  or class gives `true`, so `steady` holds once the readings are cleared. A
  predicate that is not a function raises
  `TypeError("every expects a function")`, naming the original.
- Calls render as written: after `ok = name.hasSuffix(".csv")`, the rule
  that `why` shows is `ok = name.hasSuffix(".csv")`. Only calls change:
  reads without a call, object properties and methods of the same names,
  other receivers, static `String` calls and the bare words keep their
  readings and errors.
- These are Swift's names, not Swift's semantics: matching compares Unicode
  scalar values without canonical equivalence or grapheme clusters, and the
  predicate is an argument in parentheses, not a trailing closure.
- This is the executable entry
  `Nucleoid checks an image name and readings with the Swift names hasPrefix hasSuffix and allSatisfy`
  in `tests/reference.md`. The
  [root contract](../nucleoid.spec.md#swift-boundary-and-predicate-method-aliases)
  and its three entries define the results, liveness and rollback.

### List copy method aliases

```
readings = [21, 19, 24]
live = readings.copy()
before = readings.value.toList()
readings.push(18)
assert: [live, before], [[21, 19, 24, 18], [21, 19, 24]]
live.sort((a, b) -> a - b)
[readings, live]
```

- [NUC 193](nuc-0193.md) adds Python's `copy()`, Kotlin's `toList()` and
  Rust's `to_vec()` and `clone()` to lists and class populations, as names
  of the accepted `slice()` without arguments: a new list of the receiver's
  items in receiver order, the items themselves. A class's copy lists its
  instances in population order.
- `live` is a declaration, so it follows `readings` and takes in the pushed
  reading, while `before` copies the `.value` snapshot and keeps the
  readings as they were; `before := readings.copy()` keeps them too.
  Sorting `live` sorts the copy and leaves `readings` as it is, so the last
  line holds `[21, 19, 24, 18]` and `[18, 19, 21, 24]`.
- Arguments are evaluated and ignored, so the copy is always whole:
  `readings.copy(1)` is `readings.slice()`. Objects and instances in a copy
  are the receiver's own, so a property written through the copy shows in
  the receiver.
- Calls render as written: after `live = readings.copy()`, the rule that
  `why` shows is `live = readings.copy()`. Only calls on lists and class
  populations change: objects and instances keep their own members,
  strings and numbers keep their errors, and reads such as
  `readings.copy` without a call stay undefined.
- These are the familiar names, not their languages' semantics: Kotlin's
  `toList()` is read-only and Rust's `clone()` clones each item, while the
  copy is an ordinary list of the receiver's own items.
- This is the executable entry
  `Nucleoid keeps a live copy and a snapshot of readings with copy and toList`
  in `tests/reference.md`. The
  [root contract](../nucleoid.spec.md#list-copy-method-aliases) and its
  three entries define the results, liveness and rollback.

### C# LINQ query method aliases

```
readings = [21, 19, 24, 18]
warm = readings.Where(r => r > 20)
hot = readings.Any(r => r > 25)
assert: [warm, hot, readings.Count(), readings.Count(r => r > 20)], [[21, 24], false, 4, 2]
readings.push(26)
[warm, hot, readings.Average()]
```

- [NUC 212](nuc-0212.md) adds the names of C#'s LINQ query operators to
  lists and class populations, as names of the accepted queries: `Where` is
  `filter`, `Select` is `map`, `SelectMany` is `flatMap` and `All` is
  `every`, while `Sum`, `Min`, `Max`, `Average`, `First`, `Last`,
  `Distinct` and `Contains` are the queries of the same lowercase names.
- `Any` and `Count` choose by their arguments: `Any()` is `isNotEmpty()`
  and `Any(f)` is `some(f)`, `Count()` is `size()` and `Count(f)` is
  `count(f)`. `warm` and `hot` are declarations, so the pushed reading
  joins `warm` and turns `hot` true, and the last line holds `[21, 24, 26]`,
  `true` and the average `21.6`.
- A call of an alias is its accepted spelling's call: the same arguments,
  result, liveness and errors, which name the accepted spelling, so
  `readings.Where(5)` raises `TypeError("filter expects a function")`.
- Calls render as written: after `warm = readings.Where(r => r > 20)`, the
  rule that `why` shows is `warm = readings.Where(function())`. Only calls
  on lists and class populations change: objects and instances keep their
  own members, strings and numbers keep their errors, and reads such as
  `readings.Count` without a call stay undefined.
- These are LINQ's names, not LINQ's semantics: an empty list gives what
  the accepted query gives, such as `Infinity` from `Min()` and undefined
  from `First()`, where LINQ throws; a callback receives the item without
  its index; and a query runs when it is evaluated and stays live, rather
  than being deferred.
- This is the executable entry
  `Nucleoid keeps readings live with the LINQ names Where Any Count and Average`
  in `tests/reference.md`. The
  [root contract](../nucleoid.spec.md#c-linq-query-method-aliases) and its
  three entries define the results, liveness and rollback.

### C# List method aliases

```
readings = [21, 19, 24, 19]
warm = readings.FindAll(r => r > 20)
hot = readings.Exists(r => r > 25)
assert: [warm, hot, readings.FindIndex(r => r < 20), readings.IndexOf(19)], [[21, 24], false, 1, 1]
readings.push(26)
[warm, hot, readings.LastIndexOf(19)]
```

- [NUC 213](nuc-0213.md) adds the query methods of C#'s `List<T>` to lists
  and class populations, as names of the accepted queries: `Find`,
  `FindLast`, `FindIndex` and `FindLastIndex` are the queries of the same
  lowercase names, `FindAll` is `filter`, `ConvertAll` is `map`, `Exists`
  is `some` and `TrueForAll` is `every`.
- `IndexOf(value)` and `LastIndexOf(value)` are `indexOf` and
  `lastIndexOf` with exactly one argument. With none or with more they keep
  the error of an unknown method, since the accepted spellings would ignore
  C#'s start index and count. `warm` and `hot` are declarations, so the
  pushed reading joins `warm` and turns `hot` true, and the last line holds
  `[21, 24, 26]`, `true` and `3`, the last position of `19`.
- A call of an alias is its accepted spelling's call: the same arguments,
  result, liveness and errors, which name the accepted spelling, so
  `readings.FindAll(5)` raises `TypeError("filter expects a function")`.
- Calls render as written: after `warm = readings.FindAll(r => r > 20)`, the
  rule that `why` shows is `warm = readings.FindAll(function())`. Only calls
  on lists and class populations change: objects and instances keep their
  own members, strings and numbers keep their errors, and reads such as
  `readings.Find` without a call stay undefined.
- These are C#'s names, not C#'s semantics: `Find` and `FindLast` give
  `null` when nothing matches, where C# gives the element type's default
  value, `0` for a list of numbers; `IndexOf` compares structurally, where
  C#'s default equality compares instances of a class without its own
  `Equals` by reference; and a query runs when it is evaluated and stays
  live.
- This is the executable entry
  `Nucleoid keeps readings live with the C# List names FindAll Exists FindIndex IndexOf and LastIndexOf`
  in `tests/reference.md`. The
  [root contract](../nucleoid.spec.md#c-list-method-aliases) and its
  three entries define the results, liveness and rollback.

### Kotlin list method aliases

```
scores = [7, 12, 9, 15, 12]
middle = scores.subList(1, 4).joinToString(" ")
firstHigh = scores.indexOfFirst(s -> s > 10)
assert: [middle, firstHigh, scores.indexOfLast(s -> s > 10)], ["12 9 15", 1, 4]
scores = [11, 4, 8, 30]
[middle, firstHigh]
```

- [NUC 214](nuc-0214.md) adds four methods of Kotlin's `List` to lists and
  class populations, as names of the accepted queries: `indexOfFirst` is
  `findIndex`, `indexOfLast` is `findLastIndex`, `joinToString(separator)`
  is `join(separator)` and `subList(from, to)` is `slice(from, to)`.
- `joinToString` maps with exactly one argument and `subList` with exactly
  two. With other counts they keep the error of an unknown method, since
  `join()` uses no separator where Kotlin's `joinToString()` uses `", "`,
  and `join` ignores Kotlin's prefix, postfix, limit, truncation marker and
  transform. `middle` and `firstHigh` are declarations, so replacing
  `scores` derives them again, and the last line holds `"4 8 30"` and `0`.
- A call of an alias is its accepted spelling's call: the same arguments,
  result, liveness and errors, which name the accepted spelling, so
  `scores.indexOfFirst(5)` raises `TypeError("findIndex expects a function")`.
- Calls render as written: after
  `firstHigh = scores.indexOfFirst(s -> s > 10)`, the rule that `why` shows
  is `firstHigh = scores.indexOfFirst(function())`. Only calls on lists and
  class populations change: objects and instances keep their own members,
  strings and numbers keep their errors, and reads such as
  `scores.subList` without a call stay undefined.
- These are Kotlin's names, not Kotlin's semantics: `subList` gives a new
  list rather than a view of the receiver and reads its positions as
  `slice` does, counting a negative one from the end, where Kotlin throws;
  `joinToString` renders the items as `join` does; a named argument such as
  `separator = "-"` is an assignment; a trailing lambda such as
  `{ it > 10 }` is a separate block, not an argument; and a query runs when
  it is evaluated and stays live.
- This is the executable entry
  `Nucleoid keeps scores live with the Kotlin names subList joinToString indexOfFirst and indexOfLast`
  in `tests/reference.md`. The
  [root contract](../nucleoid.spec.md#kotlin-list-method-aliases) and its
  three entries define the results, liveness and rollback.

### String conversion method aliases

```
score = 3
lives = [1, 1, 0]
line = [score.toString(), lives.to_string()]
assert: line, ["3", "1,1,0"]
score = 10
lives.pop()
[line, (score > 5).ToString()]
```

- [NUC 219](nuc-0219.md) adds the string conversion methods `toString()`
  of JavaScript, Java and Kotlin, `ToString()` of C# and `to_string()` of
  Rust to numbers, strings, booleans and lists, as names of the accepted
  `String(value)`: each gives the text that `String` and string
  concatenation give.
- Only a call without an argument converts. With an argument, such as the
  radix in `score.toString(16)`, a call keeps its accepted reading, the
  error of an unknown method on a number, a boolean or a list. `line` is a
  declaration, so the new score and the popped life convert again, and the
  last line holds `["10", "1,1"]` and `"true"`.
- A call of an alias is the accepted conversion: the same result, reads,
  liveness and rollback. Calls render as written: after
  `t = lives.to_string()`, the rule that `why` shows is
  `t = lives.to_string()`.
- Only numbers, strings, booleans and lists change. Objects and instances
  keep their routing, so `a.toString()` still gives the identifier `"a"`,
  where `String(a)` gives `"[object a]"`; class names, the `ToString()` and
  `to_string()` of dates, functions and regular expressions keep their
  errors; and reads such as `score.toString` without a call stay undefined.
- These are the source languages' names, not their formats: a list reads
  as `String` writes it, `1,1`, where Java and Kotlin write `[1, 1]` and C#
  writes a type name, and a whole number reads without a fraction, `10`,
  where a Java or Kotlin `Double` writes `10.0`.
- This is the executable entry
  `Nucleoid keeps a scoreboard's text live with toString to_string and ToString`
  in `tests/reference.md`. The
  [root contract](../nucleoid.spec.md#string-conversion-method-aliases) and
  its three entries define the results, liveness and rollback.

### Reactive string padding

```
ids = ["7", "42"]
codes = ids.map(id -> id.padStart(3, "0"))
rows = ids.map(id -> id.padEnd(4, ".") + "|")
assert(codes, ["007", "042"])
assert(rows, ["7...|", "42..|"])
ids.push("123")
assert(codes, ["007", "042", "123"])
rows[2]
```

- [NUC 111](nuc-0111.md) adds JavaScript's `padStart` and `padEnd` to
  strings. `text.padStart(n, fill)` puts copies of `fill` before `text`
  until the result holds `n` characters, and `text.padEnd(n, fill)` puts
  them after it, so `rows[2]` is `"123.|"`.
- `n` converts as the count of `repeat` does: a fraction truncates, and NaN
  or a negative number is 0. `fill` converts to its string form, and a
  missing fill, or an undefined value, is one space.
- A fill of several characters is cut to the gap, so
  `"5".padStart(4, "ab")` is `"aba5"`. Text that already holds `n`
  characters, and an empty fill, give the text unchanged. Lengths count
  characters, as `length`, `slice` and `repeat` do.
- A result too large to allocate raises
  `TypeError("Padded string is too large")`, without an arbitrary cap.
- Each call reads its receiver and then its arguments, and stays live like
  its `repeat` spelling: `codes` follows the pushed id. `why` names the
  receiver, the length and the fill, in that order.
- Only these calls on strings change. Numbers, lists and other receivers,
  reads such as `text.padStart` without a call, functions, properties and
  methods of the same names, and `String.padStart` keep their behavior.
- This is the executable entry
  `Nucleoid pads strings with padStart and padEnd` in `tests/reference.md`.
  The [root section](../nucleoid.spec.md#reactive-string-padding) and its
  four appended entries define the results, liveness and rollback.

### Padding method aliases

```
sku = "42"
name = "Zoë"
tag = sku.rjust(5, "0") + " " + name.ljust(5, ".")
legacy = sku.PadLeft(5, "0") + " " + name.PadRight(5, ".")
assert([tag, legacy], ["00042 Zoë..", "00042 Zoë.."])
sku = "123"
name = "Bo"
assert(tag, "00123 Bo...")
assert(legacy, tag)
tag.length
```

- [NUC 157](nuc-0157.md) adds the padding names of Python and Ruby and of
  C# as aliases on strings: `text.rjust(n, fill)` and
  `text.PadLeft(n, fill)` are `text.padStart(n, fill)`, and
  `text.ljust(n, fill)` and `text.PadRight(n, fill)` are
  `text.padEnd(n, fill)`, so `tag` and `legacy` hold the same text, which
  `tag.length` counts as 11 characters.
- Each alias converts its length and fill, defaults the fill to one space,
  repeats and cuts a longer fill, counts Unicode scalar values and raises
  `TypeError("Padded string is too large")` exactly as its spelling does.
  It reads its receiver and then its arguments, and stays live like its
  spelling: `tag` follows the writes of `sku` and `name`, and `why` names
  the same dependencies.
- An alias equals its spelling only while its receiver is a string. When a
  later write replaces the receiver of a standing call with another kind
  of value, the call reads the alias's name on that value: a number raises
  `TypeError("number.rjust is not a function")` where the spelling raises
  `TypeError("number.padStart is not a function")`.
- Only calls on strings change. Numbers, lists and other receivers keep
  their errors, and reads such as `text.ljust` without a call, functions,
  properties and methods of the same names, `String.rjust` and the names
  `center`, `zfill`, `padLeft`, `padRight`, `pad` and `PadStart` keep their
  behavior.
- Python's `rjust` and `ljust` take one fill character and C#'s `PadLeft`
  and `PadRight` one `char`, where the aliases repeat and cut any fill, as
  Ruby does; C# raises for a negative length and counts UTF-16 code units,
  so an emoji takes two places there and one here.
- This is the executable entry
  `Nucleoid pads strings with rjust, ljust, PadLeft and PadRight` in
  `tests/reference.md`. The
  [root section](../nucleoid.spec.md#padding-method-aliases) and its four
  appended entries define the results, liveness and rollback.

### C# string trimming method alias

- [NUC 160](nuc-0160.md) adds `text.Trim()` on strings, exactly
  `text.trim()` and `text.strip()`: remove Unicode whitespace at both
  boundaries while preserving internal spaces, tabs and remaining text.
  Empty or all-whitespace text returns `""`; zero-width space and the
  byte-order-mark character are not whitespace for this operation.
- `clean = raw.Trim()` stays live when `raw` changes, and
  `$Label.display = $Label.raw.Trim()` follows each label's raw text.
  The receiver and then every argument evaluate once in written order.
  Arguments are ignored after evaluation, not .NET character sets:
  `"  xoxo  ".Trim("x")` returns `"xoxo"`. Argument errors, null-read
  holds, dependencies and rollback are those of the accepted spellings.
- Explanations and graph rendering keep the written `Trim` name.
  Nullish receivers skip arguments; object properties, class methods,
  ordinary names and member reads retain their routes. `text.Trim`
  remains undefined, and static `String.Trim(text)` still raises
  `TypeError("String.Trim is not a function")`.
- The legacy names and accepted padding aliases are unchanged. This is
  one C# instance spelling, not overloads, character/pattern trimming,
  `TrimStart`, `TrimEnd` or full C# compatibility. The
  [root contract](../nucleoid.spec.md#c-string-trimming-method-alias)
  and `tests/csharp_string_trimming_alias.rs` define and exercise it
  without rewriting the executable reference programs.

### Reactive one-sided string trimming

```
line = "  total = 0 \n"
code = line.trimStart()
saved = line.trimEnd()
assert: code, "total = 0 \n"
assert: saved, "  total = 0"
line = "\t"
[code, saved]
```

- [NUC 253](nuc-0253.md) adds JavaScript's and Kotlin's `trimStart` and
  `trimEnd` to strings. `text.trimStart()` removes the whitespace at the
  start of `text` and keeps the rest, and `text.trimEnd()` removes the
  whitespace at its end, so `code` keeps the line break and `saved` keeps
  the indent.
- Each removes exactly what `trim()` removes, at one side: Unicode
  whitespace, but not the zero-width space, the byte-order mark or the
  information separators, so `text.trimStart().trimEnd()` is
  `text.trim()`. Internal whitespace stays, text without whitespace at the
  trimmed side comes back unchanged, and blank text gives `""`: once
  `line` is a tab, `[code, saved]` is `["", ""]`.
- Each call reads its receiver once and stays live like `trim()`: `code`
  and `saved` follow every write of `line`, `why` names the receiver, and
  errors roll back.
- Only argument-free calls on strings change. Calls with arguments,
  numbers, lists and other receivers, reads such as `text.trimStart`
  without a call, functions, properties and methods of the same names,
  `String.trimStart`, and the names `trimLeft`, `trimRight`, `lstrip`,
  `rstrip`, `TrimStart` and `TrimEnd` keep their behavior.
- This is the executable entry
  `Nucleoid trims one side of a string with trimStart and trimEnd` in
  `tests/reference.md`. The
  [root section](../nucleoid.spec.md#reactive-one-sided-string-trimming)
  and its three appended entries define the results, liveness and
  rollback.

### Numeric clamping keeps bounds live

```
reading = -3
floor = 0
ceiling = 10

bounded = Math.clamp(reading, floor, ceiling)

assert(bounded, 0)

reading = 12

assert(bounded, 10)

ceiling = 8

assert(bounded, 8)
```

- This is the sealed executable reference example in `tests/reference.md`.
- All three inputs remain live through the ordinary builtin call path.
- The `Reactive numeric clamping` section and its five paired entries in
  [`nucleoid.spec.md`](../nucleoid.spec.md#reactive-numeric-clamping) define the
  behavior; [NUC 21](nuc-0021.md) explains the deliberately ordered contract.

Full detail: [NUC 10](nuc-0010.md).

### Kotlin coercion method aliases

```
requested = 30
minimum = 16
maximum = 26
setpoint = requested.coerceIn(minimum, maximum)
heating = setpoint.coerceAtLeast(20)
cooling = setpoint.coerceAtMost(22)
assert: [setpoint, heating, cooling], [26, 26, 22]
requested = 12
maximum = 24
[setpoint, heating, cooling]
```

- [NUC 266](nuc-0266.md) adds Kotlin's `coerceIn(minimum, maximum)`,
  `coerceAtLeast(minimum)` and `coerceAtMost(maximum)` to numbers, as names
  of the accepted `Math.clamp(value, minimum, maximum)`,
  `Math.max(value, minimum)` and `Math.min(value, maximum)`: the receiver
  is the value, and the bounds convert, propagate `NaN` and give the upper
  bound when reversed, as those operations do.
- `coerceIn` takes exactly two arguments, and `coerceAtLeast` and
  `coerceAtMost` exactly one. Another number of arguments keeps the error
  of an unknown method, and so does `x.coerceIn(0..<10)`, since a range is
  one list. `setpoint`, `heating` and `cooling` are declarations, so the
  new request and the lower maximum coerce again, and the last line holds
  `[16, 20, 16]`.
- A call of an alias is the accepted operation: the same result, reads,
  liveness and rollback. It does not read the name `Math`, so a variable
  named `Math` changes `Math.clamp` calls but never `coerceIn`. Calls
  render as written: after `setpoint = requested.coerceIn(minimum, maximum)`,
  the rule that `why` shows is
  `setpoint = requested.coerceIn(minimum,maximum)`.
- Only numbers change. Objects and instances keep their routing, so a
  class's own `coerceIn` method still runs and a missing member still reads
  undefined; strings, lists, booleans, class names, dates, functions and
  regular expressions keep their errors; and reads such as `x.coerceIn`
  without a call stay undefined.
- These are Kotlin's names with Nucleoid's Math operations: reversed bounds
  give the upper bound, where Kotlin raises `IllegalArgumentException`, and
  a `NaN` bound gives `NaN`, where Kotlin ignores it.
- This is the executable entry
  `Nucleoid keeps a thermostat setpoint within live limits with coerceIn`
  in `tests/reference.md`. The
  [root contract](../nucleoid.spec.md#kotlin-coercion-method-aliases) and
  its three entries define the results, liveness and rollback.

### Reactive fixed-decimal number text

```
seconds = 9.58
speed = `${(360 / seconds).toFixed(1)} km/h`
assert: speed, "37.6 km/h"
seconds = 60
speed
```

- [NUC 285](nuc-0285.md) adds JavaScript's `toFixed` to numbers.
  `number.toFixed(digits)` is the text of the number with exactly that many
  digits after the decimal point. Use it where a number is shown to people.
- The sprint covers 100 metres, so `360 / seconds` is its speed in
  kilometres per hour. By itself that number prints as
  `37.578288100208766`. `speed` is a declaration, so it follows `seconds`,
  and the last line gives `"6.0 km/h"`: a whole number gets its zero too.
- The number is rounded to the nearest such text, and an exact half goes
  away from zero: `2.5.toFixed(0)` is `"3"` and `(-2.5).toFixed(0)` is
  `"-3"`. The digits show the value that the number holds, so
  `1.005.toFixed(2)` is `"1.00"`: `1.005` is held as a value just below it.
- `digits` is a whole number from 0 to 100, and 0 when it is left out.
  Anything else, such as `1.5`, `"2"` or a missing property, raises
  `TypeError("toFixed expects a whole number from 0 to 100")`.
- The result is a text. Calculate with the numbers and write the text last,
  since `+` joins two texts and `<` compares them as texts.
- The text never has an exponent: `1e21.toFixed(2)` is
  `"1000000000000000000000.00"`, where JavaScript gives `"1e+21"`. `NaN`
  and the infinities keep their names.
- Only calls on numbers change. Every other value keeps its reading, and so
  does `x.toFixed` without a call. The minus of a negative literal applies
  to the result, so write `(-2.5).toFixed(0)` with its parentheses.
- This is the executable entry
  `Nucleoid shows the speed of a sprint to one decimal with toFixed`
  in `tests/reference.md`. The
  [root contract](../nucleoid.spec.md#reactive-fixed-decimal-number-text)
  and its four entries define the texts, the errors, liveness and rollback.

### Numeric interpolation keeps endpoints and weights live

```
start = 0
end = 20
weight = 0.25

position = Math.lerp(start, end, weight)

assert(position, 5)

end = 40

assert(position, 10)

weight = 0.5

assert(position, 20)
```

- This is the sealed executable reference example in `tests/reference.md`.
- The start, end and weight remain live through the ordinary builtin call path.
- The `Reactive numeric interpolation` section and its five paired entries in
  [`nucleoid.spec.md`](../nucleoid.spec.md#reactive-numeric-interpolation) define
  the behavior; [NUC 22](nuc-0022.md) explains the deliberately ordered contract.

### Unit-interval saturation keeps live fractions bounded

```
reading = -0.2
fraction = Math.saturate(reading)

assert(fraction, 0)

reading = 0.6

assert(fraction, 0.6)

reading = 1.4

assert(fraction, 1)
```

- This is the sealed executable reference example in `tests/reference.md`,
  omitting only its title comment.
- The input stays live; the fixed numeric zero/one bounds are not dependencies.
- The authoritative [saturation section](../nucleoid.spec.md#reactive-unit-interval-saturation)
  and its five executable entries define the behavior.
- [NUC 23](nuc-0023.md) explains the ordered unit-interval contract.

### Cubic smoothstep keeps all three inputs live

```
lower = 0
upper = 8
value = 2
unit = Math.saturate((value - lower) / (upper - lower))
eased = Math.smoothstep(lower, upper, value)
assert(unit, 0.25)
assert(eased, 0.15625)
value = 6
assert(eased, 0.84375)
upper = 16
assert(eased, 0.31640625)
```

- This is the sealed executable reference entry in `tests/reference.md`,
  omitting only its title comment.
- The `unit` normalization remains an independent asserted control.
- The authoritative [smoothstep section](../nucleoid.spec.md#reactive-cubic-smoothstep)
  and its five executable entries define this accepted behavior.
- Accepted [NUC 33](nuc-0033.md) records the lower/upper/value order, exact
  maximum-then-minimum normalization and separate ordered cubic operations.

### Quintic smootherstep keeps all three inputs live

```
lower = 0
upper = 8
value = 2
unit = Math.saturate((value - lower) / (upper - lower))
eased = Math.smootherstep(lower, upper, value)
assert(unit, 0.25)
assert(eased, 0.103515625)
value = 6
assert(eased, 0.896484375)
upper = 16
assert(eased, 0.27520751953125)
```

- This is the sealed executable reference entry in `tests/reference.md`,
  omitting only its title comment; `unit` remains an independent live control.
- Accepted [NUC 35](nuc-0035.md) adds only static
  `Math.smootherstep(lower, upper, value)` beside unchanged cubic smoothstep.
  The authoritative [quintic section](../nucleoid.spec.md#reactive-quintic-smootherstep)
  and its five entries specify the accepted contract.
- After the existing any-supplied-`Undefined` gate, convert lower, upper and
  value intrinsically with `Value::to_number`, in order; each omission is
  numeric NaN. Do not invoke or track shadowable `Number` or `Math.saturate`.
- Compute separate `numerator = value - lower`, `denominator = upper - lower`,
  `normalize = numerator / denominator`, then use the unchanged maximum-fold
  followed by minimum-fold unit clamp to obtain `t`.
- Compute separate `square = t * t`, `cube = square * t`, `scaled = 6.0 * t`,
  `offset = scaled - 15.0`, `weighted = t * offset`,
  `polynomial = weighted + 10.0`, then `cube * polynomial`, in that order.
- Do not expand/reassociate the polynomial, fuse operations, use `powf` or
  host clamp, validate/reorder bounds, shortcut endpoints or clamp the result.
  Rounded polynomial results can overshoot `[0, 1]`.
- Equal/reversed/infinite/overflow bounds, NaNs, subnormals and zero bits
  follow the exact accepted composition. Compare expected NaNs by
  classification and all other numeric bits, including zeros, against host
  controls; no portable NaN-payload or zero-sign promise is added.
- Literal null converts numerically to zero without overriding live-null
  assignment or parameter deferral. Other values keep existing conversion;
  nonnumeric conversions yield numeric NaN rather than new type errors.
- Every supplied expression runs once left to right, including extras.
  Extra values are unconverted but keep reads, effects, strict errors and the
  supplied-Undefined gate, including deferred property deletion/recovery.
- State/local Math shadowing, ordinary members, unsupported method reads,
  typed wrappers, call frames, receivers, class rules and transactional
  rollback remain unchanged. Immediate intrinsic dependencies differ from
  the emulation's unit node, while controls and transitive behavior agree.
- The mathematical quintic has smoother endpoint transitions than the cubic;
  no exact floating-point derivative claim is made. All sibling Math methods,
  accepted syntax, public APIs and inherited scope/resource limits remain.

---

## Reactive fractional part

### Floor fractional part relationships stay live

```
class Signal
signal = Signal()
signal.sample = 1.75
whole = Math.floor(signal.sample)
fraction = Math.fract(signal.sample)
assert(whole, 1)
assert(fraction, 0.75)
signal.sample = -1.5
assert(whole, -2)
assert(fraction, 0.5)
signal.sample = 4.125
assert(fraction, 0.125)
```

- This is the sealed `tests/reference.md` entry, omitting only its title
  comment; `whole = Math.floor(signal.sample)` stays independent.
- Accepted [NUC 36](nuc-0036.md) adds only unshadowed static
  `Math.fract(value)`. The authoritative
  [fractional-part section](../nucleoid.spec.md#reactive-fractional-part)
  and its five entries define the accepted contract.
- After Math's unchanged any-supplied-`Undefined` gate, convert the first value
  intrinsically with `Value::to_number`; omission supplies numeric NaN.
- Compute separate ordinary `floor = first.floor()` and `first - floor`, in
  that order. The accepted `value - Math.floor(value)` remains available.
  Do not use host `f64::fract`, truncation, remainder, sign correction,
  absolute value, conversion skips, normalization or result clamping.
- Negative fractions subtract floor: `-1.25` yields `0.75`. Tiny negative
  input `-0.00000000000000000001` can round to exactly one; the result has no
  strict `[0, 1)` guarantee. Infinities yield numeric NaN by subtraction.
- Expected NaNs use classification; every other result, including zero, matches
  independent accepted arithmetic/floor controls by bits, without a portable
  NaN-payload or zero-sign promise.
- Literal null converts to zero without overriding live assignment or
  parameter-null deferral. Numbers, booleans, strings, lists and dates retain
  existing conversion; nonnumeric values produce numeric NaN, not new errors.
- Every supplied expression runs once left to right, including ignored extras.
  Extra values are not converted, but retain effects, reads, dependencies,
  strict errors and the supplied-Undefined gate, deletion and recovery.
- Intrinsic conversion and host floor never invoke or track shadowable
  `Number` or `Math.floor`. State/local Math shadowing and ordinary `.Math`
  members keep lookup; reading `Math.fract` as a value remains unsupported/
  Undefined, not a first-class callable.
- Wrappers, frames, receivers, scopes, class rules, property deletion,
  graph transactions, rollback, error positions and recovery are unchanged.
  Unknown methods and `Math.random()` retain their exact inherited errors.
- No sibling Math arm/helper/control, accepted syntax, parser, lexer, AST,
  generator, CLI implementation, API/representation, dependency, version,
  MSRV or resource limit changes. Inherited scope limitations remain.

---

## Reactive degree to radian conversion

### Degree to radian conversion keeps angles live

```
degrees = 90
radians = Math.toRadians(degrees)
assert(radians, Math.PI / 2)
degrees = 180
assert(radians, Math.PI)
degrees = -90
assert(radians, -Math.PI / 2)
```

- This is the complete `tests/reference.md` entry without its title comment.
  The [NUC 50 candidate](nuc-0050.md) and the authoritative
  [root section](../nucleoid.spec.md#reactive-degree-to-radian-conversion)
  specify only the unshadowed static signature `Math.toRadians(value)`.
- After the existing any-supplied-Undefined gate, intrinsically convert the
  first input with `Value::to_number`; omission supplies numeric NaN.
  Compute the ordinary `f64` division `intrinsic PI / 180.0` before
  multiplying the first value by that factor. The accepted
  `value * (Math.PI / 180)` remains available.
- Finite maxima avoid intermediate overflow; signed zeros, subnormal rounding,
  infinities and every non-NaN result match independent accepted arithmetic
  by bits. NaNs compare by classification, without a payload guarantee.
  There is no range normalization, clamping or higher-precision calculation.
- Literal null converts to zero without overriding live assignment or
  parameter-null deferral. Numbers, booleans, strings, lists and dates keep
  existing conversion; nonnumeric values yield numeric NaN, not new errors.
- Every supplied expression evaluates once left to right per invocation.
  Ignored extras are not converted, but retain reads, effects, dependencies,
  errors and the supplied-Undefined gate, including deletion and recovery.
- The factor and conversion never resolve or track shadowable `Math.PI` or
  `Number`. State/local Math shadowing and ordinary `.Math` members retain
  lookup. Reading `Math.toRadians` as a value remains unsupported/Undefined,
  not a callable reference.
- Wrappers, frames, receivers, scopes, independent class rules, error
  positions, transactions and rollback use unchanged machinery. Strict
  unknown arguments retain `ReferenceError("<name> is not defined")`, even
  after Undefined; `Math.random()` retains
  `TypeError("Math.random is not supported")`. Numeric `Math = 7` retains
  `TypeError("number.toRadians is not a function")`.
- Add no aliases, `Math.toDegrees`, syntax, public types/APIs, dependencies
  or configurability. All sibling helpers and accepted syntax remain unchanged.
  Inherited scope limitations remain; new call ASTs and graph rule-source
  strings intentionally differ from their arithmetic counterparts.

---

## Reactive base ten exponentiation

- Accepted [NUC 161](nuc-0161.md) and the
  [root contract](../nucleoid.spec.md#reactive-base-ten-exponentiation)
  add only unshadowed static `Math.exp10(value)`, exactly the accepted
  `Math.pow(10, value)` numeric operation. Accepted pow and exp2 stay unchanged.
- Reuse Math's any-supplied-top-level-Undefined gate, intrinsic first-input
  conversion and `10.0_f64.powf(first)`. Omission yields numeric NaN.
  Non-NaN results match accepted pow by bits and NaNs by classification,
  including fractional powers, overflow, subnormals and positive-zero
  underflow. Both zero exponent signs yield one.
- Literal null converts to zero without changing live-null or parameter
  deferral. Other values retain their intrinsic conversions and NaN results.
  No native decimal exponentiation, exponent/log identities, integer
  shortcuts, rescaling, reordered math or accuracy/speed claim is introduced.
- All supplied expressions evaluate once left to right before gating.
  Numerically ignored extras retain reads, dependencies, effects and strict
  errors. Standing rules, independent instances, functions, scopes,
  deletion/recovery, savepoints and transaction rollback remain unchanged.
- The fixed base and conversion do not resolve shadowable Number or Math
  constants. State/local Math and ordinary `.Math` members retain lookup.
  Native `Math.exp10` value reads remain Undefined, not stored functions.
- Add no arity, numeric or range error. Strict unknown reads, unknown/random
  native errors, ordinary receiver errors, positions and rollback remain
  unchanged; numeric `Math = 7` gives
  `TypeError("number.exp10 is not a function")`.
- The single appended specification case
  `Nucleoid keeps base ten exponentiation reactive` retains the caller's
  twelve accepted-pow assertions and explicit return `1000`, changing only
  the standing RHS. No reference executable case or accepted source changes.
- This is a utility-only extension. The grammar, aliases, public Rust APIs,
  dependencies, versions and resource limits are unchanged.

---

## Reactive base two exponentiation

### Nucleoid names reactive base two powers

```
def scale power => Math.exp2(power)
power = 3
ratio = scale(power)
assert(ratio, 8)
power = -2
assert(ratio, 0.25)
power = 0
assert(ratio, 1)
ratio
```

- This is the complete new `tests/reference.md` program, without its title
  and expected-return metadata; it returns `1`. Accepted [NUC 56](nuc-0056.md)
  and the [root contract](../nucleoid.spec.md#reactive-base-two-exponentiation)
  specify only unshadowed static `Math.exp2(value)`.
- After Math's existing any-supplied-Undefined gate, intrinsically convert the
  first argument with `Value::to_number` and compute `2.0_f64.powf(first)`.
  Omission supplies numeric NaN. Ordinary `Math.pow(2, value)` stays supported.
- Match every non-NaN result by bits and NaNs by classification against the
  accepted pow operation, including fractional and extreme exponents,
  infinities, subnormals and positive-zero underflow. Both zero exponents
  yield one. Do not substitute native `f64::exp2`, exponent/log algebra,
  shortcuts or rescaled/fused math; no accuracy or speed claim is made.
- Literal null converts to zero without changing live assignment or
  parameter-null deferral. Numbers, booleans, strings, lists, dates and
  nonnumeric values retain their intrinsic conversions and NaN results.
- Every supplied expression evaluates once left to right. Ignored extras
  are not numerically converted, but retain dependencies, effects, strict
  errors and the supplied-Undefined gate, including deletion and recovery.
- Conversion and the fixed base do not consult shadowable Number or Math
  constants. State/local Math bindings and ordinary `.Math` members retain
  lookup; `Math.exp2` value reads remain unsupported/Undefined, not methods
  that can be stored and called indirectly.
- Independent class rules, functions, receivers, scopes, frames, graph
  subscriptions and transaction rollback are inherited unchanged. There are
  no new arity, numeric, type or range errors. Strict unknown arguments keep
  `ReferenceError("<name> is not defined")`, even after Undefined; numeric
  `Math = 7` keeps `TypeError("number.exp2 is not a function")`.
- Sibling helpers, unknown/random static errors and accepted syntax remain
  unchanged. No aliases, parser/lexer changes, public Rust APIs/types,
  dependencies, versions or resource limits are introduced.

---

## Floating-point absolute value alias

### Nucleoid keeps fabs absolute values live

```
reading = -3.5
def magnitude(value) => Math.fabs(value)
absolute = magnitude(reading)
assert(absolute, 3.5)
reading = -0
assert(1 / absolute, Number.POSITIVE_INFINITY)
reading = 4
assert(absolute, Math.abs(reading))
absolute
```

- This is the complete new `tests/reference.md` program without its title
  and expected-return metadata; it returns `4`. The [NUC 137 candidate](nuc-0137.md)
  and [root contract](../nucleoid.spec.md#floating-point-absolute-value-alias)
  add a familiar floating-point absolute-value name, not new math semantics
  or complete C, C++ or Python argument compatibility.
- Both names share `first.abs()` after Math's existing any-supplied-Undefined
  gate and intrinsic first-input conversion. Omission gives numeric NaN.
  Finite values, subnormals, both zero/infinity signs and NaN payloads retain
  the accepted absolute-value operation.
- All expressions evaluate once left to right; ignored extras retain reads,
  effects, strict errors and the Undefined gate without numeric conversion.
  Literal-null coercion, live-null/parameter deferral, named functions,
  class rules, deletion/recovery and transactional rollback are unchanged.
- Conversion never calls or tracks shadowable Number or Math.abs. Ordinary
  names/properties, `.Math` members and namespace shadowing keep lookup.
  `Math.fabs` value reads remain Undefined, like `Math.abs`, not callable
  native references. Lists, populations, numbers and strings gain no methods.
- Other math names, exact errors, accepted syntax, AST/source spelling,
  public Rust APIs, dependencies and versions remain unchanged.

---

## Reactive inverse interpolation

### Unclamped inverse interpolation relationships stay live

```
start = 2
end = 10
sample = 4
weight = Math.inverseLerp(start, end, sample)
assert(weight, 0.25)
sample = 6
assert(weight, 0.5)
start = 0
assert(weight, 0.6)
end = 12
assert(weight, 0.5)
sample = 18
assert(weight, 1.5)
```

- This is the sealed `tests/reference.md` entry, omitting only its title comment.
- Accepted [NUC 38](nuc-0038.md) adds only unshadowed static
  `Math.inverseLerp(start, end, value)`. The authoritative
  [inverse-interpolation section](../nucleoid.spec.md#reactive-inverse-interpolation)
  and its five entries specify the accepted contract.
- After Math's unchanged any-supplied-Undefined gate, including extras,
  intrinsically convert start, end and value with `Value::to_number`.
  The dispatcher already converts start; each omitted input is numeric NaN.
- Compute separate ordinary `numerator = value - start`,
  `denominator = end - start`, then `numerator / denominator`, in that order.
  The accepted `(value - start) / (end - start)` remains available.
- Do not clamp, smooth, validate or reorder ranges, factor, fuse, scale to
  avoid overflow or shortcut endpoints or zero width. Descending ranges and
  results below zero or above one are intentional.
- Equal finite endpoints give ordinary NaN or signed infinity. Nonfinite
  inputs, span overflow, cancellation, underflow, subnormals and signed zeros
  retain exactly that composition. The overflow span from `-Number.MAX_VALUE`
  to `Number.MAX_VALUE` with value zero yields zero, not `0.5`.
- Expected NaNs compare by classification; every non-NaN result, including
  zero, matches independent accepted binary subtraction/division controls
  by bits. No portable NaN-payload or zero-sign promise is added.
- Literal null converts to zero without overriding live assignment or
  parameter-null deferral. All Value kinds retain their existing numeric
  conversion; nonnumeric values yield numeric NaN, not new errors.
- Every supplied expression runs once left to right, including expressions
  after Undefined. Ignored extras are neither converted nor used, but retain
  reads, effects, dependencies, strict failures, deferral and rollback.
- Intrinsic conversion never resolves, invokes or tracks shadowable Number
  or Math methods. State/local Math shadowing and ordinary `.Math` members
  keep lookup; reading `Math.inverseLerp` as a value stays unsupported/
  Undefined, not a callable reference.
- Wrappers, frames, receivers, aliases, scopes, per-instance class rules,
  property deletion/recovery and graph transactions remain unchanged.
  Strict unknown arguments keep `ReferenceError("<name> is not defined")`;
  unknown Math methods and `Math.random()` retain their exact inherited errors.
- No sibling Math arm/helper/control, accepted syntax, parser, lexer, AST,
  generator, CLI implementation, API/representation, namespace, dependency,
  version, MSRV, edition or resource bound changes. Inherited limitations remain.
- New intrinsic RHS ASTs and immediate dependency graphs may differ from
  emulation; non-RHS source/ASTs, assertions, independent controls, values,
  transitive reads/effects/errors, returns and executed coverage are protected.

---

## Reactive range remapping

### Unclamped remapping relationships stay live

```
start = 2
end = 10
targetStart = 10
targetEnd = 30
sample = 4
mapped = Math.remap(start, end, targetStart, targetEnd, sample)
assert(mapped, 15)
sample = 6
assert(mapped, 20)
targetStart = 0
assert(mapped, 15)
targetEnd = 40
assert(mapped, 20)
sample = 18
assert(mapped, 80)
```

- This is the sealed `tests/reference.md` entry, omitting only its title comment.
- Accepted [NUC 39](nuc-0039.md) adds only unshadowed static
  `Math.remap(start, end, targetStart, targetEnd, value)` as an accepted intrinsic.
- The authoritative
  [range-remapping section](../nucleoid.spec.md#reactive-range-remapping)
  and its five executable entries specify the accepted contract.
- Retain Math's any-supplied-Undefined gate, including extras, and its existing
  first-input conversion for start. Convert end, targetStart, targetEnd and
  value intrinsically in that order; each omission supplies numeric NaN.
- Compute six separate ordinary operations: `numerator = value - start`,
  `denominator = end - start`, `weight = numerator / denominator`,
  `delta = targetEnd - targetStart`, `scaled = delta * weight`,
  `result = targetStart + scaled`, in that order.
- The accepted nested spelling
  `Math.lerp(targetStart, targetEnd, Math.inverseLerp(start, end, value))`
  remains available. It evaluates target arguments first; the new call uses
  its listed five-argument order. The sealed counterparts use pure reads.
- Do not clamp, smooth, validate, reorder, factor, fuse, raise precision,
  rescale or shortcut endpoints, equal targets or zero source width.
  Descending ranges and extrapolation are intentional.
- NaNs, infinities, overflow, underflow, cancellation, subnormals and signed
  zeros retain that exact numeric composition. An overflowing source span
  can normalize to zero, not a midpoint. Equal targets with infinite weight
  give NaN; overflowing target span at weight `0.25` can give positive infinity.
- NaNs compare by classification; every other result, including zero, matches
  independent accepted arithmetic by bits, with no portable zero-sign promise.
- Intrinsic literal null converts to zero without overriding live assignment
  or parameter-null deferral. All Value kinds keep existing conversion;
  nonnumeric values yield numeric NaN, not new errors.
- Every supplied expression runs once left to right, including expressions
  after Undefined and extras. Extra values are not converted or used, but
  retain effects, reads, dependencies, strict errors, deletion and recovery.
- Intrinsic conversion never resolves, invokes or tracks shadowable Number
  or Math methods. State/local Math shadowing and ordinary `.Math` members
  keep lookup. Reading `Math.remap` remains unsupported/Undefined, not callable.
- Wrappers, frames, receivers, aliases, scopes, per-instance class rules,
  property deletion/recovery, error positions, transactions and rollback remain.
- Strict missing arguments retain `ReferenceError("missing is not defined")`.
  Numeric `Math = 7` retains `TypeError("number.remap is not a function")`.
  Unknown Math methods and `Math.random()` retain their inherited errors.
- Literal `Math.remap(` at EOF gives `SyntaxError("Unexpected end of input")`
  at line 1, column 12; a final newline moves that EOF to line 2, column 1.
- Existing Math arms/helpers/constants/conversions, accepted syntax, parser,
  lexer, AST, generator, CLI implementation, public APIs, dependencies,
  versions, MSRV, edition and resource bounds remain unchanged.
- Protect historical source/full ASTs and new non-RHS source/typed metadata,
  independent inverseLerp controls, ordered assertions, expected returns and
  actual coverage, not intentional new-RHS/immediate-graph differences.

---

### Ruby collection method aliases

```
numbers = [1, 2, 3]
limit = 1
doubled = numbers.collect(number -> number * 2)
picked = numbers.select(number -> number > limit)
assert([doubled, picked], [[2, 4, 6], [2, 3]])
numbers.push(4)
limit = 2
assert([doubled, picked], [[2, 4, 6, 8], [3, 4]])
class Ticket(name, open):
    this.name = name
    this.open = open
board = Ticket.select(ticket -> ticket.open).collect(ticket -> ticket.name)
ada = Ticket("ada", true)
bo = Ticket("bo", false)
assert(board, ["ada"])
bo.open = true
assert(board, ["ada", "bo"])
board
```

- This is the executable reference entry `Nucleoid collects and selects live
  collections with Ruby spellings`, without its title and return metadata;
  it returns `["ada","bo"]`.
- [NUC 134](nuc-0134.md) adds `collect(callback)` as exactly `map(callback)`
  and `select(callback)` as exactly `filter(callback)` on lists and class
  instance populations. All legacy forms remain available.
- Snapshot the receiver before evaluating every supplied argument once, left
  to right, including extras. Validate the first value as a function even on
  empty collections, then invoke it once per original item with only that
  item; extra callback parameters remain `null`.
- `collect` preserves each result as one item without flattening; `select`
  keeps original items by callback truthiness. Preserve order, duplicates,
  identities, dependency behavior, snapshots, errors, rollback and recovery.
- Missing or non-function callbacks retain the canonical
  `TypeError("map expects a function")` and
  `TypeError("filter expects a function")` labels, respectively.
- Ordinary names, property reads, callable object properties, instance
  methods and other receiver dispatch are unchanged. Null/undefined receivers
  still skip arguments. The AST, graph and rendered source retain the written
  `collect` or `select` name.
- Only formerly failing collection alias calls and catches of those errors
  change. These two familiar names add no Ruby blocks, enumerators, bang
  variants, receiver kinds, parser normalization or new callback semantics.
- The authoritative [alias section](../nucleoid.spec.md#ruby-collection-method-aliases)
  covers live lists, populations/class rules, canonical errors and rollback.

### Ruby enumerable method aliases

```
scores = [{who: "ana", pts: 7, teams: ["red"]}, {who: "bo", pts: 9, teams: ["blue", "red"]}, {who: "cy", pts: 7, teams: ["blue"]}]
board = scores.sort_by(s -> -s.pts).map(s -> s.who)
leader = scores.max_by(s -> s.pts).who
trailer = scores.min_by(s -> s.pts).who
teams = scores.flat_map(s -> s.teams).uniq()
assert: [board, leader, trailer, teams], [["bo", "ana", "cy"], "bo", "ana", ["red", "blue"]]
scores.push({who: "di", pts: 12, teams: ["green"]})
[board, leader, trailer, teams, scores.find_index(s -> s.pts > 8), scores.detect(s -> s.pts == 7).who]
```

- [NUC 220](nuc-0220.md) adds seven methods of Ruby's `Enumerable` to lists
  and class populations, as names of the accepted queries: `flat_map` is
  `flatMap`, `max_by` is `maxBy`, `min_by` is `minBy`, `sort_by` is
  `sortBy`, `find_index` is `findIndex`, `uniq` is `distinct` and `detect`
  is `find`.
- A call of an alias is its accepted spelling's call: the same arguments,
  result, liveness and errors, which name the accepted spelling, so
  `scores.max_by(5)` raises `TypeError("maxBy expects a function")`.
  `board`, `leader`, `trailer` and `teams` are declarations, so the new
  score derives them again: the last line holds
  `[["di", "bo", "ana", "cy"], "di", "ana", ["red", "blue", "green"], 1, "ana"]`,
  where `min_by` keeps `ana`, the first of the two smallest scores.
- Calls render as written: after
  `leader = scores.max_by(s -> s.pts).who`, the rule that `why` shows is
  `leader = scores.max_by(function()).who`. Only calls on lists and class
  populations change: objects and instances keep their own members,
  strings and numbers keep their errors, so `"abc".detect("b")` raises
  `TypeError("abc.detect is not a function")` where `"abc".find("b")`
  searches the text, and reads such as `scores.uniq` without a call stay
  undefined.
- These are Ruby's names, not Ruby's semantics: `uniq(f)` gives the
  distinct values of `f`, as `distinct(f)` does, where Ruby keeps the first
  item for each value; `find_index` takes a function only and gives `-1`
  when nothing matches; `max_by` and `min_by` take no count; keys compare
  as for `maxBy`, `minBy` and `sortBy`, and `sort_by` keeps items with
  equal keys in their order; Rust's comparators `(a, b) -> ...` read their
  second parameter as `null`; Ruby's blocks such as `{ |s| s.pts }` are
  not arguments; and a query runs when it is evaluated and stays live.
- This is the executable entry
  `Nucleoid keeps a leaderboard live with the Ruby names sort_by max_by min_by flat_map uniq find_index and detect`
  in `tests/reference.md`. The
  [root contract](../nucleoid.spec.md#ruby-enumerable-method-aliases) and
  its three entries define the results, liveness and rollback.

### Character list method aliases

```
word = "rust"
letters = word.chars()
spaced = word.toCharArray().join(" ")
backwards = word.ToCharArray().reverse().join("")
assert: [letters, spaced, backwards], [["r", "u", "s", "t"], "r u s t", "tsur"]
word = "kotlin"
[letters.length, spaced, backwards]
```

- [NUC 225](nuc-0225.md) adds the character list methods `chars()` of Rust
  and Ruby, `toCharArray()` of Java and Kotlin and `ToCharArray()` of C# to
  strings, as names of the accepted `split("")`: each gives a new list with
  one string for each character of the text, in order, and `[]` for `""`.
- Characters are Unicode scalar values, as `length`, indexing and
  `split("")` count them: `"a😀b".chars()` is `["a", "😀", "b"]`, a
  combining mark is an item of its own, and nothing is normalized. Java's,
  Kotlin's and C#'s arrays hold UTF-16 code units instead, where an emoji
  is two items.
- `letters`, `spaced` and `backwards` are declarations, so the new word
  derives them again, and the last line holds `6`, `"k o t l i n"` and
  `"niltok"`. A call of an alias is the accepted `split("")`: the same
  result, reads, liveness and rollback. Calls render as written: after
  `letters = word.chars()`, the rule that `why` shows is
  `letters = word.chars()`.
- Only a call without an argument maps. With an argument, such as C#'s
  start and length, a call keeps the error of an unknown method:
  `"rust".ToCharArray(0, 2)` raises
  `TypeError("rust.ToCharArray is not a function")`. Only strings change:
  lists, numbers, objects, instances and class names keep their readings,
  an object's own `chars` method keeps running, and reads such as
  `word.chars` without a call stay undefined.
- This is the executable entry
  `Nucleoid keeps a word's letters live with chars toCharArray and ToCharArray`
  in `tests/reference.md`. The
  [root contract](../nucleoid.spec.md#character-list-method-aliases) and
  its three entries define the results, liveness and rollback.

### NumPy and pandas method aliases

```
returns = [0.5, 0.25, 0.5]
typical = returns.mean()
growth = returns.prod(r -> 1 + r)
levels = returns.unique()
assert([typical, growth, levels], [0.4166666666666667, 2.8125, [0.5, 0.25]])
returns.push(1)
[typical, growth, levels]
```

- [NUC 239](nuc-0239.md) adds the method names `mean`, `prod` and `unique`
  of NumPy and pandas, which R, Julia and MATLAB also use as function
  names, to lists and class populations, as names of the accepted queries:
  `mean` is `average`, `prod` is `product` and `unique` is `distinct`.
- A call of an alias is its accepted spelling's call: the same arguments,
  result, liveness and errors, which name the accepted spelling, so
  `returns.prod(3)` raises `TypeError("product expects a function")`.
  `typical`, `growth` and `levels` are declarations, so the new return
  derives them again: the last line holds `[0.5625, 5.625, [0.5, 0.25, 1]]`.
- Calls render as written: after `growth = returns.prod(r -> 1 + r)`, the
  rule that `why` shows is `growth = returns.prod(function())`. Only calls
  on lists and class populations change. On a class name the population
  query runs even when the instances declare a method of such a name,
  which each instance keeps calling; objects and instances keep their own
  members, strings and numbers keep their errors, so `"abc".unique()`
  raises `TypeError("abc.unique is not a function")`; variables and
  functions named `mean`, `prod` or `unique` keep their meaning; and reads
  such as `returns.mean` without a call stay undefined.
- These are NumPy's and pandas' names with the accepted meanings:
  `unique()` keeps the order of first appearance, as pandas' `unique`
  does, where NumPy's `np.unique` sorts, and `unique(f)` gives the
  distinct values of `f`; a `null` item counts as `0`, where pandas skips
  missing values, and `NaN` items are kept apart; an axis or a keyword
  argument is not an option, so `returns.mean(0)` raises
  `TypeError("average expects a function")`; and a query runs when it is
  evaluated and stays live.
- `var` and `std` are not added, since NumPy divides by the count, as
  `variance` and `stdev` do, while pandas divides by one less; neither are
  `nunique`, `cumprod`, `argmax`, `argmin`, `tolist`, `head`, `tail`, a
  global `mean(xs)` or `mean of xs`, which keep their accepted errors.
- This is the executable entry
  `Nucleoid keeps a portfolio's mean return growth and return levels live with the NumPy and pandas names mean prod and unique`
  in `tests/reference.md`. The
  [root contract](../nucleoid.spec.md#numpy-and-pandas-method-aliases) and
  its three entries define the results, liveness and rollback.

### Reactive flat mapping

- Accepted [NUC 41](nuc-0041.md) specifies `list.flatMap(callback)` and
  `ClassName.flatMap(callback)` as the same shared read-only list query.
- Snapshot the receiver before arguments, evaluate every supplied expression
  left to right (including unused extras), then validate the first value as
  a function. A missing or non-function callback raises exactly
  `TypeError("flatMap expects a function")`, including on empty inputs.
- Invoke once per snapshotted item, in order, with only that item as the
  argument, as for `map`. Missing callback parameters remain `null`;
  no index, receiver argument, closure capture or automatic `this` is added.
- Flatten a returned list exactly one level, preserving deeper lists,
  duplicates and object/function identities; other values contribute one item,
  and an empty returned list contributes none. The query itself never writes
  its receiver, although callbacks retain their normal effects.
- Returning null or undefined does not manufacture a read. Actual null reads
  still affect enclosing assignment settlement; missing/deleted reads retain
  their existing behavior. A null/undefined receiver keeps ordinary method
  routing, including skipping argument evaluation.
- Callback/member reads, population changes, redefinitions, `.value`
  snapshots, obsolete dependency removal, errors, rollback and recovery use
  the existing machinery. A frozen function keeps its definition, not a
  frozen copy of state read from its body.
- The executable reference entry `Nucleoid flat maps live related collections`
  tracks team-tag updates. The root
  [specification](../nucleoid.spec.md#reactive-flat-mapping) also covers ordered
  projection, list mutation, population growth, snapshots and failed redefinition.
- `map`, `reduce`, `concat` and custom object/instance/global bindings named
  `flatMap` remain available unchanged. Native methods do not gain first-class
  bound-property lookup, recursion, a depth option or a feature-specific cap.
- The accepted map/reduce/concat composition can read a null intermediate
  through its reducer; native flat mapping adds no artificial read to emulate
  that effect. Intentional runtime-call RHS rewrites change AST and canonical
  graph source; full-AST/graph-source equality is not promised.

### Reactive list flattening

```
pallets = [[["bolt", "nut"], ["gear"]], [["cog"]]]
crates = pallets.flat()
parts = pallets.flat(2)
assert(crates, [["bolt", "nut"], ["gear"], ["cog"]])
assert(parts, ["bolt", "nut", "gear", "cog"])
pallets.push([["pin"], ["rod", "nib"]])
assert(parts, ["bolt", "nut", "gear", "cog", "pin", "rod", "nib"])
crates.length
```

- This is the complete `Nucleoid flattens nested lists with flat` program in
  `tests/reference.md`, without its title and expected-return metadata; it
  returns `5`.
- [NUC 103](nuc-0103.md) adds JavaScript's `Array.prototype.flat`
  to lists and class populations as a read-only list query beside `flatMap`.
  `list.flat()` is `list.flat(1)`, exactly `list.flatMap(v => v)`: a list
  item contributes its items, and any other item contributes itself, with
  order, duplicates and identities kept.
- `list.flat(n)` is exactly `n` such steps, `list.flat(0)` is a copy, exactly
  `list.map(v => v)`, and `list.flat(Number.POSITIVE_INFINITY)` flattens every
  level; `Infinity` is not a defined name, so `list.flat(Infinity)` keeps
  raising `ReferenceError`. A missing depth is 1; any other depth converts as
  the index of `at` does, so fractions truncate, and NaN, text that is not a
  number and `null` are 0. A depth of 0 or less flattens nothing, and
  arguments after the depth are evaluated and ignored.
- Each flattened level is read as the identity callback reads its parameter,
  so a `null` item at a level the call flattens makes the declaration settle
  to `null`, as its `flatMap` spelling does.
- A declaration holding the call follows later changes of its receiver, its
  depth and a population, and failed transactions restore it. `why` shows the
  written call, so `flat` and its `flatMap` spelling are different graph
  keys. A class population's items are instances, so `Name.flat()` is its
  instance list.
- Flattening walks an explicit worklist with no recursion over runtime
  values, at a cost linear in the items it visits.
- Only calls of `flat` on lists and populations change; they raised
  `TypeError("<receiver>.flat is not a function")`. `list.flat` without a call,
  objects and instances with their own `flat`, and every other receiver keep
  their accepted behavior. The authoritative contract is the
  [reactive list flattening](../nucleoid.spec.md#reactive-list-flattening)
  section.

### In-place list sorting

```
scores = [30, 10, 20]
ranked = scores.slice().sort((-))
best = scores.sort((a, b) => b - a)[0]
assert(scores, [30, 20, 10])
assert(ranked, [10, 20, 30])
assert(best, 30)
scores.push(40)
assert(scores, [40, 30, 20, 10])
assert(ranked, [10, 20, 30, 40])
assert(best, 40)
assert([3, 1, 2].sort(), [1, 2, 3])
scores
```

- This is the complete `Nucleoid sorts lists in place` program in
  `tests/reference.md`, without its title and expected-return metadata; it
  returns `[40,30,20,10]`.
- [NUC 58](nuc-0058.md) makes `sort` reorder a writable receiver in place and
  return the sorted list, as JavaScript's `Array.prototype.sort` does. `sort`
  used to return a sorted copy and leave every receiver unchanged; the change
  for writable receivers is deliberate.
- Ordering is unchanged. A comparator places each item, in input order, before
  the first placed item it compares below zero, so equal items keep their
  order. Without a function argument, items order stably by their string
  forms: `[10, 9, 1]` sorts to `[1, 10, 9]`.
- Writable receivers are variables, parameter and loop bindings, and real
  object properties, including members reached through `this`, `self`,
  `$Class`, a call result or a version-selected object. The write appends a
  version when the order changes and re-runs dependents, as `push`, `pop` and
  `shift` do; the receiver is read once and never evaluated again to write.
- List literals, call results such as `scores.slice()`, indexes such as
  `grid[0]`, `.value` snapshots, selected versions such as `scores@first`, and
  class populations such as `Item.sort(comparator)` keep returning a sorted
  copy and write nothing. Sort `scores.slice()` to keep the source order.
- Lists are values, so sorting a parameter or loop binding leaves the list it
  was copied from unchanged.
- A `sort` in a declaration is a standing sort: `best = scores.sort(comparator)[0]`
  keeps `scores` sorted whenever it, the comparator or what the comparator
  reads changes. Two standing sorts of one list with different orders re-run
  each other and raise `TypeError("Propagation did not settle")`.
- The authoritative contract is the
  [in-place list sorting](../nucleoid.spec.md#in-place-list-sorting) section.

### Instance list ranges and list queries

```
class Task(title, done):
    this.title = title
    this.done = done
plan = Task("plan", true)
build = Task("build", false)
recent = Task[-1:]
everyone = Task.list()
pending = Task.findIndex(task => not task.done)
newest = Task.at(-1).title
assert(recent, [build])
assert(everyone, Task.all())
assert(pending, 1)
ship = Task("ship", false)
assert(recent, [ship])
assert(everyone, [plan, build, ship])
assert(newest, "ship")
build.done = true
assert(pending, 2)
assert(Task.lastIndexOf(build), 1)
everyone.map(task => task.title)
```

- This is the complete
  `Nucleoid reads instance lists with ranges and list queries` program in
  `tests/reference.md`, without its title and expected-return metadata; it
  returns `["plan","build","ship"]`.
- [NUC 61](nuc-0061.md) lets a class's instance list take list ranges:
  `Task[start:end]` returns its instances in population order with the bound
  rules of list slices, equals `Task.slice(start, end)`, and depends on the
  population and its bounds. `Task.list()` and `Task.all()` return every
  instance; plain lists have neither method.
- A range also takes a step after a second colon: `Task[::2]` takes every
  other instance in population order ([Stepped slices](#stepped-slices)).
- Lists and instance lists gain `at`, `lastIndexOf`, `findIndex`, `findLast`
  and `findLastIndex`, beside the existing `includes`, `indexOf`, `concat` and
  `slice`. All are read-only and live: a declaration follows the list or
  population, its arguments and what its callback reads.
- `at(index)` truncates the index and counts a negative one from the end, as
  in JavaScript. Outside the receiver it returns what bracket indexing returns
  there: undefined for a list, stored as `null`, and `null` for an instance
  list. `findLast` and `findLastIndex` search from the last item back, and the
  searches return `null` or `-1` when nothing matches, as `find` returns
  `null`.
- `includes`, `indexOf` and `lastIndexOf` use the deep equality of `assert`,
  so lists and objects match on their contents and distinct instances never
  match each other; a JavaScript `fromIndex` is ignored. `concat` spreads list
  arguments one level and appends any other value, including an instance list
  named by its class, as one item.
- The authoritative contract is the
  [instance list ranges and list queries](../nucleoid.spec.md#instance-list-ranges-and-list-queries)
  section.

### List and population sums

```
scores = [3, 4, 5]
total = scores.sum()
squares = scores.sum(score -> score * score)
class Order(amount): this.amount = amount
first = Order(20)
revenue = Order.sum(order -> order.amount)
assert(total, 12)
assert(squares, 50)
assert(revenue, 20)
scores.push(8)
second = Order(15)
assert(total, 20)
assert(squares, 114)
assert(revenue, 35)
scores = []
assert(total, 0)
revenue
```

- This is the complete
  `Nucleoid totals lists and populations with sum` program in
  `tests/reference.md`, without its title and expected-return metadata; it
  returns `35`.
- [NUC 68](nuc-0068.md) adds `sum()` and `sum(selector)` to lists and class
  instance lists. The values are converted to numbers and added left to right
  from `0`, so a list of numbers totals exactly what
  `reduce((total, item) => total + item, 0)` returns, and an empty list or
  class totals `0`.
- Values convert as for `-`, `*` and the Math helpers: `true` counts `1`;
  `null`, `""` and `[]` count `0`; a numeric string counts its number; objects
  and other strings are NaN. An undefined value makes the total undefined,
  stored as `null`. A `null` item counts `0` without settling a declaration to
  `null`, while the reads inside a selector follow the existing rules.
- The selector is called once per item, in order, with only the item, as
  `map` calls its callback. A supplied selector that is not a function,
  including `null`, raises `TypeError("sum expects a function")`, even on an
  empty receiver.
- Sums are read-only and live: a declaration follows the list or population,
  the arguments and what the selector reads, in class-level rules too. On a
  class name, `Name.sum(...)` is the population query even when the class
  declares an instance method `sum`; instances keep calling the method.
- The authoritative contract is the
  [list and population sums](../nucleoid.spec.md#list-and-population-sums)
  section.

### List and population extremes

```
scores = [9, 3, 7]
best = scores.max()
worst = scores.min()
class Bid(amount): this.amount = amount
Bid(40)
top = Bid.max(bid -> bid.amount)
assert(best, 9)
assert(worst, 3)
assert(top, 40)
scores.push(12)
scores.shift()
Bid(65)
Bid(50)
assert(best, 12)
assert(worst, 3)
assert(top, 65)
scores = []
assert(best, Number.NEGATIVE_INFINITY)
top
```

- This is the complete
  `Nucleoid finds extremes of lists and populations with max and min`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `65`.
- [NUC 69](nuc-0069.md) adds `max()`, `min()`, `max(selector)` and
  `min(selector)` to lists and class instance lists. The result is
  `Math.max` or `Math.min` applied to the values in receiver order, so an
  empty list or class gives `-Infinity` for `max` and `Infinity` for `min`.
- The result is always a number: values convert as for `-`, `*` and the Math
  helpers, so `["10", "9"].max()` is `10`, `true` counts `1`, `null` counts
  `0`, and objects and other strings make the result NaN. An undefined value
  makes the result undefined, stored as `null`. A `null` item counts `0`
  without settling a declaration to `null`, while the reads inside a selector
  follow the existing rules.
- A tie between `0` and `-0` gives the same result as `Math.max` or
  `Math.min` on the same values in the same order; the language does not
  otherwise fix the sign of a zero tie. The current x86-64 reference build
  keeps the later zero, so there `[0, -0].max()` is `-0`, where JavaScript's
  `Math.max(0, -0)` is `0`.
- The selector is called once per item, in order, with only the item, as
  `map` calls its callback. A supplied selector that is not a function,
  including `null`, raises `TypeError("max expects a function")` or
  `TypeError("min expects a function")`, even on an empty receiver.
- Extremes are read-only and live: a declaration follows the list or
  population, the arguments and what the selector reads, in class-level
  rules too. On a class name, `Name.max(...)` and `Name.min(...)` are
  population queries even when the class declares instance methods `max` or
  `min`; instances keep calling the methods.
- The authoritative contract is the
  [list and population extremes](../nucleoid.spec.md#list-and-population-extremes)
  section.

### Kotlin aggregate method aliases

```
cart = [{qty: 2, price: 3}, {qty: 1, price: 8}]
total = cart.sumOf(line -> line.qty * line.price)
class Bid(amount): this.amount = amount
Bid(40)
Bid(65)
top = Bid.maxOf(bid -> bid.amount)
low = Bid.minOf(bid -> bid.amount)
assert: [total, top, low], [14, 65, 40]
cart.push({qty: 3, price: 2})
Bid(25)
[total, top, low]
```

- This is the complete
  `Nucleoid totals a cart and bounds bids with the Kotlin names sumOf maxOf and minOf`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `[20, 65, 25]`.
- [NUC 183](nuc-0183.md) adds Kotlin's `sumOf`, `maxOf` and `minOf` as
  method aliases of `sum`, `max` and `min`. A call of an alias is exactly the
  same call of its original, on the same receivers, lists and class instance
  lists, with the same arguments: no argument, or a selector.
- The result, the empty receiver's `0`, `-Infinity` and `Infinity`, the
  dependencies, live re-evaluation in declarations and class-level rules,
  and rollback are the original's. A selector that is not a function raises
  the original's error, which names the original:
  `TypeError("sum expects a function")`, `TypeError("max expects a function")`
  or `TypeError("min expects a function")`.
- A call renders as written: after `t = xs.sumOf()`, the rule that `why`
  reports is `t = xs.sumOf()`. On a class name the aliases are population
  queries even when the class declares instance methods of the same names;
  instances keep calling the methods.
- Only calls change: `xs.sumOf` without a call stays undefined, object
  properties and instance methods named `sumOf`, `maxOf` or `minOf` keep
  their meaning, and no global name is added, so `x is sumOf` still reads the
  text `"sumOf"`. `maxOfOrNull`, `minOfOrNull` and `averageOf` are not added.
- The authoritative contract is the
  [Kotlin aggregate method aliases](../nucleoid.spec.md#kotlin-aggregate-method-aliases)
  section.

### List and population distinct values

```
tags = ["red", "blue", "red"]
colors = tags.distinct()
lengths = tags.distinct(tag -> tag.length)
class Tile(color): this.color = color
Tile("red")
Tile("green")
Tile("red")
palette = Tile.distinct(tile -> tile.color)
assert(colors, ["red", "blue"])
assert(lengths, [3, 4])
assert(palette, ["red", "green"])
tags.push("green")
tags.shift()
Tile("blue")
assert(colors, ["blue", "red", "green"])
assert(lengths, [4, 3, 5])
assert(palette, ["red", "green", "blue"])
tags = []
assert(colors, [])
palette.length
```

- This is the complete
  `Nucleoid lists the distinct values of lists and populations` program in
  `tests/reference.md`, without its title and expected-return metadata; it
  returns `3`.
- [NUC 71](nuc-0071.md) adds `distinct()` and `distinct(selector)` to lists
  and class instance lists. The result is a new list of the items, or of the
  selected values, without repeats, keeping each first occurrence in receiver
  order, and an empty list or class gives `[]`. `xs.distinct(selector)` equals
  `xs.map(selector).distinct()`.
- Repeats are decided by the deep equality of `assert`, `includes` and
  `indexOf`, and values are never converted: `1`, `"1"` and `true` stay three
  values, `null` and undefined are one, `0` and `-0` are one with the first
  kept, every NaN is kept, records match on their contents and instances only
  themselves. A `null` item is kept without settling a declaration to `null`,
  while the reads inside a selector follow the existing rules.
- The selector is called once per item, in order, with only the item, as
  `map` calls its callback. A supplied selector that is not a function,
  including `null`, raises `TypeError("distinct expects a function")`, even on
  an empty receiver.
- Distinct values are read-only and live: a declaration follows the list or
  population, the arguments and what the selector reads, in class-level rules
  too, but not the properties of the objects it compares. On a class name,
  `Name.distinct(...)` is the population query even when the class declares
  an instance method `distinct`; instances keep calling the method.
- The authoritative contract is the
  [list and population distinct values](../nucleoid.spec.md#list-and-population-distinct-values)
  section.

### List and population predicate counts

```
numbers = [1, 4, 7, 10]
limit = 5
large = numbers.count(number -> number > limit)
assert: large, 2
numbers.push(12)
assert: large, 3
class Job(done): this.done = done
pending = Job.count(job -> not job.done)
first = Job(false)
second = Job(true)
assert: pending, 1
second.done = false
assert: pending, 2
delete first.done
delete first
assert: pending, 1
limit = 9
assert: large, 2
```

- This is the complete `Nucleoid counts matching items and instances`
  program in `tests/reference.md`, without its title.
- [NUC 73](nuc-0073.md) adds `count(predicate)` to every list or class
  population receiver supported by `filter`, including class aliases. It
  returns the Number from `filter(predicate).length` without allocating the
  filtered result list; a valid empty receiver gives `0`.
- The predicate is called once per item, in receiver order, with only the
  item and the truthiness rules of `filter`. It visits every item without
  short-circuiting. A missing or non-function predicate, including `null`,
  raises `TypeError("count expects a function")`, even on an empty receiver;
  there is no no-argument overload.
- The receiver snapshot precedes argument evaluation. All supplied arguments,
  including ignored extras, run once, left to right. Counts inherit `filter`'s
  dependencies, nullish reads, deferred declarations, `.value`, state versions,
  callback errors and rollback; a null or undefined receiver skips arguments
  and yields undefined.
- Counts stay live in declarations and class-level rules. Bindings, properties
  and instance methods named `count` keep their behavior, while
  `Name.count(predicate)` on a class or class alias queries its population.
  All accepted `filter(predicate).length` forms remain unchanged.
- The authoritative contract is the
  [list and population predicate counts](../nucleoid.spec.md#list-and-population-predicate-counts)
  section.

### List and population modes

```
sizes = ["M", "XL", "M", "XL"]
top = sizes.mode()
width = sizes.mode(size -> size.length)
class Vote(choice): this.choice = choice
Vote("tea")
Vote("coffee")
Vote("coffee")
favorite = Vote.mode(vote -> vote.choice)
assert(top, "M")
assert(width, 1)
assert(favorite, "coffee")
sizes.shift()
Vote("tea")
Vote("tea")
assert(top, "XL")
assert(width, 2)
assert(favorite, "tea")
sizes = []
assert(top, null)
favorite
```

- This is the complete
  `Nucleoid finds the most frequent items of lists and populations` program
  in `tests/reference.md`, without its title and expected-return metadata;
  it returns `"tea"`.
- [NUC 75](nuc-0075.md) adds `mode()` and `mode(selector)` to lists and
  class instance lists. The result is the most frequent item, or selected
  value, itself; on a tie, the one that comes first in receiver order wins,
  so `[3, 4, 4, 3].mode()` is `3`. An empty list or class gives undefined,
  which a declaration stores as `null`. `xs.mode(selector)` equals
  `xs.map(selector).mode()`.
- Items are counted against the values `distinct` keeps, with the deep
  equality of `assert`, `includes` and `indexOf`, and never converted:
  `1`, `"1"` and `true` stay three values, `null` and undefined are one,
  `0` and `-0` are one with the first returned, every NaN, function and
  regular expression counts once on its own, records match on their contents
  and instances only themselves. The mode of a nonempty receiver is always
  one of the values that `distinct` keeps, and an item that matches several
  of them counts only for the earliest.
- The selector is called once per item, in order, with only the item, as
  `map` calls its callback. A supplied selector that is not a function,
  including `null`, raises `TypeError("mode expects a function")`, even on an
  empty receiver.
- Modes are read-only and live: a declaration follows the list or
  population, the arguments and what the selector reads, in class-level rules
  too, but not the properties of the objects it compares. On a class name,
  `Name.mode(...)` is the population query even when the class declares an
  instance method `mode`; instances keep calling the method.
- The authoritative contract is the
  [list and population modes](../nucleoid.spec.md#list-and-population-modes)
  section.

### Noun list queries with of

```
sizes = ["M", "XL", "M", "XL"]
top = mode of sizes
class Order(amount): this.amount = amount
Order(20)
Order(45)
revenue = sum of Order.map(order -> order.amount)
largest = max of Order.map(order -> order.amount)
assert(top, "M")
assert(revenue, 65)
assert(largest, 45)
sizes.shift()
Order(80)
assert(top, "XL")
assert(revenue, 145)
assert(largest, 80)
assert(max of sizes.map(size -> size.length), sizes.max(size -> size.length))
largest
```

- This is the complete
  `Nucleoid reads list and population queries named by nouns with of`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `80`.
- Revision 2 of [NUC 75](nuc-0075.md) adds `NOUN of OPERAND` for the four
  list queries named by nouns: `sum`, `max`, `min` and `mode`. Queries named
  by verbs keep the method call, as `xs.sort()` and `xs.push(x)` do.
- `NOUN of OPERAND` means exactly `OPERAND.NOUN()`: the same receivers,
  results, errors, evaluation order and null-receiver route, and the same
  dependencies and liveness in declarations and class-level rules, such as
  `$Obj.fill_color = mode of $Obj.parts`. The noun never reads a binding:
  after `def sum(values): return 0`, `sum of [1, 2]` is still `3`.
- It is a prefix operator like `-` and `typeof`: its operand takes the whole
  postfix chain, `sum of xs.map(f)`, and binary operators end it,
  `sum of xs + 1` is `(sum of xs) + 1`. It applies to a whole power, so
  `sum of xs ** 2` is `sum of (xs ** 2)`; write `(sum of xs) ** 2` to square a
  total.
- A selector stays a method argument, `xs.max(selector)`, which equals
  `max of xs.map(selector)` for every function selector.
- `for mode of rows:` still names its loop variable `mode`. At the top level
  of a template interpolation, `${sum of xs}` still reads the name `sum`;
  write `${(sum of xs)}` for the query.
- The query renders as written: `why` explains `top = mode of sizes` as
  `top = mode of sizes`, and `(mode of words).length` keeps its parentheses.
- The authoritative contract is the
  [noun list queries with of](../nucleoid.spec.md#noun-list-queries-with-of)
  section.

### List and population extreme items

```
scores = [{name: "ana", points: 9}, {name: "ben", points: 3}, {name: "cy", points: 9}, {name: "dan", points: 3}]
best = scores.maxBy(score -> score.points)
worst = scores.minBy(score -> score.points)
class Bid(who, amount):
    this.who = who
    this.amount = amount
Bid("ada", 40)
top = Bid.maxBy(bid -> bid.amount)
assert(best.name, "ana")
assert(worst.name, "ben")
assert(top.who, "ada")
scores.push({name: "eve", points: 1})
scores.shift()
Bid("bo", 65)
Bid("cy", 50)
assert(best.name, "cy")
assert(worst.name, "eve")
assert(top.who, "bo")
scores = []
assert(best, null)
top.who
```

- This is the complete
  `Nucleoid finds the extreme items of lists and populations with maxBy and minBy`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `"bo"`.
- [NUC 77](nuc-0077.md) adds `maxBy(selector)` and `minBy(selector)` to lists
  and class instance lists. The result is the first item whose selected key
  is the largest, or the smallest, and it is the item itself. On a tie the
  item that comes first wins, so `best` is `ana` beside `cy` and `worst` is
  `ben` beside `dan`. An empty list or class gives undefined, which a
  declaration stores as `null`.
- Keys compare as `>` and `<` compare them: two strings as text and every
  other pair as numbers, so dates compare by time. A key that cannot be
  compared with itself, such as undefined, NaN or an object, makes the result
  undefined. For keys that are not strings, the key of `xs.maxBy(f)` converts
  to `xs.max(f)` and the key of `xs.minBy(f)` to `xs.min(f)`.
- The selector is required and is called once per item, in order, with only
  the item. A missing selector, or one that is not a function, including
  `null`, raises `TypeError("maxBy expects a function")` or
  `TypeError("minBy expects a function")`, even on an empty receiver.
- Extreme items are read-only and live: a declaration follows the list or
  population, the arguments and what the selector reads, in class-level rules
  too. On a class name, `Name.maxBy(...)` is the population query even when
  the class declares an instance method `maxBy`; instances keep calling the
  method.
- The authoritative contract is the
  [list and population extreme items](../nucleoid.spec.md#list-and-population-extreme-items)
  section.

### List and population sorting by key

```
scores = [{name: "ben", points: 3}, {name: "ana", points: 9}, {name: "dan", points: 5}, {name: "cy", points: 9}]
ranked = scores.sortBy(score -> -score.points)
class Bid(who, amount):
    this.who = who
    this.amount = amount
Bid("ada", 40)
Bid("bo", 65)
book = Bid.sortBy(bid -> bid.amount)
assert(ranked.map(score -> score.name), ["ana", "cy", "dan", "ben"])
assert(book.map(bid -> bid.who), ["ada", "bo"])
scores.push({name: "eve", points: 7})
Bid("col", 50)
assert(ranked.map(score -> score.name), ["ana", "cy", "eve", "dan", "ben"])
assert(book.map(bid -> bid.who), ["ada", "col", "bo"])
assert(scores[0].name, "ben")
book[1].who
```

- This is the complete
  `Nucleoid sorts lists and populations by key with sortBy` program in
  `tests/reference.md`, without its title and expected-return metadata; it
  returns `"col"`.
- [NUC 105](nuc-0105.md) adds `sortBy(selector)` to lists and class instance
  lists. The result is a new list of the items themselves in ascending order
  of their selected keys, and items with equal keys keep their receiver
  order, so `ana` stays before `cy`. A negated key, such as
  `score -> -score.points`, sorts in descending order. An empty list or class
  gives `[]`.
- The receiver is never written: `scores` keeps its own order, where `sort`
  reorders a writable list in place.
- Keys compare as `<` compares them: two strings as text and every other pair
  as numbers, so dates compare by time. When every key can be compared with
  itself, `xs.sortBy(f)` is exactly
  `xs.map(x -> [f(x), x]).sort((a, b) -> a[0] < b[0] ? -1 : 0).map(p -> p[1])`.
  A key that cannot be compared with itself, such as undefined, NaN or an
  object, makes the result undefined, which a declaration stores as `null`.
- The selector is required and is called once per item, in order, with only
  the item. A missing selector, or one that is not a function, including
  `null`, raises `TypeError("sortBy expects a function")`, even on an empty
  receiver.
- Sorted lists are read-only and live: a declaration follows the list or
  population, the arguments and what the selector reads, in class-level rules
  too. On a class name, `Name.sortBy(...)` is the population query even when
  the class declares an instance method `sortBy`; instances keep calling the
  method.
- The authoritative contract is the
  [list and population sorting by key](../nucleoid.spec.md#list-and-population-sorting-by-key)
  section.

### List and population partitions

```
scores = [72, 45, 90, 58]
passing = scores.partition(score -> score >= 60)
class Bid(who, amount):
    this.who = who
    this.amount = amount
ada = Bid("ada", 40)
Bid("bo", 65)
book = Bid.partition(bid -> bid.amount > 50)
assert(passing, [[72, 90], [45, 58]])
assert(book.map(side -> side.map(bid -> bid.who)), [["bo"], ["ada"]])
scores.push(61, 12)
Bid("col", 30)
ada.amount = 70
assert(passing, [[72, 90, 61], [45, 58, 12]])
assert(book.map(side -> side.map(bid -> bid.who)), [["ada", "bo"], ["col"]])
assert(scores[0], 72)
book[1][0].who
```

- This is the complete
  `Nucleoid partitions lists and populations with partition` program in
  `tests/reference.md`, without its title and expected-return metadata; it
  returns `"col"`.
- [NUC 108](nuc-0108.md) adds `partition(predicate)` to lists and class
  instance lists. The result is a list of two lists: the items the predicate
  keeps, as `filter` keeps them, then every other item, each list in receiver
  order and each item the item itself. An empty list or class gives
  `[[], []]`.
- The predicate's result decides by truthiness, as for `filter`, so the second
  list is exactly what `filter(item -> not predicate(item))` keeps. A negated
  comparison is not always that complement: NaN, undefined, as a missing
  property reads, objects and strings that are not numeric fail both
  `item > 4` and `item <= 4`.
- For a predicate without side effects, `xs.partition(p)` is exactly
  `[xs.filter(p), xs.filter(item -> not p(item))]`, which calls the predicate
  twice for every item where `partition` calls it once.
- The predicate is required and is called once per item, in order, with only
  the item. A missing predicate, or one that is not a function, including
  `null`, raises `TypeError("partition expects a function")`, even on an empty
  receiver.
- Partitions are read-only and live: a declaration follows the list or
  population, the arguments and what the predicate reads, in class-level rules
  too, so an item moves to the other list when what its predicate reads
  changes, as `ada` does here. On a class name, `Name.partition(...)` is the
  population query even when the class declares an instance method
  `partition`; instances keep calling the method.
- The authoritative contract is the
  [list and population partitions](../nucleoid.spec.md#list-and-population-partitions)
  section.

### List and population clusters

```
class Person
lea = Person() kim = Person() ada = Person(friend=kim)
tom = Person(parent=lea, friend=kim) sam = Person()
circles = Person.clusters((a, b) -> a.parent == b or a.friend == b)
assert: circles[1], [sam]
delete ada.friend assert: circles, [[lea, kim, tom], [ada], [sam]]
```

- This is the complete
  `Nucleoid links people through parents and friends into circles with clusters`
  program in `tests/reference.md`, without its title.
- [NUC 291](nuc-0291.md) adds `clusters(function)` to lists and class instance
  lists. It lists the items that belong together, one list for each group.
- A function of two items is a relation: it says whether they are linked. Here
  a person is linked to the parent and to the friend that the person names. One
  side is enough, so Lea and Kim name nobody. Links carry on through other
  people: Tom names both Lea and Kim, and Ada names Kim, so the four form one
  circle, and Sam is alone. When the friendship of Ada and Kim ends, Ada is
  alone too, while Tom still holds Lea and Kim together.
- A function of one item gives a key: `Order.clusters(order -> order.customer)`
  lists the orders of each customer. Keys compare as `distinct` compares
  values, and all items that never got a key form one cluster.
- Every item is in exactly one cluster. The clusters come in the order of their
  first items, and the items of a cluster in receiver order. An item that is
  linked to no other is a cluster of its own, and an empty list or class gives
  `[]`.
- The function is required. A missing one, or an argument that is not a
  function, including `null`, raises
  `TypeError("clusters expects a function")`, even on an empty receiver.
- Clusters are read-only and live: a declaration follows the list or
  population, the arguments and what the function reads, in class-level rules
  too, so clusters join and split as the facts change. On a class name,
  `Name.clusters(...)` is the population query even when the class declares an
  instance method `clusters`; instances keep calling the method.
- Limits:
  - A key is read once per item, but a relation over `n` items is called for up
    to `n * (n - 1)` ordered pairs, again whenever something it depends on
    changes.
  - A long chain of links joins items that are far apart.
  - A second parameter is another item, never an index.
  - A declaration that reads an explicit `null` as a key is `null` as a whole;
    `order.customer ?? "none"` keeps the clusters.
  - The result holds the items and not their keys. The first item of a cluster
    still tells its key.
- The authoritative contract is the
  [list and population clusters](../nucleoid.spec.md#list-and-population-clusters)
  section.

### List and population averages

```
scores = [70, 85, 90]
mean = scores.average()
passing = scores.filter(score -> score >= 80).average()
class Student(name, points, total):
    this.name = name
    this.points = points
    this.total = total
grade = Student.average(student -> student.points / student.total * 100)
Student("ana", 45, 50)
bo = Student("bo", 30, 50)
assert(mean, 81.66666666666667)
assert(passing, 87.5)
assert(grade, 75)
scores.push(95)
bo.points = 40
Student("cy", 20, 40)
assert(mean, 85)
assert(passing, 90)
assert(grade, 73.33333333333333)
scores = []
assert(Number.isNaN(mean), true)
grade
```

- This is the complete
  `Nucleoid averages lists and populations with average` program in
  `tests/reference.md`, without its title and expected-return metadata; it
  returns `73.33333333333333`.
- [NUC 80](nuc-0080.md) adds `average()` and `average(selector)` to lists and
  class instance lists. The result is exactly `sum(...)` divided by `length`
  with the same arguments, using the division of `/`, so a list of numbers
  averages bit for bit to `xs.sum() / xs.length`, and an empty list or class
  averages to NaN, the value of `0 / 0`.
- Values convert as `sum` converts them, and every item counts toward the
  divisor: `[2, null].average()` is `1`. An undefined value makes the mean
  undefined, stored as `null`. A `null` item counts `0` without settling a
  declaration to `null`, while the reads inside a selector follow the existing
  rules.
- The selector is called once per item, in order, with only the item. A
  supplied selector that is not a function, including `null`, raises
  `TypeError("average expects a function")`, even on an empty receiver.
- Averages are read-only and live: a declaration follows the list or
  population, the arguments and what the selector reads, in class-level rules
  too. On a class name, `Name.average(...)` is the population query even when
  the class declares an instance method `average`; instances keep calling the
  method. `average` is not a noun query, so `average of xs` stays a syntax
  error.
- The authoritative contract is the
  [list and population averages](../nucleoid.spec.md#list-and-population-averages)
  section.

### List and population medians

```
times = [42, 120]
typical = times.median()
class Runner(name, laps):
    this.name = name
    this.laps = laps
Runner("ana", [61, 58, 102])
bo = Runner("bo", [66, 64])
pace = Runner.median(runner -> runner.laps.median())
assert(typical, 81)
assert(pace, 63)
times.push(35)
bo.laps.push(59)
Runner("cy", [110])
assert(typical, 42)
assert(pace, 64)
pace
```

- This is the complete
  `Nucleoid finds the medians of lists and populations with median` program
  in `tests/reference.md`, without its title and expected-return metadata;
  it returns `64`.
- [NUC 84](nuc-0084.md) adds `median()` and `median(selector)` to lists and
  class instance lists. The values are ordered as numbers by a stable sort of
  a private copy: an odd count gives the middle value itself and an even count
  `(lower + upper) / 2`, so `[4, 1, 3, 2].median()` is `2.5`. The receiver is
  never sorted or written.
- Values convert as `sum` converts them. An empty list or class and any value
  that converts to NaN give NaN. An undefined value makes the median
  undefined, stored as `null`, and wins over a NaN value, as in `average`. A
  `null` item counts `0` without settling a declaration to `null`, while the
  reads inside a selector follow the existing rules.
- `0` and `-0` keep their receiver order, an odd count keeps the middle
  value's sign, and `[-0, -0].median()` is `-0` where `average()` gives `0`.
  `[1e308, 1e308].median()` overflows to `Infinity`, and `-Infinity` beside
  `Infinity` gives NaN.
- The selector is called once per item, in order, with only the item. A
  supplied selector that is not a function, including `null`, raises
  `TypeError("median expects a function")`, even on an empty receiver.
- Medians are read-only and live: a declaration follows the list or
  population, the arguments and what the selector reads, in class-level rules
  too. On a class name, `Name.median(...)` is the population query even when
  the class declares an instance method `median`; instances keep calling the
  method. `median` is not a noun query, so `median of xs` stays a syntax
  error.
- The authoritative contract is the
  [list and population medians](../nucleoid.spec.md#list-and-population-medians)
  section.

### List and population products

```
sides = [2, 3, 4]
volume = sides.product()
class Check(name, chance):
    this.name = name
    this.chance = chance
Check("lint", 0.5)
build = Check("build", 0.75)
green = Check.product(check -> check.chance)
assert([volume, green], [24, 0.375])
sides.push(0.5)
build.chance = 1
Check("deploy", 0.5)
assert([volume, green], [12, 0.25])
sides = []
volume
```

- This is the complete
  `Nucleoid multiplies lists and populations with product` program in
  `tests/reference.md`, without its title and expected-return metadata; it
  returns `1`.
- [NUC 114](nuc-0114.md) adds `product()` and `product(selector)` to lists
  and class instance lists. The values multiply left to right from `1` in
  64-bit floating point, so a list of numbers multiplies bit for bit to
  `xs.reduce((total, x) => total * x, 1)`, and an empty list or class gives
  `1`, the empty product.
- Values convert as `sum` converts them, so `[2, "3", true].product()` is
  `6`. An undefined value makes the product undefined, stored as `null`. A
  `null` item counts `0` without settling a declaration to `null`, while the
  reads inside a selector follow the existing rules.
- The selector is called once per item, in order, with only the item. A
  supplied selector that is not a function, including `null`, raises
  `TypeError("product expects a function")`, even on an empty receiver.
- Products are read-only and live: a declaration follows the list or
  population, the arguments and what the selector reads, in class-level rules
  too. On a class name, `Name.product(...)` is the population query even when
  the class declares an instance method `product`; instances keep calling the
  method. `product` is not a noun query, so `product of xs` stays a syntax
  error.
- The authoritative contract is the
  [list and population products](../nucleoid.spec.md#list-and-population-products)
  section.

### List and population variances and standard deviations

```
temps = [18, 21, 24]
swing = temps.stdev()
class Shot(score):
    this.score = score
Shot(7)
Shot(9)
spread = Shot.variance(shot -> shot.score)
assert([swing, spread], [2.449489742783178, 1])
temps.push(17)
Shot(5)
assert([swing, spread], [2.7386127875258306, 2.6666666666666665])
spread
```

- This is the complete
  `Nucleoid measures the spread of lists and populations with variance and stdev`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `2.6666666666666665`.
- [NUC 123](nuc-0123.md) adds `variance()`, `variance(selector)`, `stdev()`
  and `stdev(selector)` to lists and class instance lists: the population
  variance, the mean of the squared deviations from the mean, and its square
  root, the population standard deviation. Both divide by the number of
  values, so a single value gives `0`.
- The mean is computed as `average` computes it, and the deviations are taken
  from it in a second pass, so a list of numbers has exactly the variance that
  `xs.average(x -> (x - xs.average()) * (x - xs.average()))` gives, and
  exactly `Math.sqrt` of it as its standard deviation. Large values with a
  small spread keep it: `[1000000001, 1000000002, 1000000003].variance()` is
  `0.6666666666666666`, where `xs.average(x -> x * x) - xs.average() ** 2`
  cancels to `0`.
- Values convert as `sum` converts them. An empty list or class, any value
  that converts to NaN and any infinite value give NaN, and a square or a
  total beyond the largest number gives `Infinity`, as in
  `[1e308, 1e308].variance()`. An undefined value makes both results
  undefined, stored as `null`, and wins over a NaN value, as in `average`. A
  `null` item counts `0` without settling a declaration to `null`, while the
  reads inside a selector follow the existing rules.
- The selector is called once per item, in order, with only the item. A
  supplied selector that is not a function, including `null`, raises
  `TypeError("variance expects a function")` or
  `TypeError("stdev expects a function")`, even on an empty receiver.
- Variances and standard deviations are read-only and live: a declaration
  follows the list or population, the arguments and what the selector reads,
  in class-level rules too. On a class name, `Name.variance(...)` and
  `Name.stdev(...)` are the population queries even when the class declares
  instance methods with those names; instances keep calling the methods.
  Neither is a noun query, so `variance of xs` stays a syntax error.
- The authoritative contract is the
  [list and population variances and standard deviations](../nucleoid.spec.md#list-and-population-variances-and-standard-deviations)
  section.

### List and population quantiles

```
rain = [18, 21, 24, 15]
wet = rain.quantile(0.75)
class Lap(seconds):
    this.seconds = seconds
Lap(7)
Lap(9)
Lap(4)
quick = Lap.quantile(0.25, lap -> lap.seconds)
assert([wet, quick], [21.75, 5.5])
rain.push(30)
Lap(5)
assert([wet, quick], [24, 4.75])
quick
```

- This is the complete
  `Nucleoid finds the quantiles of lists and populations with quantile`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `4.75`.
- [NUC 124](nuc-0124.md) adds `quantile(q)` and `quantile(q, selector)` to
  lists and class instance lists: the `q` quantile, for a number `q` from `0`
  to `1`, with linear interpolation between the two closest ranks, the default
  method of NumPy's and pandas' `quantile`, R's type 7 and Excel's
  `PERCENTILE.INC`. `0` gives the smallest value and `1` the largest.
- The values are sorted in a private list `s`, and the rank is
  `h = (n - 1) * q` for `n` values. A whole rank gives the value at it, two
  equal neighbours give their value, and any other rank between two values
  gives `(1 - t) * s[lo] + t * s[lo + 1]` for its whole part `lo` and
  fraction `t`, as R computes type 7. For finite numbers `xs.quantile(q)` is
  therefore exactly `(1 - h % 1) * s[h] + h % 1 * s[Math.ceil(h)]` with
  `s = xs.sortBy(v -> v)` and `h = (s.length - 1) * q` wherever the rank is
  whole or its neighbours differ, apart from the sign of a zero, and
  `[3, 3].quantile(0.01)` is `3` where that spelling gives
  `2.9999999999999996`.
- `xs.quantile(0.5)` is `xs.median()` with an odd count; with an even count it
  takes `0.5 * a + 0.5 * b` of the two middle values, or `a` when they are
  equal, which agrees with the median's `(a + b) / 2` unless `a + b`
  overflows, as for `[1e308, 1e308]`, halving rounds a subnormal value, or
  the middle values are `-0` and `0` in that order.
- Values convert as `sum` converts them. A single value gives itself for every
  rank and an empty list or class gives NaN. A value that converts to NaN
  makes the result NaN. An undefined value makes it undefined, stored as
  `null`, and wins over a NaN value, as in `median`. A `null` item counts `0`
  without settling a declaration to `null`, while the reads inside a selector
  follow the existing rules.
- The rank is required: anything but a number from `0` to `1` raises
  `TypeError("quantile expects a number from 0 to 1")`, even on an empty
  receiver, before the selector is checked. The selector is the optional second
  argument, called once per item, in order, with only the item; a supplied
  selector that is not a function, including `null`, raises
  `TypeError("quantile expects a function")`, even on an empty receiver.
- Quantiles are read-only and live: a declaration follows the list or
  population, the rank, the arguments and what the selector reads, in
  class-level rules too. On a class name, `Name.quantile(...)` is the
  population query even when the class declares an instance method
  `quantile`; instances keep calling the method. `quantile` is not a noun
  query, so `quantile of xs` stays a syntax error.
- The authoritative contract is the
  [list and population quantiles](../nucleoid.spec.md#list-and-population-quantiles)
  section.

### List and population zipping

```
runners = ["ana", "bo", "cy"]
bibs = [7, 9]
entries = runners.zip(bibs)
class Lap(seconds):
    this.seconds = seconds
Lap(62)
Lap(58)
targets = [60, 60]
gaps = Lap.zip(targets, (lap, target) -> lap.seconds - target)
assert([entries, gaps], [[["ana", 7], ["bo", 9]], [2, -2]])
bibs.push(8)
Lap(61)
assert([entries.length, gaps], [3, [2, -2]])
targets.push(60)
gaps
```

- This is the complete
  `Nucleoid zips lists and populations with zip`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `[2, -2, 1]`.
- [NUC 129](nuc-0129.md) adds `zip(other)` and `zip(other, combine)` to lists
  and class instance lists. `zip(other)` pairs the items at the same
  positions of the receiver and `other` as two-item lists `[a, b]`, the
  receiver's first, as Python's and Kotlin's `zip` do, and
  `zip(other, combine)` gives `combine(a, b)` in place of each pair, as
  Kotlin's `zip` with a transform and lodash's `zipWith` do. The result is as
  long as the shorter sequence, and an empty one gives `[]`.
- `other` is a list or a declared class, read as its instances in population
  order. Anything else, a missing argument included, raises
  `TypeError("zip expects a list")`, even on an empty receiver. A supplied
  combiner that is not a function, including `null`, raises
  `TypeError("zip expects a function")`, after `other` is checked. The
  combiner is called once per position, first to last, with the receiver's
  item and then `other`'s, and further arguments are ignored.
- The pairs hold the items themselves, so instances stay instances and a
  `null` item stays in its pair without settling a declaration to `null`.
  `xs.zip(ys)` gives what
  `xs[:ys.length].reduce((pairs, x) -> pairs.concat([[x, ys[pairs.length]]]), [])`
  gives, apart from `null` items of `xs`, which settle a declaration that
  holds the spelling to `null`; a spelling that finds positions with
  `indexOf` pairs a repeated item with its first position instead.
- Zips are read-only and live: a declaration follows both sequences, the
  instances of either class, the arguments and what the combiner reads, in
  class-level rules too. On a class name, `Name.zip(...)` is the population
  query even when the class declares an instance method `zip`; instances keep
  calling the method. `zip` is not a noun query, so `zip of xs` stays a syntax
  error.
- The authoritative contract is the
  [list and population zipping](../nucleoid.spec.md#list-and-population-zipping)
  section.

### List and population chunks

```
readings = [4, 8, 4, 16, 23]
totals = readings.chunk(2).map(b -> b.sum())
assert: totals, [12, 20, 23]
readings.push(42, 7)
totals
```

- This is the complete
  `Nucleoid totals readings in batches with chunk`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `[12, 20, 65, 7]`.
- [NUC 184](nuc-0184.md) adds `chunk(size)` to lists and class instance
  lists: a new list of consecutive sublists of `size` items each, in receiver
  order, as lodash's `chunk`, Kotlin's `chunked` and Python's
  `itertools.batched` split a sequence. The last sublist holds the items that
  remain and may be shorter, and an empty receiver gives `[]`.
- The size must be a number that is a positive whole number. Anything else,
  a missing size, `0`, a fraction, NaN, a numeric string and `null` included,
  raises `TypeError("chunk expects a positive whole number")`, even on an
  empty receiver. Further arguments are evaluated and ignored.
- The sublists hold the items themselves, so instances stay instances and a
  `null` item stays in its sublist without settling a declaration to `null`.
  For a positive whole number `n`, `xs.chunk(n)` gives what
  `(0..<xs.length)[::n].map(i -> xs[i:i + n])` gives wherever that spelling
  runs: its range holds at most 100,000 items, and its callback cannot read
  the parameters of an enclosing callback or function.
- Chunks are read-only and live: a declaration follows the list or
  population and the size, in class-level rules too, and a size that a change
  makes invalid rolls the change back. On a class name, `Name.chunk(...)` is
  the population query even when the class declares an instance method
  `chunk`; instances keep calling the method. `chunk` is not a noun query, so
  `chunk of xs` stays a syntax error.
- The authoritative contract is the
  [list and population chunks](../nucleoid.spec.md#list-and-population-chunks)
  section.

### List transposition

```
grid = [[1, 2, 3], [4, 5, 6], [7, 8, 9]]
turned = grid.reverse().transpose()
assert: turned, [[7, 4, 1], [8, 5, 2], [9, 6, 3]]
grid.push([0, 0, 0])
turned
```

- This is the complete
  `Nucleoid turns a grid a quarter clockwise with reverse and transpose`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `[[0, 7, 4, 1], [0, 8, 5, 2], [0, 9, 6, 3]]`.
- [NUC 190](nuc-0190.md) adds `transpose()` to lists of rows: a new list of
  columns, in which column `j` lists item `j` of every row, in row order, as
  Ruby's `Array#transpose`, Haskell's `transpose` and NumPy's `transpose`
  turn a matrix. `grid.reverse()` lists the rows from the bottom up, so its
  columns are the grid turned a quarter clockwise. An empty list, and a list
  of empty rows, give `[]`.
- Every row must be a list as long as the first, checked in row order. A row
  that is not a list raises
  `TypeError("<receiver>.transpose expects a list of lists")`, and a row of
  another length raises
  `TypeError("<receiver>.transpose expects rows of equal length")`; rows are
  never truncated or padded. Arguments are evaluated and ignored.
- The columns hold the items themselves, so instances stay instances and a
  `null` item stays in its column without settling a declaration to `null`.
  For a non-empty list of rows of one length, `rows.transpose()` gives what
  `[rows[:, j] for j in 0..<rows[0].length]` gives; that spelling reads
  undefined for missing items, drops the items past the first row's length,
  and cannot read the parameters of an enclosing callback or function.
- Transpositions are read-only and live: a declaration follows the list and
  its rows, in class-level rules too, and a row that a change makes invalid
  rolls the change back. A class's instance list is a receiver, but its
  members are instances, not rows, so it raises unless it is empty.
  `transpose` is not a noun query, so `transpose of xs` stays a syntax error.
- The authoritative contract is the
  [list transposition](../nucleoid.spec.md#list-transposition) section.

### List and population windows

```
heights = [2, 5, 3, 4]
summits = heights.windows(3).filter(w -> w[1] == w.max())
assert: summits, [[2, 5, 3]]
heights.push(1)
summits
```

- This is the complete
  `Nucleoid finds the summits among consecutive heights with windows`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `[[2, 5, 3], [3, 4, 1]]`.
- [NUC 192](nuc-0192.md) adds `windows(size)` to lists and class instance
  lists: a new list of every run of `size` consecutive items, in receiver
  order, as Rust's `windows`, Kotlin's `windowed` and Ruby's `each_cons`
  read a sequence. Window `i` lists items `i` through `i + size - 1`, so
  consecutive windows overlap, and a receiver with fewer than `size` items
  gives `[]`. Here every window is a height with its two neighbours, and
  `filter` keeps those whose middle height is the highest of the three.
- The size must be a number that is a positive whole number. Anything else,
  a missing size, `0`, a fraction, NaN, a numeric string and `null`
  included, raises `TypeError("windows expects a positive whole number")`,
  even on an empty receiver. Further arguments are evaluated and ignored.
- The windows hold the items themselves, so instances stay instances and a
  `null` item stays in its windows without settling a declaration to `null`.
  For a positive whole number `n`, `xs.windows(n)` gives what
  `[xs[i:i + n] for i in 0..=xs.length - n]` gives wherever that spelling
  runs: its range holds at most 100,000 items, and it cannot read the
  parameters of an enclosing callback or function.
- Windows are read-only and live: a declaration follows the list or
  population and the size, in class-level rules too, and a size that a
  change makes invalid rolls the change back. On a class name,
  `Name.windows(...)` is the population query even when the class declares
  an instance method `windows`; instances keep calling the method.
  `windows` is not a noun query, so `windows of xs` stays a syntax error,
  and the other languages' names `windowed`, `sliding` and `pairwise` stay
  unknown methods.
- The authoritative contract is the
  [list and population windows](../nucleoid.spec.md#list-and-population-windows)
  section.

### List and population repetition

```
k = 2
floor = [[1, 2], [3, 4]].repeat(k).map(row -> row.repeat(k))
assert: floor, [[1, 2, 1, 2], [3, 4, 3, 4], [1, 2, 1, 2], [3, 4, 3, 4]]
k = 3
floor
```

- This is the complete
  `Nucleoid tiles a grid across and down with repeat`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns the grid tiled three times across and three times
  down, six rows of six numbers.
- [NUC 197](nuc-0197.md) adds `repeat(count)` to lists and class instance
  lists: a new list of the receiver's items, in receiver order, `count`
  times over, as Rust's `repeat`, Python's and Ruby's `xs * n` and
  Haskell's `concat (replicate n xs)` repeat a sequence, and as
  `text.repeat(count)` repeats a string. Here the grid repeats its rows `k`
  times down, and `map` repeats every row `k` times across.
- The count converts as the count of the string method converts: a
  fraction counts its whole part, and a negative number, NaN, a missing
  count and `null` count `0`, so they give `[]`, as an empty receiver does.
  A result too large to hold, such as `[1, 2].repeat(1 / 0)`, raises
  `TypeError("Repeated list is too large")`. Further arguments are
  evaluated and ignored.
- The result holds the items themselves, so instances stay instances and a
  nested list stays a list. For a whole number `n` up to 100,000,
  `xs.repeat(n)` gives what `(0..<n).flatMap(i -> xs)` gives wherever that
  spelling runs: it cannot read the parameters of an enclosing callback or
  function, so `grid.map(row -> (0..<n).flatMap(i -> row))` raises a
  `ReferenceError`.
- Repetitions are read-only and live: a declaration follows the list or
  population and the count, in class-level rules too, and a count that a
  change makes too large rolls the change back. On a class name,
  `Name.repeat(...)` is the population query even when the class declares
  an instance method `repeat`; instances keep calling the method.
  `repeat` is not a noun query, so `repeat of xs` stays a syntax error,
  `repeat` loops keep their meaning, and the other languages' names
  `repeated`, `times`, `replicate`, `tile` and `cycle` stay unknown methods.
- The authoritative contract is the
  [list and population repetition](../nucleoid.spec.md#list-and-population-repetition)
  section.

### List and population rotation

```
grid = [[1, 2, 3], [4, 5], []]
shift = 1
shifted = grid.map(row -> row.rotateLeft(shift))
assert: shifted, [[2, 3, 1], [5, 4], []]
shift = -4
shifted
```

- This is the complete
  `Nucleoid shifts every row of a grid a live number of places with rotateLeft`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns every row moved four places the other way,
  `[[3, 1, 2], [4, 5], []]`.
- [NUC 211](nuc-0211.md) adds `rotateLeft(count)` and `rotateRight(count)`
  to lists and class instance lists: a new list of the receiver's items
  moved `count` places towards the front, or towards the back, the items
  that leave one end appended at the other, as Rust's `rotate_left` and
  `rotate_right` turn a slice. `[1, 2, 3, 4].rotateLeft(1)` is
  `[2, 3, 4, 1]` and `[1, 2, 3, 4].rotateRight(1)` is `[4, 1, 2, 3]`;
  `xs.rotateRight(k)` is `xs.rotateLeft(-k)`.
- The count is taken modulo the length, so a count beyond the length, a
  multiple of it and an empty receiver need no care: `[4, 5].rotateLeft(-4)`
  is `[4, 5]` and `[].rotateLeft(1)` is `[]`. An omitted count is `1`. A
  supplied count must be a number that is a whole number, of either sign;
  anything else, a fraction, NaN, an infinity, `null` or a numeric string
  included, raises `TypeError("rotateLeft expects a whole number")` or its
  `rotateRight` form, even on an empty receiver. Further arguments are
  evaluated and ignored.
- For a whole number `k`, `xs.rotateLeft(k)` gives what
  `xs[k % xs.length:].concat(xs[:k % xs.length])` gives, since `%` keeps the
  count's sign and slices count a negative bound from the end.
- Rotations are read-only and live: a declaration follows the list or
  population and the count, in class-level rules too, and a change that
  leaves a receiver that is not a list, or a count that is not a whole
  number, rolls back. On a class name, `Name.rotateLeft(...)` and
  `Name.rotateRight(...)` are population queries even when the class
  declares instance methods with those names; instances keep calling the
  methods. Strings keep raising
  `TypeError("<text>.rotateLeft is not a function")`, and `rotate`,
  `rotate_left`, `rotate_right` and `roll` stay unknown methods.
- The authoritative contract is the
  [list and population rotation](../nucleoid.spec.md#list-and-population-rotation)
  section.

### List and population leading runs

```
grid = [[0, 0, 3, 0], [5], [0, 0]]
trimmed = grid.map(row -> row.dropWhile(c -> c == 0))
assert: trimmed, [[3, 0], [5], []]
grid.push([0, 7])
trimmed
```

- This is the complete
  `Nucleoid strips the leading zeros of every row of a grid with dropWhile`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns every row without its leading zeros,
  `[[3, 0], [5], [], [7]]`.
- [NUC 209](nuc-0209.md) adds `takeWhile(predicate)` and
  `dropWhile(predicate)` to lists and class instance lists: `takeWhile`
  gives the leading run of items the predicate accepts, and `dropWhile` the
  items from the first one it rejects to the end, so together they give
  back the receiver in order. `[2, 4, 5, 6].takeWhile(x -> x % 2 == 0)` is
  `[2, 4]` and `[2, 4, 5, 6].dropWhile(x -> x % 2 == 0)` is `[5, 6]`.
- The predicate is called with only the item, in order, and stops at the
  first item it rejects, reading its result with `filter`'s truthiness. It
  is required: a missing first argument, or one that is not a function,
  raises `TypeError("takeWhile expects a function")` or
  `TypeError("dropWhile expects a function")`, even on an empty receiver.
  Further arguments are evaluated and ignored.
- For a predicate without side effects, `xs.takeWhile(p)` gives what
  `xs[:xs.map(x -> !p(x)).concat(true).indexOf(true)]` gives, and
  `xs.dropWhile(p)` what the same index gives as the start of `xs[K:]`;
  that spelling calls the predicate for every item.
- Leading runs are read-only and live: a declaration follows the list or
  population and whatever the predicate reads, in class-level rules too,
  and a change that leaves a receiver that is not a list rolls back. On a
  class name, `Name.takeWhile(...)` and `Name.dropWhile(...)` are population
  queries even when the class declares instance methods with those names;
  instances keep calling the methods. The other languages' names
  `take_while`, `skipWhile`, `skip_while` and `prefix` stay unknown methods.
- The authoritative contract is the
  [list and population leading runs](../nucleoid.spec.md#list-and-population-leading-runs)
  section.

### List and population running sums

```
grid = [[1, 2, 3], [4, 5, 6]]
rows = grid.map(row -> row.cumsum())
assert: rows, [[1, 3, 6], [4, 9, 15]]
grid.push([0, 1, 0])
rows
```

- This is the complete
  `Nucleoid lists the running totals of every row of a grid with cumsum`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns the running totals of all three rows,
  `[[1, 3, 6], [4, 9, 15], [0, 1, 1]]`.
- [NUC 208](nuc-0208.md) adds `cumsum()` and `cumsum(selector)` to lists and
  class instance lists: a new list of the running totals of the items, or of
  `selector(item)`, as NumPy's, pandas' and R's `cumsum` compute them. Each
  total is what `sum` gives for the items up to that position, with `sum`'s
  numeric conversion and left-to-right 64-bit addition, so the last total
  is the receiver's `sum` and an empty receiver gives `[]`.
- An undefined item or selector result makes its own total and every later
  total undefined, read as `null`, while a `null` item adds `0`. A selector
  is called once for every item with only the item, and a first argument
  that is not a function raises `TypeError("cumsum expects a function")`.
  Further arguments are evaluated and ignored.
- For a list of up to 100,000 items, `xs.cumsum()` gives what
  `[xs[:n].sum() for n in 1..=xs.length]` gives wherever that spelling
  runs: it cannot read the parameters of an enclosing callback or function,
  so the comprehension in `grid.map(row -> [row[:n].sum() for n in 1..=row.length])`
  raises a `ReferenceError`.
- Running totals are read-only and live: a declaration follows the list or
  population and whatever the selector reads, in class-level rules too, and
  a change that leaves a receiver that is not a list rolls back. On a class
  name, `Name.cumsum(...)` is the population query even when the class
  declares an instance method `cumsum`; instances keep calling the method.
  `cumsum` is not a noun query, and the other languages' names `cumSum`,
  `cumulativeSum`, `runningSum`, `runningReduce`, `scan` and `accumulate`
  stay unknown methods.
- The authoritative contract is the
  [list and population running sums](../nucleoid.spec.md#list-and-population-running-sums)
  section.

### Stepped slices

```
route = ["Harbor", "Mill", "Oak", "Central", "Park", "Airport"]
here = 2
ahead = route[here::2]
back = route[here::-1]
assert([ahead, back], [["Oak", "Park"], ["Oak", "Mill", "Harbor"]])
here = 3
assert([ahead, back], [["Central", "Airport"], ["Central", "Oak", "Mill", "Harbor"]])
route.shift()
[ahead, back]
```

- This is the complete
  `Nucleoid walks lists from a position with stepped slices` program in
  `tests/reference.md`, without its title and expected-return metadata; it
  returns `[["Park"],["Park","Central","Oak","Mill"]]`.
- [NUC 125](nuc-0125.md) adds an optional step after a second colon:
  `SEQUENCE[start:stop:step]`. Every part may be omitted, as in `xs[::2]`,
  `xs[1::2]`, `xs[:4:2]` and `s[::-1]`. A slice with one colon keeps its
  meaning, and a conditional, a quantifier or a `lambda` inside a subscript
  keeps its own colon, so `xs[c ? 1 : 2 : 4]` stays the one-colon slice from
  `c ? 1 : 2` to `4`.
- The step is converted to a number and truncated toward zero, and an omitted
  step is `1`. A positive step keeps the bounds of a one-colon slice and takes
  every step-th position from the start that lies below the stop, so
  `xs[a:b:1]` is `xs[a:b]`. A negative step walks backward: an omitted start
  is the last position and an omitted stop lies before the first, a negative
  bound counts from the end, and the positions are clamped from one before the
  first to the last, as in Python. A step at least as long as the sequence
  takes only the start.
- A step that converts to NaN or truncates to `0` raises
  `TypeError("Slice step must be a nonzero number")`, on every receiver, once
  the object, the bounds and the step are evaluated. The step converts as a
  bound does: numbers of magnitude `1` or more, `true`, strings that parse as
  such a number, such as `"2"` and `"-1"`, one-item lists of a step, such as
  `[2]`, and dates other than the epoch are steps; numbers below `1` in
  magnitude, NaN, `false`, `null`, undefined, blank strings, `"0"` and other
  strings that are not such a number, empty lists and one-item lists of a
  value that raises, lists of two or more items, objects, classes,
  functions, regular expressions and `Date(0)` raise.
- Lists give lists, strings give strings walked by Unicode scalar value, and a
  class gives its instances in population order; every other value gives
  undefined, as a one-colon slice does. Stepped slices are live: a declaration
  follows the sequence, the bounds and the step, in class-level rules too,
  `.value` freezes a part, and the slice renders as written.
- The authoritative contract is the
  [stepped slices](../nucleoid.spec.md#stepped-slices) section.

---

## 12. Reasoning Operations

- `why reference` selects the reference and its transitive dependencies.
- `affects reference` selects its transitive dependents, not the reference itself.
- `reference |> why` is equivalent to `why reference`; pipelines compose left to right.
- `model |> why` selects the current model, excluding pending nodes and reasoning observers.
- A selection is an ordered list of steps with `node`, `holds`, `rule`, `state`, and `from` fields.
- `state` is `"stated"` for an independent fact or `"derived"` for a relationship or class-level rule.
- List functions such as `map`, `find`, and `some` can inspect the steps.
- `selection |> origins` keeps the steps that rest on no step of the
  selection, and `selection |> outcomes` the steps that no step of it rests
  on, so `price |> affects |> outcomes` is where a change of the price
  ends ([NUC 128](nuc-0128.md)).
- `selection |> isolated` keeps the intersection of that original
  selection's origins and outcomes, with NUC 128's positive-length paths,
  omitted-node traversal and observer cutoffs ([NUC 170](nuc-0170.md)).
  It retains records, order, distances, direction and live observations.
- `selection |> intermediates` keeps steps at neither end of that
  selection ([NUC 260](nuc-0260.md)). A step at only one end is neither
  isolated nor intermediate.
- `selection |> junctions` keeps steps with at least two recorded direct
  inputs, whether or not those inputs are selected ([NUC 263](nuc-0263.md)).
- `selection |> frontier` keeps steps with at least one recorded direct
  input outside that selection ([NUC 267](nuc-0267.md)).
- `selection |> nearest` and `selection |> farthest` keep all steps at
  the smallest and largest remaining walk distances, respectively
  ([NUC 269](nuc-0269.md)).
- `selection |> siblings` keeps steps that share a recorded direct input
  with another selected step, even when that input is outside the
  selection ([NUC 271](nuc-0271.md)).
- `goal |> ways` takes a goal, not a selection, and lists the ways to make
  it hold, each as the list of its missing conditions. It ends its
  pipeline ([NUC 282](nuc-0282.md)).
- `selection |> nodes` lists the steps' `node` names, as
  `(selection).map(step => step.node)` does for the selection the pipeline
  denotes ([NUC 112](nuc-0112.md)).
- `selection |> holds` lists the steps' `holds` values, as
  `(selection).map(step => step.holds)` does for the selection the pipeline
  denotes ([NUC 121](nuc-0121.md)).
- `selection |> edges` lists the steps' dependency edges, one
  `[input, node]` pair for each name in each step's `from` list
  ([NUC 133](nuc-0133.md)).
- `selection |> indegrees` lists each selected step's recorded input
  count in its existing order, including inputs not selected themselves
  ([NUC 145](nuc-0145.md)).
- `selection |> distances` lists each selected step's distance from where
  the walk that selected it began, the value that `depth(limit)` filters
  by, in the selection's order ([NUC 164](nuc-0164.md)).
- `selection |> entries` lists each selected step as a `[node, holds]`
  pair, its name with the value it holds, in the selection's order, as
  `(selection).map(step => [step.node, step.holds])` does for the
  selection the pipeline denotes ([NUC 169](nuc-0169.md)).

```
a = 1
b = a + 2
c = b * 2
trace = why c
```

- `trace[0]` names `c`, holds `6`, and derives from `["b"]`.

### State-filtered selections (NUC 48 candidate)

- `selection |> stated` and `selection |> derived` retain steps with the
  corresponding existing `StepState`, in their original order, without
  changing `node`, `holds`, `rule`, `state`, or `from`.
- `result |> why |> stated` separates supporting facts from the derived
  conclusions selected by `result |> why |> derived`. Class-governed steps
  with empty `from` remain derived; an empty input-edge list is not a new
  provenance test.
- Prefix `stated seed` and `derived result` filter one reference only;
  neither implicitly runs `why`. `model |> stated` and `model |> derived`
  filter the model directly. Nested pipelines remain graph selections until
  the existing final materialization.
- Keep every source-stage value and structural observation, including
  excluded steps. Empty results, equal-valued state/declaration rewrites,
  ancestry replacement, deletion, functions, class rules, observer exclusion,
  `.value` snapshots and transaction rollback retain their live behavior.
- These are ordinary contextual identifiers, not lexer keywords.
  Bindings, parameters, keys, properties, functions and methods named
  `stated` or `derived` are unchanged; `stated(seed)` remains an ordinary call.
  The accepted list `.filter` spelling is still available.
- A local/parameter, state variable, function or class binding shadows either
  new stage name: a pipeline then retains
  `TypeError("stated is not an operation")` or
  `TypeError("derived is not an operation")` before selecting its source.
  Comma-free object fields still accept ordinary values with those names.
  Existing `why`/`affects` binding behavior is unchanged.
- Invalid sources retain `TypeError("Cannot explain 1")` for `1 |> stated`
  and `ReferenceError("missing is not defined")` for `stated missing`.
- Normative detail: [state-filtered reasoning selections](../nucleoid.spec.md#state-filtered-reasoning-selections)
  and the seven appended entries. The executable reference counterpart is
  `Reasoning state filters distinguish facts from conclusions`.

```
seed = 2
middle = seed + 3
result = middle * 2
facts = result |> why |> stated
conclusions = result |> why |> derived
assert(facts.map(step => step.node), ["seed"])
assert(facts[0].holds, 2)
assert(facts[0].from, [])
assert(conclusions.map(step => step.node), ["result", "middle"])
assert(conclusions[0].holds, 10)
assert(conclusions[0].from, ["middle"])
assert(conclusions[0].state, "derived")
```

- The equivalent accepted computations remain
  `facts = (why result).filter(step => step.state == "stated")` and
  `conclusions = (why result).filter(step => step.state == "derived")`.

### Depth-limited selections

```
price = 10
qty = 3
shipping = 5
subtotal = price * qty
total = subtotal + shipping
direct = total |> why |> depth(1)
assert(direct.map(step => step.node), ["total", "subtotal", "shipping"])
assert((why total).length, 5)
price = 12
direct.map(step => step.holds)
```

- This is the complete `Nucleoid limits explanations to direct causes with depth`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `[41,36,5]`.
- [NUC 82](nuc-0082.md) adds the stage `selection |> depth(limit)`. It keeps
  the steps whose distance from where the walk that selected them began is at
  most `limit`, in their order and with their fields unchanged, so
  `total |> why |> depth(1)` is `total` and what it reads directly, while
  `why total` selects every fact behind it.
- A step's distance is the length of the shortest path by which the most
  recent `why` or `affects` reached it from its input, whatever order the walk
  lists the steps in. `why` keeps its inputs at distance 0; every `affects`
  step is at distance 1 or more, so `price |> affects |> depth(1)` is what
  reads the price directly and `depth(0)` after `affects` is empty. A
  reference's own step and `model` are at distance 0, and `stated`, `derived`
  and `depth` keep distances, so they compose in either order.
- The limit is an expression evaluated in place, so `depth(n)` follows `n`. It
  must be a non-negative integer; any other value raises
  `TypeError("<limit> is not a non-negative integer")`. A `null` or undefined
  limit makes the selection undefined, which a declaration stores as `null`
  until the limit is known.
- Only `|>` followed by `depth` and `(` is the stage; `depth` stays an
  ordinary name everywhere else, and a bare `|> depth` keeps its parse-time
  `TypeError("depth is not an operation")`. A local or parameter, variable,
  function or class named `depth` shadows the stage, as bindings shadow the
  state filters: the stage then raises `TypeError("depth is not an operation")`
  before selecting its source.
- The selection stays live through every observation its source made,
  including the steps it drops, and through what its limit reads. It renders
  as `selection|>depth(limit)`.
- The authoritative contract is the
  [depth-limited reasoning selections](../nucleoid.spec.md#depth-limited-reasoning-selections)
  section.

### Derivation path selections

```
price = 10
qty = 3
shipping = 5
subtotal = price * qty
total = subtotal + shipping
link = total |> why |> path(price)
assert(link.map(step => step.node), ["total", "subtotal", "price"])
assert((why total).length, 5)
price = 12
link.map(step => step.holds)
```

- This is the complete `Nucleoid explains how one value reaches another with path`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `[41,36,12]`.
- [NUC 88](nuc-0088.md) adds the stage `selection |> path(target)`. It keeps
  the steps that lie on a dependency path between the walk that selected them
  and `target`, in their order and with their fields unchanged, so
  `total |> why |> path(price)` is how the price reaches the total, while
  `why total` also selects the shipping and the quantity.
- The most recent `why` or `affects` sets the direction. After `why` a step is
  kept when it is the target or depends on it, which are the steps whose node
  `affects target` selects, and after `affects` when the target depends on it,
  which are the steps whose node `why target` selects. A reference's own step
  and `model` use the direction of `why`. `stated`, `derived`, `depth`, `diff`
  and `path` keep the direction and the steps' distances, so they compose in
  either order.
- The target is one node, resolved as a pipeline's source is. A target that is
  not a node of the model, such as an absent property or a deleted name, selects
  nothing until it is defined. A literal or any other expression that is not a
  reference raises `TypeError("Cannot explain <target>")`, and an undefined
  name raises `ReferenceError("<name> is not defined")`.
- Only `|>` followed by `path` and `(` is the stage; `path` stays an ordinary
  name everywhere else, and a bare `|> path` keeps its parse-time
  `TypeError("path is not an operation")`. A local or parameter, variable,
  function or class named `path` shadows the stage, as bindings shadow the
  state filters, `depth` and `diff`: the stage then raises
  `TypeError("path is not an operation")` before selecting its source.
- The selection stays live through every observation its source made, the
  structure between its steps and the target, and the target being declared,
  replaced or deleted. It renders as `selection|>path(target)`.
- The authoritative contract is the
  [derivation path selections](../nucleoid.spec.md#derivation-path-selections)
  section.

### Intersect and except selections

```
price = 10
quantity = 3
rate = 0.2
subtotal = price * quantity
tax = subtotal * rate
shipping = quantity * 2
common = tax |> why |> intersect(shipping |> why)
only = tax |> why |> except(shipping |> why)
assert(common.map(step => step.node), ["quantity"])
assert(only.map(step => step.node), ["tax", "subtotal", "rate", "price"])
shipping = price + quantity
common.map(step => step.node)
```

- This is the complete `Nucleoid compares two explanations with intersect and except`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `["price","quantity"]`.
- [NUC 106](nuc-0106.md) adds the stages `selection |> intersect(other)` and
  `selection |> except(other)`. `intersect` keeps the steps whose node `other`
  also selects and `except` the steps whose node it does not, in their order
  and with their fields unchanged, so `tax |> why |> intersect(shipping |> why)`
  is what the tax and the shipping both rest on, and
  `tax |> why |> except(shipping |> why)` what only the tax rests on.
- `other` is written as a pipeline's source is: a reference, `model`, a prefix
  stage such as `why shipping` or a pipeline. It is evaluated in place each
  time the stage applies, and steps are compared by their node, whatever they
  hold. A name that holds a selection is a reasoning observer, which no
  selection holds, so the selection is written out, as in
  `intersect(why shipping)`.
- The kept steps keep the direction of the most recent walk and their
  distances, so the stages compose with `stated`, `derived`, `depth`, `diff`,
  `path` and each other in either order, and a later `why` or `affects` walks
  from the kept steps. An `other` that is undefined, because a `depth` in it
  has a `null` limit, makes the selection undefined.
- An invalid `other` keeps the diagnostics of a pipeline source, such as
  `TypeError("Cannot explain 1")`. Only `|>` followed by `intersect` or
  `except` and `(` is a stage; both names stay ordinary everywhere else, and a
  bare `|> intersect` keeps its parse-time
  `TypeError("intersect is not an operation")`. A local or parameter,
  variable, function or class named `intersect` or `except` shadows its stage,
  as bindings shadow the state filters, `depth`, `diff` and `path`: the stage
  then raises `TypeError("intersect is not an operation")` or
  `TypeError("except is not an operation")` before selecting its source.
- The selection stays live through every observation of both selections,
  including the steps each one drops. It renders as
  `selection|>intersect(other)` and `selection|>except(other)`.
- The authoritative contract is the
  [intersect and except reasoning selections](../nucleoid.spec.md#intersect-and-except-reasoning-selections)
  section.

### Union selections

```
price = 10
quantity = 3
rate = 0.2
subtotal = price * quantity
tax = subtotal * rate
shipping = quantity * 2
either = tax |> why |> union(shipping |> why)
facts = tax |> why |> union(shipping |> why) |> stated
assert(either.map(step => step.node), ["tax", "subtotal", "rate", "price", "quantity", "shipping"])
assert(facts.map(step => step.node), ["rate", "price", "quantity"])
fee = 2
shipping = quantity * 2 + fee
facts.map(step => step.node)
```

- This is the complete `Nucleoid joins two explanations with union` program
  in `tests/reference.md`, without its title and expected-return metadata;
  it returns `["rate","price","quantity","fee"]`.
- [NUC 120](nuc-0120.md) adds the stage `selection |> union(other)`. It
  selects the steps of `selection` in their order, followed by the steps of
  `other` whose node `selection` does not select, in `other`'s order, with
  their fields unchanged, so `tax |> why |> union(shipping |> why)` is
  everything the tax or the shipping rests on, each node once. It is exactly
  `(selection).concat(other |> except(selection))`, which names the
  selection twice and gives a list rather than a selection.
- `other` is written and evaluated as for `intersect` and `except`: a
  reference, `model`, a prefix stage such as `why shipping` or a pipeline,
  evaluated in place each time the stage applies, with steps compared by
  their node, whatever they hold.
- The result is a selection. `stated`, `derived`, `diff`, `intersect` and
  `except` after it keep what they keep of each side, so
  `tax |> why |> union(shipping |> why) |> stated` is the facts behind
  either value, and a later `why` or `affects` walks from every step of the
  union. Each step keeps the distance of the walk that selected it, so a
  later `depth(n)` measures each side from its own walk, and the union keeps
  the direction of the selection's most recent walk, which a later `path`
  uses for every step.
- An `other` that is undefined, because a `depth` in it has a `null` limit,
  makes the selection undefined, where the accepted spelling appends
  undefined as an element. An invalid `other` keeps the diagnostics of a
  pipeline source, such as `TypeError("Cannot explain 1")`.
- Only `|>` followed by `union` and `(` is the stage; `union` stays an
  ordinary name everywhere else, and a bare `|> union` keeps its parse-time
  `TypeError("union is not an operation")`. A local or parameter, variable,
  function or class named `union` shadows the stage, as bindings shadow the
  other stages: the stage then raises `TypeError("union is not an operation")`
  before selecting its source.
- The selection stays live through every observation of both selections,
  including the steps each one drops. It renders as
  `selection|>union(other)`.
- The authoritative contract is the
  [union reasoning selections](../nucleoid.spec.md#union-reasoning-selections)
  section.

### Symmetric difference selections

```
price = 10
quantity = 3
rate = 0.2
subtotal = price * quantity
tax = subtotal * rate
shipping = quantity * 2
apart = tax |> why |> xor(shipping |> why)
facts = tax |> why |> xor(shipping |> why) |> stated
assert(apart.map(step => step.node), ["tax", "subtotal", "rate", "price", "shipping"])
assert(facts.map(step => step.node), ["rate", "price"])
fee = 2
shipping = quantity * 2 + fee
facts.map(step => step.node)
```

- This is the complete `Nucleoid separates two explanations with xor`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `["rate","price","fee"]`.
- [NUC 139](nuc-0139.md) adds the stage `selection |> xor(other)`, the
  symmetric difference of two selections. It selects the steps of
  `selection` whose node `other` does not select, in their order, followed
  by the steps of `other` whose node `selection` does not select, in
  `other`'s order, with their fields unchanged. So
  `tax |> why |> xor(shipping |> why)` is what the tax rests on and the
  shipping does not, then what the shipping rests on and the tax does not;
  the quantity, which both rest on, is left out. It is exactly
  `selection |> except(other) |> union(other |> except(selection))`, which
  writes each selection twice.
- `other` is written and evaluated as for `union`: a reference, `model`, a
  prefix stage such as `why shipping` or a pipeline, evaluated in place each
  time the stage applies, with steps compared by their node, whatever they
  hold.
- The result is a selection. `stated`, `derived`, `diff`, `intersect` and
  `except` after it keep what they keep of each side, so
  `tax |> why |> xor(shipping |> why) |> stated` is the facts that tell the
  two values apart, and a later `why` or `affects` walks from every step.
  Each step keeps the distance of the walk that selected it, so a later
  `depth(n)` measures each side from its own walk, and the stage keeps the
  direction of the selection's most recent walk, which a later `path` uses
  for every step.
- An `other` that is undefined, because a `depth` in it has a `null` limit,
  makes the selection undefined, as it makes the accepted spelling. An
  invalid `other` keeps the diagnostics of a pipeline source, such as
  `TypeError("Cannot explain 1")`.
- Only `|>` followed by `xor` and `(` is the stage; `xor` stays an ordinary
  name everywhere else, and a bare `|> xor` keeps its parse-time
  `TypeError("xor is not an operation")`. A local or parameter, variable,
  function or class named `xor` shadows the stage, as bindings shadow the
  other stages: the stage then raises `TypeError("xor is not an operation")`
  before selecting its source.
- The selection stays live through every observation of both selections,
  including the steps each one leaves out. It renders as
  `selection|>xor(other)`.
- The authoritative contract is the
  [symmetric difference reasoning selections](../nucleoid.spec.md#symmetric-difference-reasoning-selections)
  section.

### Origins and outcomes of reasoning selections

```
price = 10
qty = 3
shipping = 5
subtotal = price * qty
total = subtotal + shipping
unit = total / qty
starts = qty |> affects |> origins
ends = model |> outcomes
assert(starts.map(step => step.node), ["subtotal"])
assert(ends.map(step => step.node), ["unit"])
fee = qty * 2
[starts.map(step => step.node), ends.map(step => step.node)]
```

- This is the complete `Nucleoid keeps the ends of selections with origins and outcomes`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `[["subtotal","fee"],["unit","fee"]]`.
- [NUC 128](nuc-0128.md) adds the stages `selection |> origins` and
  `selection |> outcomes`. `origins` keeps the steps of the selection that
  rest on no step of it, and `outcomes` the steps that no step of it rests
  on, in their order and with their fields unchanged, so
  `qty |> affects |> origins` is where a change of the quantity enters the
  model and `model |> outcomes` is the model's results. A step rests on
  another when it depends on it through one or more dependency edges,
  directly or through nodes that the selection does not hold, along the
  edges that the walks follow, through no reasoning observer. A step on a
  cycle of those edges, such as the width and the height of an
  instance after `$Box.width = $Box.height@first` and
  `$Box.height = $Box.width@first`, rests on itself, so neither stage keeps
  it from any selection that holds it.
- `selection |> origins` is exactly
  `selection |> except(selection |> affects)`, which names the selection
  twice. Over a selection that `affects`, `why` or `model` produced,
  `selection |> outcomes` keeps the steps whose node no step's `from`
  names; over a thinned selection both stages also follow the chains
  through the steps a filter dropped, which `from` does not name.
- Here the unit reads the quantity, but it rests on the total, which rests
  on the subtotal, so the change enters at the subtotal alone. Once the fee
  reads the quantity and nothing reads the fee, the fee is both where the
  change enters and one of the model's results.
- The result is a selection: the kept steps keep their distances and the
  direction of the selection's most recent walk, so every stage applies to
  it, and both stages may stand in an `intersect`, `except`, `union` or
  `xor` argument. A `path` target is a reference, so a `path` argument that ends
  with either stage raises `TypeError("Cannot explain <target>")`. A
  selection that a `depth(null)` makes undefined stays undefined.
- Only `|>` followed by `origins` or `outcomes` is a stage; both names stay
  ordinary everywhere else, and there is no prefix form. A local or
  parameter, variable, function or class named `origins` or `outcomes`
  shadows its stage, as bindings shadow the other stages: the pipeline then
  raises `TypeError("origins is not an operation")` or
  `TypeError("outcomes is not an operation")` before selecting its source.
- The selection stays live through every observation its source made and
  through the structure of every node the stage walks, and a declaration
  that holds it is a reasoning observer. It renders as
  `selection|>origins` and `selection|>outcomes`.
- The authoritative contract is the
  [origins and outcomes of reasoning selections](../nucleoid.spec.md#origins-and-outcomes-of-reasoning-selections)
  section.

### Node names of reasoning selections

```
price = 10
qty = 3
shipping = 5
subtotal = price * qty
total = subtotal + shipping
facts = total |> why |> stated |> nodes
reach = price |> affects |> nodes
assert(facts, ["shipping", "price", "qty"])
assert(reach, ["subtotal", "total"])
base = 4
shipping = base + 1
facts
```

- This is the complete `Nucleoid names the nodes of selections with nodes`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `["base","price","qty"]`.
- [NUC 112](nuc-0112.md) adds the final stage `selection |> nodes`. It gives
  the `node` names of the selection's steps as a list of strings, in their
  order, so `total |> why |> stated |> nodes` names the facts the total rests
  on and `price |> affects |> nodes` what a change of the price reaches. It is
  exactly `(selection).map(step => step.node)`, where `selection` is the
  selection that the pipeline before `nodes` denotes, read as the stages read
  their source.
- The selection is written as a pipeline's source is: a reference, which
  denotes its own one-step selection rather than its value, `model`, a prefix
  stage such as `why total`, or a pipeline of any of the stages above. So
  `total |> nodes` is `["total"]`, as
  `(total |> why |> depth(0)).map(step => step.node)` is, while
  `(total).map(step => step.node)` raises
  `TypeError("number.map is not a function")`. An empty selection gives `[]`,
  and a selection that a `depth(null)` makes undefined gives undefined.
- The stage ends the pipeline: a stage after it, or an `intersect`, `except`,
  `union`, `xor` or `path` argument that ends with it, has a list of names
  rather than a selection and raises `TypeError("Cannot explain <source>")`,
  as it does after the accepted spelling.
- Only `|>` followed by `nodes` is the stage; `nodes` stays an ordinary name
  everywhere else, and there is no prefix form. A local or parameter,
  variable, function or class named `nodes` shadows the stage, as bindings
  shadow the state filters, `depth`, `diff`, `path`, `intersect` and
  `except`: the pipeline then raises `TypeError("nodes is not an operation")`
  before selecting its source.
- The list stays live through every observation its selection made, and a
  declaration that holds it is a reasoning observer. It renders as
  `selection|>nodes`.
- The authoritative contract is the
  [node names of reasoning selections](../nucleoid.spec.md#node-names-of-reasoning-selections)
  section.

### Held values of reasoning selections

```
price = 10
qty = 3
shipping = 5
subtotal = price * qty
total = subtotal + shipping
facts = total |> why |> stated |> holds
reach = price |> affects |> holds
assert(facts, [5, 10, 3])
assert(reach, [30, 35])
base = 4
shipping = base + 1
price = 20
[facts, reach]
```

- This is the complete `Nucleoid gives the values of selections with holds`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `[[4,20,3],[60,65]]`.
- [NUC 121](nuc-0121.md) adds the final stage `selection |> holds`. It gives
  the `holds` values of the selection's steps as a list, in their order, so
  `total |> why |> stated |> holds` gives the values of the facts the total
  rests on and `price |> affects |> holds` the values that a change of the
  price reaches. It is exactly `(selection).map(step => step.holds)`, where
  `selection` is the selection that the pipeline before `holds` denotes,
  read as the stages read their source, and each value is the one its step
  holds, unchanged.
- The selection is written as for `nodes`: a reference, which denotes its
  own one-step selection rather than its value, `model`, a prefix stage such
  as `why total`, or a pipeline of any of the stages above but `nodes`. So
  `total |> holds` is a list of the total's value, as
  `(total |> why |> depth(0)).map(step => step.holds)` is. An empty
  selection gives `[]`, and a selection that a `depth(null)` makes undefined
  gives undefined.
- The stage ends the pipeline, as `nodes` does: a stage after it, `nodes`
  included, or an `intersect`, `except`, `union`, `xor` or `path` argument
  that ends with it, has a list of values rather than a selection and raises
  `TypeError("Cannot explain <source>")`, as it does after the accepted
  spelling.
- Only `|>` followed by `holds` is the stage; `holds` stays an ordinary name
  everywhere else, the `holds` field of a step record included, and there
  is no prefix form. A local or parameter, variable, function or class named
  `holds` shadows the stage, as bindings shadow the other stages: the
  pipeline then raises `TypeError("holds is not an operation")` before
  selecting its source.
- The list stays live through every observation its selection made, the
  values it gives included, and a declaration that holds it is a reasoning
  observer. A stored declaration whose stage gives a `null` value settles
  to `null`, as one that reads a null property does. It renders as
  `selection|>holds`.
- The authoritative contract is the
  [held values of reasoning selections](../nucleoid.spec.md#held-values-of-reasoning-selections)
  section.

### Edge lists of reasoning selections

```
price = 10
qty = 3
shipping = 5
subtotal = price * qty
total = subtotal + shipping
wiring = total |> why |> edges
reach = price |> affects |> edges
assert(wiring, [["subtotal", "total"], ["shipping", "total"], ["price", "subtotal"], ["qty", "subtotal"]])
assert(reach, [["price", "subtotal"], ["qty", "subtotal"], ["subtotal", "total"], ["shipping", "total"]])
shipping = price / 2
[wiring, reach]
```

- This is the complete `Nucleoid lists the edges of selections with edges`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns
  `[[["subtotal","total"],["shipping","total"],["price","subtotal"],["qty","subtotal"],["price","shipping"]],[["price","subtotal"],["qty","subtotal"],["price","shipping"],["subtotal","total"],["shipping","total"]]]`.
- [NUC 133](nuc-0133.md) adds the final stage `selection |> edges`. It lists
  the dependency edges of the selection's steps: for each step, in their
  order, one `[input, node]` pair for each name in the step's `from` list,
  in its order, both strings as the step's record holds them. So
  `total |> why |> edges` gives which inputs feed which results in the
  total's explanation, and `price |> affects |> edges` the edges that a
  change of the price travels, with the other inputs of the steps it
  reaches, such as the shipping into the total. It is exactly
  `(selection).flatMap(step => step.from.reduce((pairs, input) => pairs.concat([[input, pairs[0]]]), [step.node])[1:])`,
  where `selection` is the selection that the pipeline before `edges`
  denotes, read as the stages read their source.
- The selection is written as for `nodes`: a reference, which denotes its
  own one-step selection rather than its value, `model`, a prefix stage such
  as `why total`, or a pipeline of any of the stages above but `nodes` and
  `holds`. So `total |> edges` lists the edges into the total. An empty
  selection gives `[]`, and so does one whose steps have no inputs, such as
  `total |> why |> stated |> edges`; a selection that a `depth(null)` makes
  undefined gives undefined.
- Every input of a kept step is listed, whether the selection keeps that
  input's own step or not. After `kept = S |> nodes`,
  `(S |> edges).filter(edge => kept.includes(edge[0]))` keeps only the edges
  between the steps of `S`.
- The stage ends the pipeline, as `nodes` and `holds` do: a stage after it,
  or an `intersect`, `except`, `union`, `xor` or `path` argument that ends
  with it, has a list of pairs rather than a selection and raises
  `TypeError("Cannot explain <source>")`, as it does after the accepted
  spelling.
- Only `|>` followed by `edges` is the stage; `edges` stays an ordinary name
  everywhere else, and there is no prefix form. A local or parameter,
  variable, function or class named `edges` shadows the stage, as bindings
  shadow the other stages: the pipeline then raises
  `TypeError("edges is not an operation")` before selecting its source.
- The list stays live through every observation its selection made, so a
  rewiring, a new or deleted node and a replaced class-level rule add and
  drop edges, and a declaration that holds it is a reasoning observer. It
  renders as `selection|>edges`.
- The authoritative contract is the
  [edge lists of reasoning selections](../nucleoid.spec.md#edge-lists-of-reasoning-selections)
  section.

### Input counts of reasoning selections

```
source = 2
offset = 3
first = source + offset
second = first * 2
total = first + second
impact = source |> affects |> indegrees
assert(impact, [2, 1, 2])
source = 5
assert(impact, [2, 1, 2])
second = source + offset + first
assert(impact, [2, 3, 2])
first = 10
assert(impact, [3, 2])
second = 20
assert(impact, [])
first = source
assert(impact, [1, 2])
1
```

- This is the complete `Nucleoid keeps reasoning input counts reactive`
  program in `tests/reference.md`, without its title and return metadata;
  all six assertions run and its explicit return is `1`.
- [NUC 145](nuc-0145.md) adds only `selection |> indegrees`, exactly
  `(selection).map(step -> step.from.length)` for the graph selection
  its source denotes. Each result is a Number, in selection order. The
  offset's own step is not in `source |> affects`, but it still counts
  among `first`'s two inputs. The total counts both inputs even if another
  filter removes their steps.
- Empty selections give `[]`; zero-input steps give `0`. Counts follow
  recorded direct inputs, not selection cardinality, transitive paths or
  induced-subgraph degree. Rewiring refreshes counts even when held values
  stay equal, and an empty impact remains subscribed for reattachment.
- Reference coercion, selected metadata, observer exclusion, null/missing
  behavior, class/function contexts, `.value` snapshots and hypotheses
  remain those of `nodes`, `holds` and `edges`. A variable holding a
  selection denotes its own graph node, not its stored list.
- This is a final projection: a later reasoning stage or a selection
  argument ending with it raises `TypeError("Cannot explain <source>")`.
  A binding named `indegrees` shadows it with
  `TypeError("indegrees is not an operation")`. Elsewhere it remains an
  ordinary name; no prefix or call alias, keyword, token kind, record
  field, graph mutation or new traversal is added.
- The authoritative contract is
  [input counts of reasoning selections](../nucleoid.spec.md#input-counts-of-reasoning-selections).

### Distances of reasoning selections

```
base = 2
rate = base * 3
fee = rate + 1
charge = fee * 2
total = charge + base
levels = total |> why |> distances
assert(levels, [0, 1, 1, 2, 3])
total = charge * 2
assert(levels, [0, 1, 2, 3, 4])
fee = 3
assert(levels, [0, 1, 2])
levels.length
```

- This is the complete `Nucleoid keeps reasoning distances live` program
  in `tests/reference.md`, without its title and expected-return metadata;
  it returns `3`.
- [NUC 164](nuc-0164.md) adds the final stage `selection |> distances`. It
  gives each step of the selection its distance, one non-negative integer
  per step in the selection's order: the number of edges on the shortest
  path by which the most recent `why` or `affects` reached it from that
  stage's input. A step's distance is the smallest `limit` for which
  `selection |> depth(limit)` keeps it, so the stage lists the values that
  `depth` filters by.
- Here the total reads the base directly, so the base starts at 1 although
  it also lies four edges down the chain through the charge, the fee and
  the rate. Once the total reads only the charge, the base moves to 4, and
  once the fee is a stated fact, the rate and the base leave the
  explanation.
- `why` keeps its inputs at distance 0, and every `affects` step is at 1 or
  more. A reference's own step and `model` are at 0. `stated`, `derived`,
  `depth`, `diff`, `path`, `intersect`, `except`, `origins`, `outcomes`,
  `isolated`, `intermediates`, `junctions`, `frontier`, `nearest`,
  `farthest` and `siblings` retain original distances. `union` and `xor`
  keep each side's own, and a later walk measures from its own input. An empty
  selection gives `[]`, and a selection that a `depth(null)` makes
  undefined gives undefined.
- The stage ends the pipeline, as `nodes`, `holds`, `edges` and
  `indegrees` do: a stage after it, or an `intersect`, `except`, `union`,
  `xor` or `path` argument that ends with it, has a list of numbers rather
  than a selection and raises `TypeError("Cannot explain <source>")`.
- Only `|>` followed by `distances` is the stage; `distances` stays an
  ordinary name everywhere else, and there is no prefix form. A local or
  parameter, variable, function or class named `distances` shadows the
  stage, as bindings shadow the other stages: the pipeline then raises
  `TypeError("distances is not an operation")` before selecting its
  source.
- The list stays live through every observation its selection made, so a
  rewiring, a new or deleted node and a replaced class-level rule move
  steps to other distances, and a declaration that holds it is a reasoning
  observer. It renders as `selection|>distances`.
- The authoritative contract is
  [distances of reasoning selections](../nucleoid.spec.md#distances-of-reasoning-selections).

### Entries of reasoning selections

```
base = 2
rate = base * 3
fee = rate + 1
total = fee * 2
trace = total |> why |> entries
assert(trace, [["total", 14], ["fee", 7], ["rate", 6], ["base", 2]])
base = 3
assert(trace, [["total", 20], ["fee", 10], ["rate", 9], ["base", 3]])
fee = 4
assert(trace, [["total", 8], ["fee", 4]])
trace
```

- This is the complete `Nucleoid keeps reasoning entries live` program in
  `tests/reference.md`, without its title and expected-return metadata; it
  returns `[["total",8],["fee",4]]`.
- [NUC 169](nuc-0169.md) adds the final stage `selection |> entries`. It
  gives each step of the selection as a two-item list `[node, holds]`, in
  the selection's order: the step's name, as `selection |> nodes` lists
  it, and the value it holds, as `selection |> holds` lists it. It is
  exactly `(selection).map(step => [step.node, step.holds])`, where
  `selection` is the selection that the pipeline before `entries` denotes,
  read as the stages read their source.
- Here the explanation pairs the total, the fee, the rate and the base
  with their values. A new base changes every value it reaches, and once
  the fee is a stated fact, the rate and the base leave the explanation.
- The selection is written as for `nodes`: a reference, which denotes its
  own one-step selection rather than its value, `model`, a prefix stage
  such as `why total`, or a pipeline of any of the stages above but the
  final ones. So `total |> entries` is `[["total", 8]]` at the end here.
  An empty selection gives `[]`, and a selection that a `depth(null)`
  makes undefined gives undefined.
- The stage ends the pipeline, as `nodes`, `holds`, `edges`, `indegrees`
  and `distances` do: a stage after it, or an `intersect`, `except`,
  `union`, `xor` or `path` argument that ends with it, has a list of pairs
  rather than a selection and raises `TypeError("Cannot explain <source>")`.
- Only `|>` followed by `entries` is the stage; `entries` stays an
  ordinary name everywhere else, and there is no prefix form. A local or
  parameter, variable, function or class named `entries` shadows the
  stage, as bindings shadow the other stages: the pipeline then raises
  `TypeError("entries is not an operation")` before selecting its source.
- The list stays live through every observation its selection made, the
  values it gives included, and a declaration that holds it is a reasoning
  observer. A stored declaration whose stage gives a `null` value settles
  to `null`, as for `holds`. It renders as `selection|>entries`.
- The authoritative contract is
  [entries of reasoning selections](../nucleoid.spec.md#entries-of-reasoning-selections).

### Live structure

- A reasoning assignment follows both values and graph structure.
- Declaring, replacing, or deleting a relationship refreshes its derivation and impact, even when its value stays the same.
- Subscriptions are replaced on every evaluation, including reasoning evaluated through a function or a class-level property rule.
- An empty impact selection still follows its source; an empty model selection still follows model membership.
- Replacing an observer with an ordinary relationship adds it to the model; restoring the reasoning expression removes it again.
- An explanation of an absent property is empty and fills in when the property is defined.
- Deleting an explained source empties its selection; defining it again restores the explanation.
- A name that was never defined raises `ReferenceError`, as an ordinary read does.

```
a = 1
exposure = affects a
b = a + 1
c = b * 2
```

- `exposure` changes from `[]` to steps for `b` and `c` without changing `a`.
- After `b = 0`, `exposure` is empty again.

### Observation and rollback

- Reasoning observers are neither selected nor traversed by graph walks; observing a model does not change its derivation or impact.
- `.value` freezes a selection just as it freezes any other reading.
- Structural refreshes use the propagation queue and wait for queued upstream changes to settle.
- A failed transaction restores the selection, its subscriptions, and its pending work.
- A caught failure discards only structural refreshes queued by its failing body, retaining work queued before it.
- The accepted specification already implements selections, pipelines,
  `model`, `why`, and `affects`; the NUC 48 candidate adds only the two
  state filters, [NUC 62](nuc-0062.md) adds NUC 11's `all` and `any`
  quantifiers, [NUC 65](nuc-0065.md) adds its `suppose` hypotheticals
  without `diff`, the [NUC 82](nuc-0082.md) candidate adds its `depth` stage
  without the `depth(x, n)` call form, and the [NUC 83](nuc-0083.md)
  candidate adds its `diff` as the `|> diff` stage, without the bare `diff`
  and its `before` and `after` fields, the [NUC 88](nuc-0088.md)
  candidate adds a `path(target)` stage that NUC 11 does not plan, and the
  [NUC 106](nuc-0106.md) candidate adds `intersect(other)` and
  `except(other)` stages, which NUC 11 does not plan either, the
  [NUC 112](nuc-0112.md) candidate adds a final `nodes` stage, which names
  the nodes of a selection and, unlike NUC 11's operations, returns a list
  rather than a selection, the [NUC 120](nuc-0120.md) candidate adds a
  `union(other)` stage, which NUC 11 does not plan either, the
  [NUC 121](nuc-0121.md) candidate adds a final `holds` stage, which gives
  the values of a selection's steps and, like `nodes`, returns a list, the
  [NUC 128](nuc-0128.md) candidate adds `origins` and `outcomes` stages,
  which keep the steps at the two ends of a selection and which NUC 11 does
  not plan either, the [NUC 133](nuc-0133.md) candidate adds a final
  `edges` stage, which lists the dependency edges of a selection's steps
  and, like `nodes` and `holds`, returns a list, and the
  [NUC 139](nuc-0139.md) candidate adds a `xor(other)` stage, the symmetric
  difference of two selections, which NUC 11 does not plan either. The
  goal-seeking that NUC 11 deferred is the statement of
  [Solve statements](#solve-statements), which [NUC 249](nuc-0249.md)
  adds, and the [NUC 252](nuc-0252.md) statements of
  [Maximize and minimize statements](#maximize-and-minimize-statements)
  find the best fact instead of the first one. The [NUC 282](nuc-0282.md)
  stage of [Backward chaining goal queries](#backward-chaining-goal-queries)
  names the conditions that a goal still needs, without candidates. Other
  NUC 11 operations remain proposals, not dependencies.

### Quantifiers

```
class Check
first = Check()
first.passed = true
ready = all c in Check: c.passed
failing = any c in Check: not c.passed
assert(ready, true)
assert(failing, false)
second = Check()
assert(ready, false)
assert(failing, true)
second.passed = true
assert(ready, true)
assert(failing, false)
ready
```

- This is the complete `Nucleoid states live facts with all and any` program
  in `tests/reference.md`, without its title and expected-return metadata; it
  returns `true`.
- [NUC 62](nuc-0062.md) adds `all NAME in COLLECTION: CONDITION` and
  `any NAME in COLLECTION: CONDITION`. The collection is a declared class's
  instances, in population order, or a list, including a reasoning selection
  such as `why c`. `all` is `false` at the first member whose condition is
  falsy and `true` otherwise, so an empty collection is `true`; `any` is
  `true` at the first truthy member and `false` otherwise.
- A declaration that uses a quantifier is live, with the reads and
  dependencies of `COLLECTION.every(NAME => CONDITION)` and
  `COLLECTION.some(NAME => CONDITION)`: it follows the population or list and
  what its condition read for the members it visited. A null collection or a
  null read stores `null`, and a collection that is neither null nor a list or
  instance list raises `TypeError("<collection> is not a collection")`.
- The condition is evaluated in place: it reads enclosing quantifier binders,
  function parameters and locals, `this`, and the instance of a class-level
  rule, so `all t in Task: any w in Worker: w.skill == t.skill` nests. The
  binder is not defined after the quantifier, and functions called from the
  condition still do not see it.
- The condition extends as far right as possible, like an arrow body, so
  parenthesize a quantifier to combine it, as in
  `(all v in scores: v > 0) ? "clean" : "dirty"`. Its collection ends at the
  quantifier's own colon. `if`, `else if` and direct-alternative headers, with
  or without their own colon, take quantifier conditions, and their header
  scans, including the native REPL's, pair that colon with its `all` or
  `any`.
- Where an operand begins, `all` or `any` directly followed by another name
  is otherwise the class reference `$Name` of [NUC 104](nuc-0104.md), as in
  `if any Order.total > 100:`. `all` and `any` stay ordinary names
  everywhere else, including `Name.all()`, the `.any(callback)` alias,
  variables, functions, keys and parameters. At the top level of a template
  interpolation a quantifier needs parentheses: `` `${(all v in xs: v)}` ``.
- [NUC 98](nuc-0098.md) adds `every NAME in COLLECTION: CONDITION` as a
  spelling of `all NAME in COLLECTION: CONDITION`. It builds the same node,
  renders as `(all ...)` and pairs its colon in header scans as `all` does,
  inside if statements too. `every Name` without `in` is the class
  reference `$Name` outside if statements and is rejected inside them, where
  `any Name` and `all Name` spell it. `every` stays an ordinary name
  elsewhere, including `xs.every(callback)`.
- The authoritative contract is the
  [quantifiers](../nucleoid.spec.md#quantifiers) section.

### Counting quantifiers

```
class Shift
class Nurse
day = Shift()
night = Shift()
Nurse(shift=day)
ana = Nurse(shift=day)
Nurse(shift=night)
covered = all s in Shift: at least 2 n in Nurse: n.shift == s
assert: covered, false
Nurse(shift=night)
assert: covered, true
ana.shift = night
covered
```

- This is the complete
  `Nucleoid states how many instances meet a condition with at least`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `false`.
- [NUC 176](nuc-0176.md) adds `exactly COUNT NAME in COLLECTION: CONDITION`,
  `at least COUNT NAME in COLLECTION: CONDITION` and
  `at most COUNT NAME in COLLECTION: CONDITION`. The collection and the
  condition read as in `all` and `any`. Every member is tested, and the
  number of members whose condition holds is compared with the count as
  `==`, `>=` and `<=` compare.
- The count is one operand, such as a number, a name or a member path,
  possibly after a prefix operator, and is evaluated once, before the
  collection. A count computed with a binary operator is parenthesized, as
  in `exactly (n + 1) x in xs: x > 3`.
- The condition is evaluated in place, so it reads enclosing binders,
  parameters, `this` and the instance of a class-level rule, and counting
  quantifiers nest: `covered` above needs no helper rule on `Shift`. A
  declaration that uses a counting quantifier is live, with the reads and
  dependencies of `COLLECTION.count(NAME -> CONDITION)` and its comparison,
  the count's first.
  A null collection stores `null`, and a collection that is neither null
  nor a list or instance list raises
  `TypeError("<collection> is not a collection")`.
- `exactly`, `at`, `least` and `most` stay ordinary names, and a `most`
  right after `at` is always a counting word, never the start of a
  [most quantifier](#most-quantifiers). Only an input
  that the accepted parser rejects is read with counting quantifiers, so
  without the quantifier's colon `exactly 1 o in Order` stays three
  juxtaposed statements, and the top level of a template interpolation
  needs parentheses: `` `${(exactly 1 o in xs: o)}` ``. `if`, `else if` and
  direct-alternative headers take counting quantifiers, and their header
  scans, including the native REPL's, pair the colon with its prefix.
- The authoritative contract is the
  [counting quantifiers](../nucleoid.spec.md#counting-quantifiers) section.

### Percentage quantifiers

```
class Delivery
Delivery(days=2, promised=3)
Delivery(days=1, promised=2)
Delivery(days=4, promised=4)
van = Delivery(days=5, promised=3)
reliable = at least 75% d in Delivery: d.days <= d.promised
assert: reliable, true
Delivery(days=6, promised=4)
assert: reliable, false
van.days = 3
reliable
```

- This is the complete
  `Nucleoid states what share of instances meet a condition with a percentage`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `true`.
- [NUC 217](nuc-0217.md) adds `exactly PERCENT% NAME in COLLECTION: CONDITION`,
  `at least PERCENT% NAME in COLLECTION: CONDITION` and
  `at most PERCENT% NAME in COLLECTION: CONDITION`. The collection and the
  condition read as in the counting quantifiers. Every member is tested,
  and `100` times the number of members whose condition holds is compared
  with the percentage times the number of members, as `==`, `>=` and `<=`
  compare, so `reliable` above holds at three of four deliveries on time,
  fails at three of five and holds again at four of five.
- The percentage is one operand, as a count is, evaluated once, before the
  collection, and must be a number from `0` to `100`; anything else,
  `null`, a missing property and a numeric string included, raises
  `TypeError("percentage expects a number from 0 to 100")` before the
  collection is read. A percentage computed with a binary operator is
  parenthesized, as in `at least (100 - slack)% x in xs: x`. After
  `exactly`, a percentage that begins with `(`, `[`, `-` or `+` keeps its
  accepted reading as a call, a subscript or arithmetic on `exactly`, so
  `if exactly (5)% x in xs: r = 7` calls `exactly`; name such a
  percentage first.
- All three forms are `true` on an empty collection, and `at least 50%`
  holds at exactly half, where a [most quantifier](#most-quantifiers) is
  `false`. The condition is evaluated in place, so percentage quantifiers
  nest and read enclosing binders, parameters, `this` and the instance of a
  class-level rule, and a declaration that uses one is live, with the reads
  and dependencies of a counting quantifier, the percentage's first.
- The `%` stays the remainder operator everywhere else, and only an input
  that the accepted parser rejects is read with percentage quantifiers, so
  without the quantifier's colon `at least 50% x in xs` stays three
  juxtaposed statements, and the top level of a template interpolation
  needs parentheses: `` `${(at least 50% x in xs: x)}` ``. `if`, `else if`
  and direct-alternative headers take percentage quantifiers, and their
  header scans, including the native REPL's, pair the colon with its
  prefix.
- The authoritative contract is the
  [percentage quantifiers](../nucleoid.spec.md#percentage-quantifiers)
  section.

### None quantifiers

```
class Team
class Worker
red = Team(open=true)
blue = Team()
bo = Worker(team=red, leave=true)
ana = Worker(team=blue, lead=true)
staffed = none t in Team: t.open && none w in Worker: w.team == t && w.lead
present = none w in Worker: w.lead && w.leave
assert: [staffed, present], [false, true]
ana.team = red
assert: staffed, true
bo.lead = true
assert: present, false
blue.open = true
staffed
```

- This is the complete
  `Nucleoid states that no open team lacks a lead with nested none quantifiers`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `false`.
- [NUC 189](nuc-0189.md) adds `none NAME in COLLECTION: CONDITION`. It is
  `false` at the first member whose condition is truthy and `true`
  otherwise, so an empty collection is `true`: exactly the negation of
  `any NAME in COLLECTION: CONDITION`, with the same reads, dependencies,
  short-circuit and errors. A null collection stores `null`, as `any` does.
- The collection and the condition read as in `all` and `any`, so the
  condition reads enclosing binders, parameters, `this` and the instance of
  a class-level rule, and none quantifiers nest: `staffed` holds when no
  open team is without a lead. A declaration that uses one is live, and
  `if`, `else if` and direct-alternative headers take none conditions, with
  their header scans, including the native REPL's, pairing its colon.
- `none` stays an ordinary name. Only an input that the accepted parser and
  its later runs reject is read with none quantifiers, so without the
  quantifier's colon `none c in C` stays two juxtaposed statements, and the
  top level of a template interpolation needs parentheses:
  `` `${(none x in xs: x)}` ``. Mustache groups never read them, so
  `"{{none x in xs: x}}"` stays text.
- The authoritative contract is the
  [none quantifiers](../nucleoid.spec.md#none-quantifiers) section.

### Uniqueness quantifiers

```
class Team
class Worker
red = Team()
ana = Worker(team=red)
bo = Worker(team=Team())
staffed = all t in Team: one w in Worker: w.team == t && w.lead
solo = one w in Worker: w.lead
assert: [staffed, solo], [false, false]
ana.lead = true
assert: [staffed, solo], [false, true]
bo.lead = true
assert: [staffed, solo], [true, false]
Worker(team=red, lead=true)
staffed
```

- This is the complete
  `Nucleoid states that every team has exactly one lead with nested one quantifiers`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `false`.
- [NUC 245](nuc-0245.md) adds `one NAME in COLLECTION: CONDITION`. It is
  `true` when the condition holds for exactly one member and `false`
  otherwise, so an empty collection is `false`: it is
  `exactly 1 NAME in COLLECTION: CONDITION`, with the same reads,
  dependencies, steps and errors. Every member is tested, and a null
  collection stores `null`, as `exactly 1` does.
- The collection and the condition read as in `all`, `any` and `none`, so
  the condition reads enclosing binders, parameters, `this` and the
  instance of a class-level rule, and uniqueness quantifiers nest:
  `staffed` holds when every team has exactly one lead. A declaration with
  a uniqueness quantifier is live, and `if`, `else if`, `while` and
  direct-alternative headers take uniqueness conditions.
- In interactive use, the header scan of the line REPL and the workspace
  does not count a uniqueness quantifier. A colon-free `if` header such as
  `if one v in xs: v > 6` that starts an input in the line REPL runs alone
  and reports the error of the accepted revision, and neither interface
  indents the line after such an `if` or `else if` header. Write the
  header's colon, `if one v in xs: v > 6:`, or parenthesize the
  quantifier, `if (one v in xs: v > 6)`: both open the block in the line
  REPL, piped or typed, and in the workspace.
- `one` stays an ordinary name. Only an input that the accepted parser and
  its later runs reject is read with uniqueness quantifiers, so without the
  quantifier's colon `one v in xs` stays two juxtaposed statements,
  `exactly one v in xs: v` keeps counting with the variable `one`, and the
  top level of an interpolation needs parentheses:
  `` `${(one v in xs: v > 6)}` ``. A uniqueness quantifier takes no guard
  and no binder groups, and mustache groups never read it, so
  `"{{one v in xs: v}}"` stays text.
- The authoritative contract is the
  [uniqueness quantifiers](../nucleoid.spec.md#uniqueness-quantifiers)
  section.

### Definite descriptions

```
class Account
ana = Account(number=7)
owner = the a in Account: a.number == 7
assert: owner, ana
bo = Account(number=7)
assert: owner, null
ana.number = 9
assert: owner, bo
bo.number = 8
owner
```

- This is the complete
  `Nucleoid refers to the one instance that meets a condition with a definite description`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `null`.
- [NUC 198](nuc-0198.md) adds `the NAME in COLLECTION: CONDITION`. It is the
  one member of the collection whose condition is truthy, and `null` when
  no member's condition is or more than one member's is, as Kotlin's
  `singleOrNull(predicate)` answers. The walk stops at a second member that
  meets the condition, and members are counted, not distinct values, so
  `the v in [1, 1]: v == 1` is `null`.
- The result is the member itself, so `owner` above is the instance `ana`,
  then `null` while two accounts carry the number, then `bo`. The
  collection and the condition read as in `all` and `any`: the condition
  reads enclosing binders, parameters, `this` and the instance of a
  class-level rule, a null collection stores `null`, and any other value
  that is not a list or a class's instances raises
  `TypeError("<collection> is not a collection")`. A declaration that holds
  a description is live, and `if`, `else if` and direct-alternative headers
  take one, testing the member with the truthiness of `if`.
- The `null` of no member or several is a value, as `find`'s is, so
  `(the v in xs: v > 9) ?? 0` is `0`. Parenthesize a description to read
  from it, as in `(the c in Customer: c.id == 7).name`.
- `the` stays an ordinary name. Only an input that the accepted parser and
  its later runs reject is read with definite descriptions, so without the
  description's colon `the v in xs` stays two juxtaposed statements, and the
  top level of a template interpolation needs parentheses:
  `` `${(the x in xs: x)}` ``. Mustache groups never read them, so
  `"{{the x in xs: x}}"` stays text.
- The authoritative contract is the
  [definite descriptions](../nucleoid.spec.md#definite-descriptions)
  section.

### Most quantifiers

```
class Player
Player(wins=3, losses=1)
bo = Player(wins=2, losses=5)
Player(wins=4, losses=0)
winning = most p in Player: p.wins > p.losses
assert: winning, true
Player(wins=1, losses=1)
assert: winning, false
bo.wins = 6
winning
```

- This is the complete
  `Nucleoid states that most instances meet a condition with most`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `true`.
- [NUC 202](nuc-0202.md) adds `most NAME in COLLECTION: CONDITION`. It is
  `true` when the condition is truthy for more than half of the members and
  `false` otherwise, so an empty collection is `false`, and so is exactly
  half: `winning` above holds with two of three players ahead, turns
  `false` when a fourth, level player leaves two of four ahead, and holds
  again when `bo` pulls ahead.
- Every member is tested, as in the counting quantifiers, and a most
  quantifier gives what
  `at least (COLLECTION.length / 2 + 0.5) NAME in COLLECTION: CONDITION`
  gives, with the collection evaluated once. The collection and the
  condition read as in `all` and `any`: the condition reads enclosing
  binders, parameters, `this` and the instance of a class-level rule, a
  null collection stores `null`, and any other value that is not a list or
  a class's instances raises `TypeError("<collection> is not a collection")`.
  A declaration that holds one is live, and `if`, `else if` and
  direct-alternative headers take one.
- `most` stays an ordinary name. Only an input that the accepted parser and
  its later runs reject is read with most quantifiers, so without the
  quantifier's colon `most x in xs` stays two juxtaposed statements, a
  `most` right after `at` stays a counting word, and the top level of a
  template interpolation needs parentheses: `` `${(most x in xs: x)}` ``.
  Mustache groups never read them, so `"{{most x in xs: x}}"` stays text.
- The authoritative contract is the
  [most quantifiers](../nucleoid.spec.md#most-quantifiers) section.

### Guarded quantifiers

```
class Order
Order(paid=true, shipped=true)
late = Order(paid=false, shipped=false)
done = every o in Order if o.paid: o.shipped
assert: done, true
late.paid = true
assert: done, false
late.shipped = true
done
```

- This is the complete
  `Nucleoid restricts a quantifier to the members that pass its guard`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `true`.
- [NUC 206](nuc-0206.md) lets `all`, `every` and `any` take a guard,
  `if GUARD`, between the collection and the colon. `done` above states
  that every paid order has shipped: the unpaid `late` order is skipped, so
  `done` holds, turns `false` once `late` is paid, and holds again once it
  ships.
- `all NAME in COLLECTION if GUARD: CONDITION` is exactly
  `all NAME in COLLECTION: not (GUARD) or (CONDITION)`, and
  `any NAME in COLLECTION if GUARD: CONDITION` is exactly
  `any NAME in COLLECTION: (GUARD) and (CONDITION)`, whose rendering graph
  keys and `why` show. The guard is tested first for each member, so a skipped member's
  condition never runs, and a guard that admits no member makes `all`
  `true` and `any` `false`.
- A conditional collection keeps its reading:
  `all x in xs if c else ys: x > 2` ranges over `xs if c else ys`. Only
  `all`, `every` and `any` take a guard; `none`, `the`, `most` and the
  counting quantifiers keep their accepted errors after an `if`, and
  mustache groups never read guards.
- The authoritative contract is the
  [guarded quantifiers](../nucleoid.spec.md#guarded-quantifiers) section.

### Quantifier binder groups

```
slots = [{start: 9, end: 11}, {start: 13, end: 15}]
breaks = [{start: 11, end: 12}]
open = every s in slots, b in breaks: s.end <= b.start or b.end <= s.start
assert: open, true
breaks.push({start: 14, end: 16})
open
```

- This is the complete
  `Nucleoid quantifies over several binder groups at once`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `false`.
- [NUC 207](nuc-0207.md) lets one `all`, `every` or `any` bind several
  names, each over its own collection, separated by commas. `open` above
  states that no slot overlaps a break: every pair of a slot and a break
  keeps them apart, until a break from `14` to `16` overlaps the second
  slot.
- A quantifier with groups is exactly the same quantifier nested once per
  group, left to right: `all x in xs, y in ys: P` is
  `all x in xs: all y in ys: P`, whose rendering graph keys and `why` show,
  with its evaluation order, short-circuiting and dependencies. A later
  group's collection may read an earlier binder, as in
  `all t in Team, w in t.members: w.hours <= t.limit`, and a guard after
  the last group restricts the whole tuple.
- Only `all`, `every` and `any` take groups; the two-name binder
  `all a, b in xs` is not added, `none`, `the`, `most` and the counting
  quantifiers keep their accepted errors after a comma, and mustache
  groups never read binder groups.
- The authoritative contract is the
  [quantifier binder groups](../nucleoid.spec.md#quantifier-binder-groups)
  section.

### All-distinct quantifiers

```
class Commit
Commit(id="4f2a")
Commit(id="4f9c")
Commit(id="7b1d")
unique = k -> all distinct c in Commit: c.id[:k]
assert: unique(2), false
assert: unique(3), true
Commit(id="7b14")
unique(3)
```

- This is the complete
  `Nucleoid states that no two members share a key with all distinct`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `false`.
- [NUC 204](nuc-0204.md) adds `all distinct NAME in COLLECTION: KEY` and
  its `every distinct` spelling. It is `true` when no two members give
  equal keys and `false` otherwise: `unique(2)` finds two commits whose ids
  begin with `4f`, `unique(3)` tells the three apart, and the fourth
  commit, `7b14`, shares `7b1` with `7b1d`.
- The key is evaluated in place, so it reads the lambda's parameter `k`,
  which a `distinct` callback cannot; it reads enclosing binders, `this`
  and the instance of a class-level rule too. Keys are evaluated in member
  order and compared with the deep equality of `distinct`: the quantifier
  is `false` at the first key that it finds equal to an earlier one, and
  once it has evaluated every key, it compares the keys that hold objects
  again as they stand, so it then gives what the `distinct` count of the
  same keys gives. A collection with fewer than two members is `true`
  without evaluating a key. A null collection stores `null`, and a value
  that is not a list or a class's instances raises
  `TypeError("<collection> is not a collection")`.
- `distinct` stays an ordinary name. Only an input that the accepted parser
  and its later runs reject is read with all-distinct quantifiers, so
  without its colon `all distinct v in xs` keeps its accepted reading,
  `all distinct in xs: distinct > 0` still quantifies with a binder named
  `distinct`, and the top level of a template interpolation needs
  parentheses: `` `${(all distinct x in xs: x)}` ``. Mustache groups never
  read them, so `"{{all distinct v in xs: v}}"` stays text.
- Only `all` and `every` take `distinct`, with neither a guard nor binder
  groups: `any`, `none`, `the`, `most` and the counting quantifiers keep
  their accepted errors before it, and a filtered collection states a
  guard, as in `all distinct a in Account.filter(.open): a.number`.
- The authoritative contract is the
  [all-distinct quantifiers](../nucleoid.spec.md#all-distinct-quantifiers)
  section.

### All-equal quantifiers

```
words = ["prefix", "prefab", "press"]
shared = k -> all equal w in words: w[:k]
assert: [shared(3), shared(4)], [true, false]
words.pop()
assert: shared(4), true
words.push("pretty")
[shared(3), shared(4)]
```

- This is the complete
  `Nucleoid states that every member gives the same key with all equal`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `[true,false]`.
- [NUC 250](nuc-0250.md) adds `all equal NAME in COLLECTION: KEY` and its
  `every equal` spelling. It is `true` when every member gives the same key
  and `false` otherwise: `shared(3)` finds that every word begins with
  `pre`, `shared(4)` tells `pref` from `pres`, popping `press` leaves two
  words that begin with `pref`, and the pushed `pretty` begins with `pret`.
- The key is evaluated in place, so it reads the lambda's parameter `k`,
  which a `distinct` callback cannot; it reads enclosing binders, `this`
  and the instance of a class-level rule too. Keys are evaluated in member
  order and compared with the first key under the deep equality of
  `distinct`: the quantifier is `false` at the first key that does not
  match the first, and once it has evaluated every key, it compares the
  keys that hold objects with the first again as they stand, so it then
  gives what `distinct(...).length <= 1` of the same keys gives. A
  collection with fewer than two members is `true` without evaluating a
  key. A null collection stores `null`, and a value that is not a list or a
  class's instances raises `TypeError("<collection> is not a collection")`.
- `equal` stays an ordinary name. Only an input that the accepted parser
  and its later runs reject is read with all-equal quantifiers, so without
  its colon `all equal v in xs` keeps its accepted reading,
  `all equal in xs: equal > 0` still quantifies with a binder named
  `equal`, and the top level of a template interpolation needs
  parentheses: `` `${(all equal x in xs: x)}` ``. Mustache groups never
  read them, so `"{{all equal v in xs: v}}"` stays text.
- Only `all` and `every` take `equal`, with neither a guard nor binder
  groups: some two members differing is `not all equal v in xs: v`, and a
  filtered collection states a guard, as in
  `all equal i in Item.filter(.open): i.currency`. In the line REPL and the
  workspace, a colon-free `if` header that holds one needs its suite colon
  or parentheses, as in `if all equal v in xs: v:`.
- The authoritative contract is the
  [all-equal quantifiers](../nucleoid.spec.md#all-equal-quantifiers)
  section.

### Consecutive quantifiers

```
temps = [12, 14, 13, 17]
steady = k -> all consecutive a, b in temps: Math.abs(b - a) <= k
crosses = k -> any consecutive a, b in temps: a < k and b >= k
assert: [steady(2), steady(4), crosses(15)], [false, true, true]
temps.pop()
assert: [steady(2), crosses(15)], [true, false]
temps.push(10)
[steady(2), steady(3), crosses(13)]
```

- This is the complete
  `Nucleoid states that every two neighbors meet a condition with all consecutive`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `[false,true,true]`.
- [NUC 251](nuc-0251.md) adds
  `all consecutive NAME, NAME in COLLECTION: CONDITION` and its
  `every consecutive` and `any consecutive` spellings. Its names bind
  consecutive members, in order: `all consecutive` is `true` when the
  condition holds for every run of consecutive members, and
  `any consecutive` when it holds for some run. `steady(2)` fails at the
  step from `13` to `17`, `steady(4)` allows it, and `crosses(15)` finds
  `13` followed by `17`. Popping `17` leaves no crossing, and the pushed
  `10`, `3` below `13`, needs `steady(3)`.
- With `n` names, the runs are the windows that `windows(n)` lists, and
  three names bind runs of three, as in
  `any consecutive a, b, c in hs: b > a and b > c`. A collection with
  fewer members than names has no run, so `all consecutive` is `true` and
  `any consecutive` `false` without evaluating the condition. The runs are
  visited in member order up to the first one that decides the quantifier,
  so with a condition that reads only its names and state it gives what
  `windows(n).every([a, b] -> ...)` or `some` gives. The condition is
  evaluated in place, so it reads the lambda's parameter `k`, which a
  `windows` callback cannot; it reads enclosing binders, `this` and the
  instance of a class-level rule too. A null collection stores `null`,
  and a value that is not a list or a class's instances raises
  `TypeError("<collection> is not a collection")`.
- `consecutive` stays an ordinary name. Only an input that the accepted
  parser and its later runs reject is read with consecutive quantifiers,
  so `all consecutive in xs: consecutive > 0` still quantifies with a
  binder named `consecutive`, and the top level of a template
  interpolation needs parentheses:
  `` `${(all consecutive a, b in xs: a <= b)}` ``. Mustache groups never
  read them, so `"{{all consecutive a, b in xs: a <= b}}"` stays text.
- Only `all`, `every` and `any` take `consecutive`, with two or more
  different names and neither a guard nor binder groups: no two neighbors
  matching is `not any consecutive a, b in xs: a == b`, and a filtered
  collection takes the runs of the members that pass. In the line REPL and
  the workspace, a colon-free `if` header that holds one needs its suite
  colon or parentheses, as in `if all consecutive a, b in xs: b > a:`.
- The authoritative contract is the
  [consecutive quantifiers](../nucleoid.spec.md#consecutive-quantifiers)
  section.

### Plural descriptions

```
class Product
tea = Product(stock=3, min=5)
jam = Product(stock=1, min=1)
reorder = those p in Product: p.stock < p.min
assert: reorder, [tea]
salt = Product(stock=9, min=7)
jam.stock = 0
assert: reorder, [tea, jam]
salt.stock = 6
reorder.length
```

- This is the complete
  `Nucleoid lists the instances that meet a condition with a plural description`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `3`.
- [NUC 228](nuc-0228.md) adds `those NAME in COLLECTION: CONDITION`, the
  plural of the definite description `the`. It is a new list of the
  members of the collection whose condition is truthy, in collection order.
  Every member is tested, and members are listed, not distinct values, so
  `those v in [1, 1, 2]: v == 1` is `[1, 1]`.
- `reorder` above lists the products whose stock is below their minimum:
  `tea` at first, then `jam` once its stock drops, then `salt` too. The
  collection and the condition read as in `all`, `any` and `the`: the
  condition reads enclosing binders, parameters, `this` and the instance of
  a class-level rule, a null collection stores `null`, and any other value
  that is not a list or a class's instances raises
  `TypeError("<collection> is not a collection")`. A declaration that holds
  a description is live.
- With binder groups, as `all` and `any` take them,
  `those x in xs, y in ys: CONDITION` lists one record `{x: ..., y: ...}`
  for each pair of members that meets the condition, in the nested order,
  the first group outermost. A later group's collection may read an
  earlier binder, as in `those t in Team, w in t.members: w.hours > t.limit`,
  and a null later collection adds no record for its tuple.
- A list is truthy even when it is empty, so a header tests a description's
  `length`, as in `if (those v in xs: v > 9).length: ...`. Parenthesize a
  description to read from it, as in `(those o in Order: o.late).length`.
- `those` stays an ordinary name. Only an input that the accepted parser and
  its later runs reject is read with plural descriptions, so without the
  description's colon `those v in xs` stays two juxtaposed statements, a
  guard such as `those x in xs if x > 1: x` is not read, and the top level
  of a template interpolation needs parentheses:
  `` `${(those x in xs: x)}` ``. Mustache groups never read them, so
  `"{{those x in xs: x}}"` stays text.
- The authoritative contract is the
  [plural descriptions](../nucleoid.spec.md#plural-descriptions) section.

### First and last descriptions

```
class Train
a = Train(at=8)
b = Train(at=10)
c = Train(at=17)
early = first t in Train: t.at > 9
late = last t in Train: t.at < 18
assert: [early, late], [b, c]
c.at = 20
assert: [early, late], [b, b]
a.at = 18
b.at = 18
[early, late]
```

- This is the complete
  `Nucleoid refers to the first and last instances that meet a condition`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `[{"id":"a","at":18},null]`.
- [NUC 232](nuc-0232.md) adds `first NAME in COLLECTION: CONDITION` and
  `last NAME in COLLECTION: CONDITION`. A first description is the first
  member of the collection whose condition is truthy, a last description
  the last one, and either is `null` when no member's condition is, as
  Kotlin's `firstOrNull(predicate)` and `lastOrNull(predicate)` answer. The
  walk tests the members from the start or from the end and stops at the
  first one that meets the condition.
- The result is the member itself, so `early` above is the train `b`, the
  first train after `9`, until `a` moves to `18`, and `late` is `c`, then
  `b` once `c` runs at `20`, then `null` once no train runs before `18`.
  The collection and the condition read as in `the`: the condition reads
  enclosing binders, parameters, `this` and the instance of a class-level
  rule, a null collection stores `null`, and any other value that is not a
  list or a class's instances raises
  `TypeError("<collection> is not a collection")`. A declaration that holds
  a description is live, and `if`, `else if`, `while` and
  direct-alternative headers take one, testing the member with the
  truthiness of `if`.
- The `null` of no member is a value, as `find`'s is, so
  `(first v in xs: v > 9) ?? 0` is `0`. Parenthesize a description to read
  from it, as in `(last o in Order: o.paid).total`.
- `first` and `last` stay ordinary names, and the methods `xs.first(f)` and
  `xs.last(f)` keep their meaning. Only an input that the accepted parser
  and its later runs reject is read with first and last descriptions, so
  without the description's colon `first v in xs` stays two juxtaposed
  statements, and the top level of a template interpolation needs
  parentheses: `` `${(first x in xs: x)}` ``. Mustache groups never read
  them, so `"{{first x in xs: x}}"` stays text.
- The authoritative contract is the
  [first and last descriptions](../nucleoid.spec.md#first-and-last-descriptions)
  section.

### Count descriptions

```
class Room
Room(beds=2, guests=2)
loft = Room(beds=3, guests=1)
full = count r in Room: r.guests >= r.beds
assert: full, 1
Room(beds=1, guests=1)
loft.guests = 3
assert: full, 3
loft.beds = 4
full
```

- This is the complete
  `Nucleoid counts the instances that meet a condition with a count description`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `2`.
- [NUC 235](nuc-0235.md) adds `count NAME in COLLECTION: CONDITION`, the
  number of members of the collection whose condition is truthy, `0` when
  no member's condition is, as LINQ's `Count(predicate)` and Kotlin's
  `count { }` answer. The walk tests every member, in collection order, and
  counts equal members apart.
- `full` counts the rooms whose guests fill their beds: `1` at first, `3`
  once a full room is created and `loft` takes a third guest, and `2` once
  `loft` gains a fourth bed. The collection and the condition read as in
  `those`: the condition reads enclosing binders, parameters, `this` and
  the instance of a class-level rule, which a callback cannot, a null
  collection stores `null`, and any other value that is not a list or a
  class's instances raises `TypeError("<collection> is not a collection")`.
  A declaration that holds a count description is live, and `if`,
  `else if`, `while` and direct-alternative headers take one, testing the
  count with the truthiness of `if`, so a count of `0` skips the suite.
- `count` stays an ordinary name, and the methods `xs.count(f)` and
  `Worker.count(f)` keep their meaning. Only an input that the accepted
  parser and its later runs reject is read with count descriptions, so
  without the description's colon `count v in xs` stays two juxtaposed
  statements, and the top level of a template interpolation needs
  parentheses: `` `${(count x in xs: x)}` ``. Mustache groups never read
  them, so `"{{count x in xs: x}}"` stays text. The native REPL waits for
  the indented suite of a header such as `if count v in xs: v > 4`, as it
  does for `if first v in xs: v > 4`, and submits `if count v in xs`, whose
  opener has no colon of its own, at once; every header that the accepted
  parser reads, such as `if count > 1:` or `for count in xs:`, buffers as
  before.
- The authoritative contract is the
  [count descriptions](../nucleoid.spec.md#count-descriptions) section.

### Hypotheticals

- `suppose PREMISE:` followed by a suite runs the premise statement and the
  suite in a hypothetical world, then rolls back everything they did:
  writes, created instances, declarations, propagation, reasoning observers
  and local bindings. `suppose:` has no premise. The suite is an indented
  block or same-line statements separated by `;`, as for `if`.
- Rules propagate inside the block exactly as they do outside, so
  assertions there see the values the model derives in that world.
- `TARGET = suppose ...` keeps the value of the block's last expression as
  a snapshot. It is assigned as a literal with no dependency, so it does not
  follow later changes. An assigned block that does not end in an
  expression raises `TypeError("suppose has no value")` before it runs.
  Without a target, the statement's value is the block's value, or `null`,
  and the native REPL prints it.
- Values leave the block as plain data. Objects, instances and reasoning
  steps are copied into plain objects that keep the values they had in the
  hypothetical world, a class declared inside the block leaves as `null`,
  and a function stays callable. An error, a thrown value or a `return`
  leaves after the rollback.
- Blocks nest, and they work in functions, methods, loops and class-level
  rules; each run of the enclosing statement runs the block again. A block
  adds no dependency to whatever runs it. `suppose` stays an ordinary name
  everywhere else, and a colon-free `suppose x = 1` keeps meaning the name
  `suppose` followed by `x = 1`.

```
class Item(price): this.price = price
$Item.premium = $Item.price > 10
premium = Item.filter(item -> item.premium).length
pen = Item(3)
book = Item(12)
suppose Item(20): assert: premium, 2
raised = suppose pen.price = 15: premium
assert: raised, 2
assert: premium, 1
assert: Item.length, 2
suppose book.price = 5: premium
```

- This is the complete `Nucleoid answers what if questions with suppose`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `0`.
- The authoritative contract is the
  [hypotheticals](../nucleoid.spec.md#hypotheticals) section.

### Hypothetical differences

```
price = 10
qty = 3
shipping = 5
subtotal = price * qty
total = subtotal + shipping
free = total > 100
def impact() => (model |> diff).map(step => step.node)
bulk = suppose qty = 4: impact()
assert(bulk, ["qty", "subtotal", "total"])
price = 30
bulk = suppose qty = 4: impact()
assert(free, false)
bulk
```

- This is the complete `Nucleoid lists what a hypothetical changes with diff`
  program in `tests/reference.md`, without its title and expected-return
  metadata; it returns `["qty","subtotal","total","free"]`.
- [NUC 83](nuc-0083.md) adds the stage `selection |> diff`. Inside a
  `suppose` block it keeps the steps whose node the model did not hold when
  the innermost running block began, its premise included, or whose value
  differs from the value the node held then, in their order and with their
  fields unchanged. `model |> diff` therefore lists what a hypothetical
  added or changed without naming any node: a fourth unit changes the
  quantity, the subtotal and the total, and also `free` once the price is 30.
- Values compare as a write compares the value it stores with the one it
  replaces: numbers by value and sign with `NaN` equal to `NaN`, lists item
  by item, and objects, instances and function values by identity. Classes,
  named functions, conditions and blocks hold `null` in a step, so only
  their appearance counts. An equal-valued write, a restored value and a
  write undone by a caught failure are not differences.
- The running block is dynamic: a function, method or lambda called inside a
  block compares with that block, and a nested block with its own start.
  Outside every block the stage raises
  `TypeError("Cannot use 'diff' outside suppose")`.
- Only `|>` followed by `diff` is the stage; `diff` stays an ordinary name
  everywhere else, so a bare `diff` is still a reference. A local or
  parameter, variable, function or class named `diff` shadows the stage, as
  bindings shadow the state filters and `depth`: the stage then raises
  `TypeError("diff is not an operation")` before selecting its source.
- The selection stays live through every observation its source made,
  composes with `why`, `affects`, `stated`, `derived` and `depth` in any
  order, and renders as `selection|>diff`.
- The authoritative contract is the
  [hypothetical differences](../nucleoid.spec.md#hypothetical-differences)
  section.

Implemented semantic basis: the [root specification](../nucleoid.spec.md).
Proposal context: [NUC 11](nuc-0011.md), [NUC 48](nuc-0048.md),
[NUC 62](nuc-0062.md) and [NUC 65](nuc-0065.md).

---

## 13. Error Reference

Messages are exact and are part of the observable behaviour of the language.

### ReferenceError

| Condition | Message |
| --- | --- |
| Reading an undefined variable | `<name> is not defined` |
| Throwing an undefined reference | `<name> is not defined` |
| Using a deleted variable or instance | `<name> is not defined` |
| Creating an instance of an undeclared type | `<Name> is not defined` |
| Writing through an undefined instance property | `<path> is not defined` |
| Writing through an undefined class-level reference | `<Name>.<property> is not defined` |
| Reading `.value` of an undefined property | `<path> is not defined` |
| Reading `.value` of a property selector's undefined argument | `.value is not defined` |
| Declaring a variable with no value | `Missing definition` |

### TypeError

| Condition | Message |
| --- | --- |
| An assignment that would close a dependency cycle, unless every read on it is a fixed class history anchor | `Circular Dependency` |
| A type declaration that would close an inheritance cycle | `Circular Inheritance` |
| Deleting an instance that still has properties | `Cannot delete object '<id>'` |
| Using `value` as a property name | `Cannot use 'value' as a property` |
| Calling an unknown function of a built-in or list | `<Object>.<name> is not a function` |
| A string's `join` whose first argument is neither a list nor a declared class's instances, including a string or a missing argument | `<receiver>.join is not a function` |
| Missing or non-function `flatMap` callback, even on an empty receiver | `flatMap expects a function` |
| Missing or non-function `find`, `findIndex`, `findLast` or `findLastIndex` callback, even on an empty receiver | `<name> expects a function` |
| A supplied `first` or `last` argument that is not a function, including `null`, even on an empty receiver | `first expects a function` or `last expects a function` |
| A supplied `sum` selector that is not a function, including `null`, even on an empty receiver | `sum expects a function` |
| A supplied `average` selector that is not a function, including `null`, even on an empty receiver | `average expects a function` |
| A supplied `median` selector that is not a function, including `null`, even on an empty receiver | `median expects a function` |
| A supplied `product` selector that is not a function, including `null`, even on an empty receiver | `product expects a function` |
| A supplied `variance` or `stdev` selector that is not a function, including `null`, even on an empty receiver | `variance expects a function` or `stdev expects a function` |
| A `quantile` rank that is not a number from `0` to `1`, including a missing rank, NaN, `null`, a numeric string or a boolean, even on an empty receiver | `quantile expects a number from 0 to 1` |
| A supplied `quantile` selector that is not a function, including `null`, even on an empty receiver | `quantile expects a function` |
| A `zip` argument that is neither a list nor a declared class's instances, including a missing argument, a string or `null`, even on an empty receiver | `zip expects a list` |
| A supplied `zip` combiner that is not a function, including `null`, even on an empty receiver | `zip expects a function` |
| A `chunk` size that is not a positive whole number, including a missing size, `0`, a fraction, NaN, `null`, a numeric string or a boolean, even on an empty receiver | `chunk expects a positive whole number` |
| A `transpose` row that is not a list, including `null`, a string, a number or a class's instance, the first failing row in row order deciding | `<receiver>.transpose expects a list of lists` |
| A `transpose` row whose length differs from the first row's, the first failing row in row order deciding | `<receiver>.transpose expects rows of equal length` |
| A `windows` size that is not a positive whole number, including a missing size, `0`, a fraction, NaN, `null`, a numeric string or a boolean, even on an empty receiver | `windows expects a positive whole number` |
| A supplied `max` or `min` selector that is not a function, including `null`, even on an empty receiver | `max expects a function` or `min expects a function` |
| A supplied `distinct` selector that is not a function, including `null`, even on an empty receiver | `distinct expects a function` |
| Missing or non-function `count` predicate, including `null`, even on an empty receiver | `count expects a function` |
| A supplied `mode` selector that is not a function, including `null`, even on an empty receiver | `mode expects a function` |
| Missing or non-function `maxBy` or `minBy` selector, including `null`, even on an empty receiver | `maxBy expects a function` or `minBy expects a function` |
| Missing or non-function `sortBy` selector, including `null`, even on an empty receiver | `sortBy expects a function` |
| Missing or non-function `partition` predicate, including `null`, even on an empty receiver | `partition expects a function` |
| Missing or non-function `clusters` function, including `null`, even on an empty receiver | `clusters expects a function` |
| An `all` or `any` quantifier over a value that is neither null nor a list or a declared class's instances | `<collection> is not a collection` |
| A generator argument with a source that is neither null nor a list or a declared class's instances | `<source> is not a collection` |
| An `exactly`, `at least` or `at most` counting quantifier over a value that is neither null nor a list or a declared class's instances | `<collection> is not a collection` |
| A percentage quantifier's percentage that is not a number from `0` to `100`, including a missing percentage, NaN, `null`, a numeric string or a boolean, even over an empty, null or invalid collection | `percentage expects a number from 0 to 100` |
| An `exactly`, `at least` or `at most` percentage quantifier over a value that is neither null nor a list or a declared class's instances | `<collection> is not a collection` |
| A `the` definite description over a value that is neither null nor a list or a declared class's instances | `<collection> is not a collection` |
| A `most` quantifier over a value that is neither null nor a list or a declared class's instances | `<collection> is not a collection` |
| An `all distinct` or `every distinct` quantifier over a value that is neither null nor a list or a declared class's instances | `<collection> is not a collection` |
| An `all equal` or `every equal` quantifier over a value that is neither null nor a list or a declared class's instances | `<collection> is not a collection` |
| An `all consecutive`, `every consecutive` or `any consecutive` quantifier over a value that is neither null nor a list or a declared class's instances | `<collection> is not a collection` |
| A `those` plural description over a value that is neither null nor a list or a declared class's instances, in any of its groups | `<collection> is not a collection` |
| A `first` or `last` description over a value that is neither null nor a list or a declared class's instances | `<collection> is not a collection` |
| A `count` description over a value that is neither null nor a list or a declared class's instances | `<collection> is not a collection` |
| An `in`, `not in` or `!in` membership test over a value that is neither null nor a list, a string or a declared class's instances | `<collection> is not a collection` |
| A `depth` stage limit that is neither `null`, undefined nor a non-negative integer number | `<limit> is not a non-negative integer` |
| A two-name `for key, value of source` loop over a value that is not an object | `<source> is not an object` |
| A spread entry `...source` or `**source` whose source is neither an object nor `null` or undefined | `<source> is not an object` |
| A `Name.from(source)` call on a declared class whose first argument is not an object, including a missing argument, `null`, undefined, a list, a string or a class | `from expects an object` |
| A `Name.from(source)` entry whose key no named argument can spell, such as `"first name"`, `"a.b"` or `"if"` | `Cannot use '<key>' as a property` |
| A `Name.findOrCreate(match, defaults)` call on a declared class whose `match` is not an object, including a missing argument, `null`, undefined, a list, a string or a class, or whose `defaults` is neither omitted, `null`, undefined nor an object | `findOrCreate expects an object` |
| A `Name.findOrCreate(match, defaults)` entry of `match` or `defaults` whose key no named argument can spell, such as `"first name"`, `"a.b"` or `"if"` | `Cannot use '<key>' as a property` |
| Assigning, adding or deleting a property of an enum's object, through any name that holds it | `Enums are read-only` |
| Assigning a `suppose` block whose last statement is not an expression | `suppose has no value` |
| Evaluating a `diff` stage while no `suppose` block is running | `Cannot use 'diff' outside suppose` |
| `:=` on a class-level property outside a class-level rule | `Cannot use ':=' on a class-level property` |
| A `solve` statement with a class-level target outside a class-level rule | `Cannot use ':=' on a class-level property` |
| A `solve` domain that is neither null nor a list or a declared class's instances | `<domain> is not a collection` |
| A `solve` statement whose goal no candidate meets, an empty or null domain included | `solve found no value for <target>`, or `solve found no values for <target>, <target>` for several targets |
| A `solve` statement whose first 100,000 trials do not meet the goal while combinations remain | the same message followed by ` in 100000 trials` |
| A `maximize` or `minimize` statement with a class-level target outside a class-level rule | `Cannot use ':=' on a class-level property` |
| A `maximize` or `minimize` domain that is neither null nor a list or a declared class's instances | `<domain> is not a collection` |
| A `maximize` or `minimize` statement with a value that is `null`, undefined, NaN, an object or another value that `maxBy` cannot order | `<value> is not comparable` |
| A `maximize` or `minimize` statement that is left without a candidate, an empty or null domain included | `maximize found no value for <target>`, or `maximize found no values for <target>, <target>` for several targets, with the statement's own word |
| A `maximize` or `minimize` statement with more than 100,000 combinations | `maximize tries at most 100000 combinations`, with the statement's own word |
| A `theorem` statement whose proposition is `false` | `theorem <name> is false`, and for a universal chain `theorem <name> is false for <binder> = <value>, ...` with the members that refute it |
| A `theorem` statement whose proposition is not a boolean, `null` and undefined included | `theorem <name> is not a proposition` |
| A `ways` query whose goal is a reasoning pipeline or `model`, or whose value another stage takes | `Cannot explain <source>`, for example `Cannot explain x\|>why` |
| A `ways` query with more than 1,000 ways | `ways lists at most 1000 ways` |
| A `ways` query that needs more than 10,000,000 combinations | `ways tries at most 10000000 combinations` |
| A fifth `ways` query inside four others | `ways asks at most 4 queries inside each other` |
| An `example` statement whose proposition is `false` | `example is false`, and for a universal chain `example is false for <binder> = <value>, ...` with the members that refute it |
| An `example` statement whose proposition is not a boolean, `null` and undefined included | `example is not a proposition` |
| A second assignment of one variable, or of one property of one object, in a `together` suite, also of the same value | `Cannot assign '<fact>' twice inside together` |
| An expression in a `together` suite that changes anything while the suite computes its values, such as a call that assigns a fact, a `push` or a new instance | `Cannot change '<name>' while together computes its values` |
| `$Type.property = value`, `Type.property = value` or an `if` that mentions `$Type` in a `together` suite outside a class-level rule | `Cannot declare a class-level rule inside together` |
| A `:=` declaration whose value nests lists 192 levels or more, or such a value that a `together` suite assigns where `=` files a declaration | `Maximum expression depth exceeded` |
| Explaining something that is not a reference, such as the power in `why x ** 2` | `Cannot explain <expression>`, for example `Cannot explain x**2` |
| Repeated string output is too large to represent or allocate | `Repeated string is too large` |
| A list or population `repeat` whose result is too large to represent or allocate, such as a count of `1 / 0` on a receiver with items | `Repeated list is too large` |
| Padded string output of `padStart` or `padEnd` is too large to represent or allocate | `Padded string is too large` |
| Padded string output of the aliases `rjust`, `ljust`, `PadLeft` or `PadRight` is too large to represent or allocate | `Padded string is too large` |
| A `while` loop whose condition still holds after 100,000 iterations of one run | `Loop did not terminate` |
| A repeat-until loop whose condition is still falsy after 100,000 iterations of one run | `Loop did not terminate` |
| A `repeat` loop whose count converts to more than 100,000, `Infinity` included, raised before the first iteration | `Repeat count is too large` |
| A range bound `start..<end` or `start..=end` that is defined but not an integer number from `-9007199254740991` to `9007199254740991`, including `null`, a string, a boolean, a list, NaN, an infinity or a fraction | `Range bounds must be integers` |
| A range of more than 100,000 integers, raised before any item is built | `Range is too large` |
| A circular list or object in an f-string or a quoted string template, such as an instance that holds itself | `Converting circular structure to JSON` |
| A list or object in an f-string or a quoted string template nested inside 192 other lists and objects | `Maximum expression depth exceeded` |
| A repeated constructor binding, including positional plus named | `Duplicate constructor argument '<name>' for <class>` |
| A positional constructor argument following a label | `Positional constructor argument after named arguments for <class>` |
| A label targeting a rest formal | `Rest parameter '<name>' cannot be a named constructor argument for <class>` |
| A bare `throw` that runs while no catch clause runs, such as an `if` that a clause filed and that runs again after the clause | `No caught error to rethrow` |

### SyntaxError

| Condition | Message |
| --- | --- |
| Declaring a class-level rule in a non-class block | `Cannot define class declaration in non-class block` |
| A character that begins no token | `Unexpected character '<character>'` |
| A token other than the one required | `Expected <what> but found <what>` |
| A formal after a rest formal | `Rest parameter must be last` |
| A default on a rest formal | `Rest parameter cannot have a default` |
| A rest name duplicating a fixed formal | `Rest parameter '<name>' duplicates a fixed parameter` |
| An unsupported compound target | `Invalid compound assignment target` |
| An unsupported `:=` target, including an assignment such as `y = x := 1` | `Invalid value assignment target` |
| `**` or `**=` where an operand is required | `Unexpected '**'`, `Unexpected '**='` |
| Deleting something that is not a variable, property or instance, such as the power in `delete p.v ** 2` | `Cannot delete <expression>`, for example `Cannot delete p.v**2` |
| A block or template that is never closed | `Unterminated block`, `Unterminated template expression` |
| An f-string `{` whose interpolation is never closed | `Unterminated f-string expression` |
| A single `}` in an f-string | `Single '}' is not allowed in an f-string` |
| A token after the expression of an f-string interpolation, such as the `:` of `{x:.2f}` | `Unexpected <what> in f-string expression` |
| A token after the expression of a quoted string's `${...}`, such as the `b` of `"${a b}"` | `Unexpected <what> in template expression` |
| Nesting or a chain past the runtime's limit | `Expressions are nested too deeply`, `Expression has too many operands` |
| A postfix chain, a compound path or a property selector beyond its limit, or a generator argument with more than 128 `for` clauses | `Expression has too many parts` |
| A destructuring with more than 128 targets | `Destructuring has too many targets` |
| An enum member named twice in one declaration, at the second | `Enum '<name>' already has member '<member>'` |
| A one-line enum with a single member | `Enum '<name>' needs at least two members on one line` |
| An enum member value that is not a scalar literal | `Expected a scalar literal enum member value` |
| An enum member value that is a number but not finite | `Enum member value must be a finite number` |
| A constructor-header star at a parameter position | `Expected a parameter but found '*'` |
| A `this.` or `self.` prefix outside a constructor parameter list, or not followed by one name and then `,`, `)`, `:` or `=` | `Expected a parameter but found keyword 'this'` |
| An `extends` clause whose parent is missing or not a name | `Expected a parent class name but found <what>` |
| A second parent after `class Name extends Parent:` | `Class '<Name>' already extends '<Parent>'` |
| A list comprehension or a generator argument whose name is not followed by `in` or `of` | `Expected 'in' or 'of' but found <what>` |
| A `repeat:` body that no `until` line follows at the indentation of `repeat` | `Expected 'until' after 'repeat'` |
| A statement that a `together` suite cannot hold, such as `return`, `while`, `try` or a function declaration, at that statement | `Cannot use <statement> inside together`, for example `Cannot use 'return' inside together` |
| `when CONDITION: SUITE` in a suite, a block, a function, a class body or another event rule, at `when` | `An event rule can stand only at the top level` |
| `return` in the suite of an event rule | `Cannot use 'return' inside an event rule` |
| `every Type` in the condition or the suite of an event rule, at `every` | `Use all instead of every inside when` |

### Where an error happened

- Every error records a line and column: a syntax error at the token the parser
  stopped at, a runtime error at the start of the top-level statement that was
  running.
- The position is part of how an error is reported, not part of what it is. What a
  `catch` binds is `<Kind>: <message>` with no position, so a program can compare
  against it wherever the statement is written.

```
ReferenceError: e is not defined (line 3, column 1)
```

Full detail: [NUC 9](nuc-0009.md).

---

## 14. Syntax Summary

The W3C EBNF syntax reference is in [nucleoid.ebnf](nucleoid.ebnf). Its
comments record the runtime-specific token-source and contextual parsing
requirements; the Rust parser remains the implementation of those requirements.

```
name = expression                      variable assignment
name = expression, expression, ...     one new list: name = [expression, ...] (NUC 230)
name := expression                     value assignment: once, no dependency (NUC 66)
name.property := expression            value assignment to a property (NUC 66)
name ??:= expression                   one-shot value assignment only for Null/Undefined (NUC 144)
name.property ??:= expression          nullish value assignment to a property (NUC 144)
name &&:= expression                   one-shot value assignment only for truthy values (NUC 151)
name.property &&:= expression          truthy value assignment to a property (NUC 151)
solve name in domain: goal             the first candidate for which goal holds, assigned once (NUC 249)
solve a in xs, b in ys: goal           the first combination, the first target varying slowest (NUC 249)
maximize name in domain: value         the candidate with the largest value, assigned once (NUC 252)
minimize a in xs, b in ys: value       the combination with the smallest value, the first of equal ones (NUC 252)
theorem name: proposition              decided where it stands; false raises a TypeError (NUC 287)
example: proposition                   an unnamed theorem, decided where it stands (NUC 290)
together:                              an indented suite whose assignments happen at once (NUC 256)
    name = expression
    name.property += expression
name is expression                     is assignment: name = expression (NUC 93)
name.property is word                  a bare word reads its name, else its text "word" (NUC 93)
name is A if c else B                  bare-word branches are words too (NUC 94)
name is [A, {k: B}, X(n=C)]            bare-word items, values and labels are words too (NUC 95)
name is @a + 2                         @name reads the variable a, never the word "a" (NUC 96)
name += expression                     compound assignment; also -=, *=, **=, /=, %=
name .= method(...).property           member compound assignment: name = name.method(...).property (NUC 240)
{a, b} = expression                    one declaration per field: a = expression.a (NUC 67)
{key: name} = expression               renamed field: name = expression.key (NUC 67)
a, b = expression                      one declaration per position: a = expression[0] (NUC 67)
enum Name: A, B, C = 1                 read-only object; a bare member holds its own name (NUC 90)
enum Name:                             the same enum, one member per indented line (NUC 90)
    A
    B = "b"
name = a; name = b                     several statements on one line
name: type                             declaration without value -- rejected
name.property = expression             property assignment
name.property = .other + 1             .other reads name.other in a property value (NUC 102)
$Type.property = expression            class-level rule
$Type.property = .a * .b               $Type.property = $Type.a * $Type.b (NUC 102)
if $Type.flag:                         a dot-led assignment in a class-level conditional's suite
    .property = .a * 2                 is $Type.property = $Type.a * 2 (NUC 188)
every Type.property = expression       the same class-level rule; every Type is $Type outside if (NUC 98)
$Type is word                          predicate sentence: $Type.word = true (NUC 98)
every Type is word                     the same predicate sentence, outside if (NUC 98)
all Type.property = expression         the same class-level rule; all Type and any Type are $Type (NUC 104)
if any Type.property > value:          the class-level conditional of $Type, per instance (NUC 104)
if every Type.property > value:        every Type inside if -- rejected; use any and all (NUC 98)
all Type is word                       the same predicate sentence; also any Type is word (NUC 104)
delete name                            remove a variable, property, or instance

class Name                             empty type declaration
class Name(param: type)                 empty type with parameters; no implicit properties

class Name(param: type):               type with a constructor
    this.param = param

class Name(this.param: type)           the same constructor, assigned by the prefix (NUC 87)
class Name(self.a, b = 1, ...this.c)   either receiver; defaults and a final rest kept
class Name:
    def init(this.param):              the same prefix in an init of the class body
class Name:
    def __init__(self, param):         Python's constructor: exactly def init(param): (NUC 107)
    def method(self, a) => a           a leading self or this receiver: exactly def method(a) => a
class Name(this.w, this.h):
    def area() => .w * .h              .w reads this.w in the code of a class body (NUC 113)

instance = Name(param=expression)      label binding without caller assignment
instance = Name((param=expression))    explicit positional assignment argument
instance = Name(first, second=value)   positional arguments followed by labels
instance = Name(param=a, extra=b)      a label naming no parameter becomes the property extra (NUC 136)
instance = Name(param=a extra=b)       a named argument needs no comma after a named argument (NUC 175)
rows = Name(a=1; a=2)                  one call per argument row, the list of the calls (NUC 229)

class Name:                            type with a typed attribute
    attribute: type

    def init(param: type):
        this.attribute = param

class Sub: Super                       subtype
    def init(a, b):
        super(a)
        this.b = b
class Sub extends Super:               same subtype, extends spelling (NUC 78)
    statement
class Sub(param) extends Super         bodyless subtype, as class Sub(param): Super with pass (NUC 78)

super                                  zero-argument super() expression
super(arguments)                       explicit parent-constructor arguments

if condition:                          conditional
    statement
if condition                           same conditional, genuine indentation only (NUC 49)
    statement
else if condition:
    statement
else if condition                      optional colon at genuine indentation
    statement
else condition:                        optional direct alternative, indented only (NUC 43)
    statement
else condition                         same direct alternative without its colon
    statement
elif condition:                        equivalent existing Else alias, indented only
    statement
elif condition                         same direct alternative without its colon
    statement
else:
    statement
elif:                                  existing unconditional Else alias
    statement
else                                   existing colon-free final indented suite
    statement
elif                                   same unconditional alias without a colon
    statement
if condition then statement            then for the colon, before every body (NUC 274)
else if condition then statement       same alternative, also elif condition then (NUC 274)
else statement                         no colon after a branch that then opens (NUC 274)

when condition: statement              event rule: the suite once each time the condition turns true (NUC 289)
when $Type.flag: statement             the same event rule for each instance on its own (NUC 289)

condition ? consequent : alternate     conditional expression (NUC 59)
consequent if condition else alternate same expression, Python spelling
if condition then value else value     same expression, chained by else if and elif (NUC 274)
[a, b if condition, c]                 b is an item only while condition holds (NUC 222)
{a: x, b: y if condition}              b is an entry only while condition holds (NUC 222)
left ?? right                          left unless it is null, else right (NUC 60)
x > 0 and < 10                         x > 0 and x < 10: the left operand of the comparison written last (NUC 241)
True  False                            true and false where nothing binds the name (NUC 234)
def f(on = True)  enum E: A = False    literal defaults and enum values take them too
if flag is True:                       a word: compares with the text "True"; write true or ==
nil                                    null where nothing binds the name (NUC 237)
def f(a = nil)  class P(b = nil)       literal defaults and enum values take it too
if value is nil:                       a word: compares with the text "nil"; write null or ==
if value is "EXACT":                   value == "EXACT" in a condition or other enclosed position (NUC 86)
if value is EXACT:                     a bare word reads its variable, else its own text "EXACT" (NUC 86)
flag = (value is not EXACT)            != with the same word rule; bare at statement level is a name (NUC 86)
value.equals(other)                    Java, Kotlin and Scala spelling: exactly value === other, on numbers, strings, booleans and lists, with one argument (NUC 261)
value.Equals(other)                    C# spelling: exactly value === other, on the same receivers, with one argument (NUC 261)
left ~= right                          Lua spelling: exactly left != right, wherever != stands; text keeps its ~= (NUC 278)
base ** exponent                       exactly Math.pow(base, exponent), right-associative (NUC 64)
-x ** 2                                prefix operators apply to the whole power: -(x ** 2) (NUC 64)
name **= exponent                      name = name ** (exponent) (NUC 64)
item in collection                     list, class or string membership at the level of < (NUC 97)
item not in collection                 its negation; not item in xs is (not item) in xs (NUC 97)
item !in collection                    Kotlin spelling: exactly item not in collection, ! and in adjacent (NUC 135)
x in xs or in ys                       x in xs or x in ys; also not in, !in and after any comparison (NUC 255)
start..<end                            the list of integers from start up to, not including, end (NUC 148)
start..=end                            the list of integers from start through end; between comparisons and + (NUC 148)
[a, b; c, d]                           the list of rows [[a, b], [c, d]]; a final ; closes the last row (NUC 199)
f"text {expression}"                   f-string; {{ and }} are braces and $ is text (NUC 177)
"text ${expression} $name"             quoted strings interpolate; \$ is a dollar sign (NUC 177)
"text {{expression}}"                  mustache interpolation; other braces stay text (NUC 187)

for name of source:                    class/object-list/scalar-string iteration
for name in source:                    equivalent explicit iteration
for key, value of source:              object entries in insertion order (NUC 72)
for key, value in source:              equivalent two-name iteration (NUC 72)
for name in source if condition:       body only for the items the condition holds for (NUC 174)
for key, value of source if condition: the same guard on an entry loop; exactly the nested if (NUC 174)
for source:                            indented iteration with local it
    statement
while condition:                       repeat while the condition holds (NUC 63)
    statement
while condition: statement             same loop with a same-line body
repeat count:                          run the body count times; count is read once (NUC 115)
    statement
repeat count: statement                same loop with a same-line body
repeat:                                run the body, then again until the condition holds (NUC 126)
    statement
until condition
repeat: statement                      same loop with a same-line body
until condition
repeat count as name:                  counted loop; name is 0 to count - 1 before each pass (NUC 195)
    statement
repeat count as name: statement        same loop with a same-line body

value => expression                    anonymous arrow; also (a, b) => expression
value => { statement }                 anonymous arrow with a statement body
value -> expression                    optional spelling wherever => is accepted (NUC 57)
[a, b] => a - b                        list pattern: a = argument[0], b = argument[1] (NUC 182)
lambda a, b: expression                optional lambda, exactly (a, b) => (expression) (NUC 57)
f(.a.b)                                property selector argument, exactly f(v => v.a.b) (NUC 79)
f(.[0])  f(.[1:][0])                   subscript selector argument, exactly f(v => v[0]) (NUC 286)
f(> 4)  f(* 2 + 1)                     operator section argument, exactly f(v => v > 4) (NUC 109)
[expr for name in source]              list comprehension, exactly source.map(name => expr) (NUC 92)
[expr for name of source if cond]      source.filter(name => cond).map(name => expr) (NUC 92)
sum(expr for name in source if cond)   generator argument; also any, all, min, max and text.join (NUC 294)
def name(params) => expression         single-return function
def name(head = 1, ...tail) => expression final positional rest list (NUC 74)
def name([a, b], c) => expression      list pattern beside other parameters (NUC 182)
def name(params) =>                    optional indented single expression (NUC 32)
    expression
def name left, right => expression    untyped multiple-parameter named arrow
def name left right => expression     optional comma-free untyped named arrow (NUC 37)
def name left right:                  optional comma-free untyped block (NUC 40)
def name left: int, right => expression typed/mixed multiple-parameter arrow (NUC 29)
def name amount => expression         one untyped parameter (NUC 18)
def name amount: type => expression   one typed parameter (NUC 20)
def name(params):                      block function
    statement
def name left, right:                  untyped multiple parameters, indented only (NUC 28)
    statement
def name left: int, right:             typed/mixed multiple parameters, indented only (NUC 30)
    statement
def name amount:                       one untyped parameter, indented only (NUC 19)
    statement
def name amount: type:                 one typed parameter, indented only (NUC 24)
    statement
function name(params) { statement }    the same block function, braced spelling (NUC 89)

{ statement; statement }               block
record = { amount, label }             object shorthand (candidate NUC 17)
record = {amount: amount unit: "C"}    optional explicit-property comma (NUC 44)
record = {...base, qty: 1}             copy base's entries in order; later entries win (NUC 81)
record = {**base, "qty": 1}            the same spread, as Python and Ruby write it (NUC 196)
record = person.{name, age}            pick properties: {name: person.name, age: person.age} (NUC 201)

throw value                            raise a value
a ?? throw value                       raise as an operand after ??, || and or, in conditional branches and expression bodies (NUC 200)
try:                                   run the body; a failure rolls it back
    statement
catch name:                            then runs this suite with the error bound
    statement
    throw                              in that suite, re-raises the caught error unchanged (NUC 270)
except Exception as name:              Python's spelling of catch name: (NUC 122)
    statement
except:                                Python's spelling of catch:, binding error (NUC 122)
    statement
finally:                               runs however the statement ends (NUC 119)
    statement
defer:                                 registers an indented suite for this block's exit (NUC 147)
    statement
return expression                      yield from a block or function
return expression, expression, ...     yield one new list of the values (NUC 210)
assert(actual, expected)                existing equality-check helper
assert: actual, expected                optional statement spelling (Accepted NUC 45)

name.value                             read without depending
name.prop+                             every value prop reaches, nearest first, each once (NUC 179)
name.prop*                             name's value first, then every value prop reaches (NUC 179)
name.(p, q)+                           every value p or q reaches, nearest first, each once (NUC 226)
name.(p, q)*                           name's value first, then every value p or q reaches (NUC 226)
items.flatMap(callback)                 ordered one-level projection (Accepted NUC 41)
items.flat()  items.flat(depth)        exactly items.flatMap(v => v), depth times; flat(0) copies (NUC 103)
Math.remap(start, end, targetStart, targetEnd, value) unclamped static remapping (Accepted NUC 39)
Math.toRadians(value)                   static division-first degree conversion (NUC 50 candidate)
Math.exp2(value)                        static powf-based base-two power (Accepted NUC 56)
Math.exp10(value)                       static powf-based base-ten power (Accepted NUC 161)
Math.cot(value)                         static reciprocal of tangent in radians (NUC 100 candidate)
Math.sec(value)                         static reciprocal of cosine in radians (NUC 138)
Math.csc(value)                         static reciprocal of sine in radians (NUC 141)
Math.copySign(value, sign)               static magnitude with the converted non-NaN sign bit (NUC 142)
Math.square(value)                       static intrinsic first-value multiplication by itself (NUC 143)
Math.cube(value)                         ordered square-then-multiply of the intrinsic first value (NUC 146 candidate)
Math.hypot(value, ...)                   static square root of the sum of the squares, without overflow (NUC 159)
Math.gcd(value, ...)                     static greatest common divisor of integers, always exact; NaN outside the integers (NUC 233)
Math.lcm(value, ...)                     static least common multiple of integers, exact below 2^53; NaN outside the integers (NUC 233)
Math.sinh(value)                         static hyperbolic sine (NUC 236)
Math.cosh(value)                         static hyperbolic cosine (NUC 236)
Math.tanh(value)                         static hyperbolic tangent (NUC 236)
Math.asinh(value)                        static inverse hyperbolic sine (NUC 236)
Math.acosh(value)                        static inverse hyperbolic cosine; NaN below 1 (NUC 236)
Math.atanh(value)                        static inverse hyperbolic tangent; NaN outside -1 to 1 (NUC 236)
Math.floorMod(dividend, divisor)         static floored modulo with the sign of the divisor; NaN for a zero divisor (NUC 246)
Math.log1p(value)                        static natural logarithm of one plus the value (NUC 262)
Math.expm1(value)                        static exponential of the value minus one (NUC 262)
Object.keys(object)                      live names of an object's entries, as texts (NUC 268)
Object.values(object)                    live values of an object's entries (NUC 268)
Object.entries(object)                   live [name, value] list for each entry of an object (NUC 268)
Name[0]  Name["id"]  Name.find(...)    address an instance
value[start:end]  value[-n:]           slice, negative counts from the end
Name[start:end]  Name[:]  Name[-n:]    instance list range (NUC 61)
value[start:stop:step]  value[::-1]    stepped slice; a negative step walks backward (NUC 125)
value[r, c]  value[:, c]               an index or a slice for each axis, applied from the outside in (NUC 180)
Name.list()  Name.all()                every instance, in population order (NUC 61)
Name.remove(instance)                  delete every property of an instance, then the instance (NUC 162)
Name.clear()                           remove every instance of the population, each as Name.remove does (NUC 167)
Name.removeWhere(predicate)            remove every instance the predicate holds for, each as Name.remove does (NUC 172)
Name.from(source)                      create an instance from an object's entries, as Name(key=value, ...) does (NUC 218)
Name.findOrCreate(match, defaults)     the first instance whose properties equal match's entries, or a new one with defaults (NUC 227)
items.at(-1)  items.findLast(callback) read or search from the end (NUC 61)
items.sum()  Name.sum(selector)        live numeric total (NUC 68)
items.max()  Name.min(selector)        live numeric extreme (NUC 69)
items.distinct()  Name.distinct(selector) live values without repeats (NUC 71)
items.count(predicate)  Name.count(predicate) live predicate count (NUC 73)
items.mode()  Name.mode(selector)      live most frequent item (NUC 75)
items.maxBy(key)  Name.minBy(key)     live first item with the largest or smallest key (NUC 77)
items.average()  Name.average(selector) live mean: exactly items.sum() / items.length (NUC 80)
items.median()  Name.median(selector)  live middle value; even counts take (lower + upper) / 2 (NUC 84)
items.sortBy(key)  Name.sortBy(key)   live new list in ascending key order; ties keep receiver order (NUC 105)
items.partition(test)  Name.partition(test) live [kept, rest]: what filter(test) keeps, then the others (NUC 108)
items.clusters(f)      Name.clusters(f)     live groups: items that f(a, b) links, through others too, or with equal keys f(a) (NUC 291)
items.product()  Name.product(selector) live product from 1: exactly items.reduce((t, x) => t * x, 1) (NUC 114)
items.variance()  Name.stdev(selector) live population variance from the mean, and its square root (NUC 123)
items.quantile(q)  Name.quantile(q, f) live q quantile, linear between the two closest ranks of the sorted values (NUC 124)
items.zip(other)  Name.zip(Other, f)  live [a, b] pairs by position, or f(a, b), up to the shorter sequence (NUC 129)
items.chunk(size)  Name.chunk(size)    live consecutive sublists of size items; the last may be shorter (NUC 184)
items.transpose()                      live columns of a list of equal-length rows (NUC 190)
items.windows(size)                    live windows of size consecutive items (NUC 192)
items.repeat(n)  Name.repeat(n)        live items n times over, in receiver order (NUC 197)
items.cumsum()  Name.cumsum(selector)  live running totals; the last is the sum (NUC 208)
items.takeWhile(p)  Name.dropWhile(p)  live leading run p accepts, and the rest from the first item it rejects (NUC 209)
items.rotateLeft(k)  Name.rotateRight(k)  live items turned k places towards the front, or the back (NUC 211)
text.lastIndexOf(needle)               rightmost literal start in Unicode scalar positions, or -1 (NUC 272)
text.countMatches(needle)              live number of literal matches from left to right, without overlap (NUC 275)
text.startswith(p)  text.endswith(s)  Python spellings: exactly text.startsWith(p), text.endsWith(s) (NUC 110)
text.starts_with(p)  text.ends_with(s) Rust names: the same string boundary queries (NUC 132)
text.hasPrefix(p)  text.hasSuffix(s)   Swift names: the same string boundary queries (NUC 186)
", ".join(items)  ", ".join(Name)      Python spelling: exactly items.join(", "), Name.join(", ") (NUC 110)
text.padStart(n, fill)  text.padEnd(n)  live text padded before or after to n characters; fill defaults to " " (NUC 111)
text.rjust(n, fill)  text.ljust(n)     Python and Ruby spellings: exactly text.padStart(n, fill), text.padEnd(n) (NUC 157)
text.PadLeft(n, fill)  text.PadRight(n) C# spellings: exactly text.padStart(n, fill), text.padEnd(n) (NUC 157)
text.trimStart()  text.trimEnd()       live text without the whitespace at its start, or at its end (NUC 253)
items.size()  items.len()  text.length() exactly items.length and text.length; Name.size() counts instances (NUC 116)
items.isEmpty()  items.is_empty()      exactly items.length == 0, on lists, populations and strings (NUC 116)
items.isNotEmpty()                     exactly items.length > 0, on lists, populations and strings (NUC 116)
items.first()  items.last()            exactly items.at(0) and items.at(-1); Name.last() is the latest instance (NUC 117)
items.first(test)  items.last(test)    exactly items.find(test) and items.findLast(test), on lists and populations (NUC 117)
text.uppercase()  text.lowercase()     Kotlin spellings: exactly text.toUpperCase(), text.toLowerCase() (NUC 118)
text.to_uppercase()  text.to_lowercase() Rust spellings: exactly text.toUpperCase(), text.toLowerCase() (NUC 118)
text.uppercased()  text.lowercased()   Swift spellings: exactly text.toUpperCase(), text.toLowerCase() (NUC 118)
items.reversed()  items.toReversed()   exactly items.reverse(), a new list; Name.reversed() lists the latest instance first (NUC 131)
text.reversed()  text.reverse()        exactly text[::-1], the characters in reverse order (NUC 131)
items.sumOf(f)  Name.maxOf(f)  minOf   Kotlin spellings: exactly items.sum(f), Name.max(f), min (NUC 183)
items.allSatisfy(f)  Name.allSatisfy(f) Swift spelling: exactly items.every(f), Name.every(f); true when empty (NUC 186)
items.copy()  items.toList()           Python and Kotlin spellings: exactly items.slice(), a new list of the same items (NUC 193)
items.to_vec()  Name.clone()           Rust spellings: exactly items.slice(), Name.slice(); arguments are ignored (NUC 193)
items.Where(f)  items.Select(f)        C# LINQ spellings: exactly items.filter(f), items.map(f); SelectMany is flatMap (NUC 212)
items.Any()  items.Count(f)            C# LINQ spellings: Any() is isNotEmpty(), Any(f) is some(f); Count() is size(), Count(f) is count(f) (NUC 212)
Name.All(f)  Name.Sum(f)  First        C# LINQ spellings: every, sum, first; also Min, Max, Average, Last, Distinct, Contains (NUC 212)
items.Find(f)  items.FindLast(f)       C# List spellings: exactly items.find(f), items.findLast(f); also FindIndex, FindLastIndex (NUC 213)
items.FindAll(f)  Name.ConvertAll(f)   C# List spellings: exactly items.filter(f), Name.map(f) (NUC 213)
items.Exists(f)  Name.TrueForAll(f)    C# List spellings: exactly items.some(f), Name.every(f); TrueForAll is true when empty (NUC 213)
items.IndexOf(v)  items.LastIndexOf(v) C# List spellings: exactly items.indexOf(v), items.lastIndexOf(v), with one argument only (NUC 213)
items.indexOfFirst(f)  indexOfLast(f)  Kotlin spellings: exactly items.findIndex(f), items.findLastIndex(f) (NUC 214)
items.joinToString(sep)                Kotlin spelling: exactly items.join(sep), with one argument only (NUC 214)
items.subList(from, to)                Kotlin and Java spelling: exactly items.slice(from, to), with two arguments only (NUC 214)
value.toString()  value.ToString()     JavaScript, Java, Kotlin and C# spellings: exactly String(value), on numbers, strings, booleans and lists, without an argument (NUC 219)
value.to_string()                      Rust spelling: exactly String(value), on the same receivers, without an argument (NUC 219)
items.flat_map(f)  items.uniq()        Ruby spellings: exactly items.flatMap(f), items.distinct(); uniq(f) is distinct(f) (NUC 220)
items.max_by(f)  Name.min_by(f)        Ruby spellings: exactly items.maxBy(f), Name.minBy(f); sort_by(f) is sortBy(f) (NUC 220)
items.find_index(f)  items.detect(f)   Ruby spellings: exactly items.findIndex(f), items.find(f); -1 or null without a match (NUC 220)
text.chars()  text.toCharArray()       Rust, Ruby, Java and Kotlin spellings: exactly text.split(""), one string per character (NUC 225)
text.ToCharArray()                     C# spelling: exactly text.split(""); a call with an argument keeps its error (NUC 225)
items.mean()  Name.mean(f)             NumPy and pandas spellings: exactly items.average(), Name.average(f) (NUC 239)
items.prod(f)  items.unique()          NumPy and pandas spellings: exactly items.product(f), items.distinct(); unique(f) is distinct(f) (NUC 239)
value.coerceIn(lower, upper)           Kotlin spelling on numbers: exactly Math.clamp(value, lower, upper), with two arguments only (NUC 266)
value.coerceAtLeast(lower)             Kotlin spelling on numbers: exactly Math.max(value, lower), with one argument only (NUC 266)
value.coerceAtMost(upper)              Kotlin spelling on numbers: exactly Math.min(value, upper), with one argument only (NUC 266)
number.toFixed(digits)                 the number as a text with exactly digits decimals, 0 to 100, rounded; toFixed() writes none (NUC 285)
mode of items  sum of Name.map(f)      noun query: exactly items.mode(), Name.map(f).sum() (NUC 75)
sum of items ** 2                      a noun query applies to the whole power: sum of (items ** 2) (NUC 75)

why reference                         derive a live explanation
affects reference                     inspect live downstream impact
reference |> why |> affects           compose reasoning stages
model |> why                          inspect the current model
reference |> why |> stated            select stated supporting facts (NUC 48 candidate)
reference |> why |> derived           select derived explanation steps (NUC 48 candidate)
stated reference                      filter one reference without traversing (NUC 48 candidate)
derived reference                     filter one reference without traversing (NUC 48 candidate)
model |> stated                       filter the current model by stated state (NUC 48 candidate)
model |> derived                      filter the current model by derived state (NUC 48 candidate)
reference |> why |> depth(1)          the reference and what it reads directly (NUC 82)
reference |> affects |> depth(1)      what reads the reference directly (NUC 82)
selection |> depth(limit)             steps within limit steps of where the last walk began (NUC 82)
reference |> why |> path(target)      how target reaches the reference (NUC 88)
reference |> affects |> path(target)  what the reference moves on its way to target (NUC 88)
selection |> path(target)             steps on a dependency path to target (NUC 88)
why a |> intersect(why b)             the causes a and b share (NUC 106)
why a |> except(why b)                what a rests on and b does not (NUC 106)
affects a |> intersect(affects b)     what a and b both move (NUC 106)
selection |> intersect(other)         steps whose node other also selects (NUC 106)
selection |> except(other)            steps whose node other does not select (NUC 106)
why a |> union(why b)                 what a or b rests on, each node once (NUC 120)
affects a |> union(affects b)         what a change of a or of b reaches (NUC 120)
selection |> union(other)             the steps, then other's steps whose node they lack (NUC 120)
selection |> union(other) |> stated   the stated steps of either selection (NUC 120)
why a |> xor(why b)                   what one of a and b rests on and the other does not (NUC 139)
affects a |> xor(affects b)           what a change of exactly one of a and b reaches (NUC 139)
selection |> xor(other)               steps whose node other lacks, then other's steps whose node they lack (NUC 139)
selection |> xor(other) |> stated     the stated steps that tell two selections apart (NUC 139)
reference |> affects |> origins       where a change of the reference enters the model (NUC 128)
reference |> affects |> outcomes      where a change of the reference ends (NUC 128)
model |> origins                      the model's sources, which rest on no node (NUC 128)
model |> outcomes                     the model's results, which no node rests on (NUC 128)
selection |> origins                  steps that rest on no step of the selection (NUC 128)
selection |> outcomes                 steps that no step of the selection rests on (NUC 128)
selection |> isolated                 steps that are both ends of the original selection (NUC 170)
selection |> intermediates            steps at neither end of the original selection (NUC 260)
selection |> junctions                steps with at least two inputs in their from list (NUC 263)
selection |> frontier                 steps that read an input outside the selection (NUC 267)
selection |> nearest                  all steps tied at the smallest remaining distance (NUC 269)
selection |> farthest                 all steps tied at the largest remaining distance (NUC 269)
selection |> siblings                 steps sharing a direct input with another selected step (NUC 271)
goal |> ways                          the ways to make goal hold, each the list of its missing conditions (NUC 282)
reference |> why |> nodes             the node names of an explanation, in its order (NUC 112)
reference |> why |> stated |> nodes   the names of the facts an explanation rests on (NUC 112)
reference |> affects |> nodes         the names of what a change of the reference reaches (NUC 112)
model |> nodes                        the names of the current model's nodes (NUC 112)
selection |> nodes                    the list (selection).map(step => step.node); ends the pipeline (NUC 112)
reference |> why |> holds             the values of an explanation's steps, in its order (NUC 121)
reference |> why |> stated |> holds   the values of the facts an explanation rests on (NUC 121)
reference |> affects |> holds         the values of what a change of the reference reaches (NUC 121)
model |> holds                        the values of the current model's nodes (NUC 121)
selection |> holds                    the list (selection).map(step => step.holds); ends the pipeline (NUC 121)
reference |> why |> edges             the [input, node] edges of an explanation's steps, in its order (NUC 133)
reference |> affects |> edges         the edges that a change of the reference travels (NUC 133)
model |> edges                        the edges of the current model's nodes (NUC 133)
selection |> edges                    one [input, step.node] pair per name of each step's from; ends the pipeline (NUC 133)
reference |> why |> indegrees         each explanation step's recorded input count, in its order (NUC 145)
reference |> affects |> indegrees     counts every input of each reached step, selected or not (NUC 145)
model |> indegrees                    the recorded input counts of the current model's steps (NUC 145)
selection |> indegrees                the list (selection).map(step -> step.from.length); ends the pipeline (NUC 145)
reference |> why |> distances         each explanation step's distance from the reference, in its order (NUC 164)
reference |> affects |> distances     how many edges a change of the reference travels to each step (NUC 164)
model |> distances                    a 0 for every node of the current model (NUC 164)
selection |> distances                the distances that depth(limit) filters by; ends the pipeline (NUC 164)
reference |> why |> entries           each explanation step's [node, holds] pair, in its order (NUC 169)
reference |> affects |> entries       the names and values of what a change of the reference reaches (NUC 169)
model |> entries                      a [node, holds] pair for every node of the current model (NUC 169)
selection |> entries                  the pairs (selection).map(step => [step.node, step.holds]); ends the pipeline (NUC 169)
all name in collection: condition     true when the condition holds for every member (NUC 62)
every name in collection: condition   the same quantifier as all (NUC 98)
any name in collection: condition     true when the condition holds for some member (NUC 62)
exactly n name in collection: cond    true when cond holds for exactly n members (NUC 176)
at least n name in collection: cond   true when cond holds for n or more members (NUC 176)
at most n name in collection: cond    true when cond holds for n or fewer members (NUC 176)
exactly p% name in coll: cond         true when cond holds for exactly p percent of the members (NUC 217)
at least p% name in coll: cond        true when cond holds for p percent of the members or more (NUC 217)
at most p% name in coll: cond         true when cond holds for p percent of the members or fewer (NUC 217)
none name in collection: condition    true when the condition holds for no member (NUC 189)
one name in collection: condition     true when the condition holds for exactly one member (NUC 245)
the name in collection: condition     the one member that meets the condition, else null (NUC 198)
most name in collection: condition    true when the condition holds for more than half of the members (NUC 202)
all name in coll if guard: condition  the condition holds for every member that passes the guard (NUC 206)
any name in coll if guard: condition  some member passes the guard and meets the condition (NUC 206)
all x in xs, y in ys: condition       the condition holds for every pair of members (NUC 207)
any x in xs, y in ys: condition       some pair of members meets the condition (NUC 207)
all distinct name in coll: key        true when no two members give equal keys (NUC 204)
every distinct name in coll: key      the same quantifier as all distinct (NUC 204)
all equal name in coll: key           true when every member gives the same key (NUC 250)
every equal name in coll: key         the same quantifier as all equal (NUC 250)
all consecutive a, b in coll: cond    true when cond holds for every two consecutive members (NUC 251)
every consecutive a, b in coll: cond  the same quantifier as all consecutive (NUC 251)
any consecutive a, b in coll: cond    true when cond holds for some two consecutive members (NUC 251)
those name in collection: condition   a new list of the members that meet the condition (NUC 228)
those x in xs, y in ys: condition     one record {x, y} per pair of members that meets it (NUC 228)
first name in collection: condition   the first member that meets the condition, else null (NUC 232)
last name in collection: condition    the last member that meets the condition, else null (NUC 232)
count name in collection: condition   the number of members that meet the condition (NUC 235)
(all name in collection: condition)   parenthesize to combine with what follows (NUC 62)
suppose premise: suite                run premise and suite, then roll both back (NUC 65)
suppose: suite                        a hypothetical without a premise (NUC 65)
name = suppose premise: suite         keep the block's last expression value (NUC 65)
model |> diff                         what the running suppose block added or changed (NUC 83)
reference |> why |> diff              the changed steps of an explanation (NUC 83)
selection |> diff                     steps new or changed since the running block began (NUC 83)
```

---

## Reactive secant argument dependencies

```
angle = 0
gate = 1
ratio = Math.sec(angle, gate)
assert(ratio, 1)
angle = Math.PI
assert(ratio, -1)
gate = 2
assert(ratio, -1)
delete gate
assert(ratio, undefined)
gate = 3
assert(ratio, -1)
angle = 0
assert(ratio, 1)
ratio
```

- This is the complete `Nucleoid preserves secant argument dependencies`
  case in `tests/reference.md`, without its title and return comments; its
  explicit expected return is `1`. The specification's
  [secant contract](../nucleoid.spec.md#reactive-secant) is authoritative.
- Every argument evaluates once left to right, even after Undefined.
  Extras retain strict errors, effects, reads and dependencies without numeric
  conversion. Deleting the ignored `gate` defers the live call; restoring it
  recovers the result.
- Preserve native cosine followed by reciprocal rounding; no range
  normalization, pole shortcut or accuracy/performance claim is added.
  Literal-null coercion and live-null/parameter deferral stay distinct.
- Native method value reads remain Undefined/non-callable, ordinary `.sec`
  and `.Math` members and Math shadowing stay ordinary, and existing class
  subscriptions, captured values, frames and rollback are unchanged.

## Reactive cosecant argument dependencies

```
angle = Math.PI / 2
gate = 1
ratio = Math.csc(angle, gate)
assert(ratio, 1)
angle = -Math.PI / 2
assert(ratio, -1)
gate = 2
assert(ratio, -1)
delete gate
assert(ratio, undefined)
gate = 3
assert(ratio, -1)
angle = Math.PI / 2
assert(ratio, 1)
ratio
```

- This is the complete `Nucleoid preserves cosecant argument dependencies`
  case in `tests/reference.md`, without its title and return comments; its
  explicit expected return is `1`. The specification's
  [cosecant contract](../nucleoid.spec.md#reactive-cosecant) is authoritative.
- Every expression evaluates once left to right, including after Undefined.
  Ignored extras retain errors, effects, reads and subscriptions; deleting
  `gate` defers the call and restoring it recovers the result.
- Literal-null conversion and live-input/parameter-null deferral remain
  distinct. Sine rounding and reciprocal rounding remain separate, with no
  normalization, pole detection or accuracy/performance claim.
- Native `Math.csc` value reads remain Undefined/non-callable. Math
  shadowing, ordinary `.csc`/`.Math` members, class rules, captured values,
  frames, graph source and transactions use the unchanged machinery.

## Newline-separated list elements

- [NUC 149](nuc-0149.md) optionally replaces a list comma with a physical
  LF after the preceding complete ordinary item. Keep commas, trailing
  commas, mixed separators and empty lists. Call and parameter separators
  are unchanged.
- Every accepted whole-input parse takes priority, including its word,
  comprehension, receiver, receiver-parameter and operator-section readings,
  even when execution raises an error. Only after all those readings fail
  does the same sequence enable physical-newline list boundaries.
- The item parser reads the whole original expression first. Calls,
  subscripts, operators, conditionals, arrows, lambdas and comprehensions
  can continue across lines. An item error is not recovered or split.
  Keep an outer comma between rows when the next `[` would be a subscript.
  Contextual `is` and `is not` still continue the item through the existing
  comparison retry, including beside other newline-separated lists.
- The gap must follow the preceding token's actual end, not just its start.
  LFs in comments and CRLF qualify; a bare CR, spaces, tabs and same-line
  comments do not. Newlines inside multiline strings, templates or continued
  regex tokens are not separators after those tokens.
- Public tokens, start positions and suppressed bracket layout are unchanged.
  Private source-boundary metadata also applies in template interpolations.
  Canonical source remains comma-separated; item-word rules, reactive list
  values, scopes, class rules, propagation and transactions are unchanged.
- Exact `items = [1 2]` retains
  `SyntaxError("Expected ']' but found number 2")` at line 1, column 12.
  A newline before `(2)` does not turn `[1 (2)]` into two elements: its
  accepted call still raises `TypeError("1 is not a function")`.

```
seed = 2
rows = [
    [
        seed
        seed + 1
    ],
    [
        seed * 2
        seed * 3
    ]
]
assert(rows[0], [2, 3])
assert(rows[1], [4, 6])
assert(rows.length, 2)
seed = 4
assert(rows[0], [4, 5])
assert(rows[1], [8, 12])
assert(rows[1].length, 2)
1
```

- This is the complete `Nucleoid nests newline separated lists` reference
  case without its title and return comments; its explicit expected return
  is `1`. The specification's
  [newline separator contract](../nucleoid.spec.md#newline-separated-list-elements)
  is normative.

## Rust runtime cloning

- [NUC 166](nuc-0166.md) adds the Rust library's standard `Runtime: Clone`
  capability. A populated runtime can be copied with `runtime.clone()` and
  each copy can independently continue executing its existing model.
- The copy retains live dependencies, graph structure, histories, classes,
  functions, objects, transaction/propagation bookkeeping, assertion failures,
  executed-assertion count, step limit and [last step usage](#execution-step-usage-rust-library).
  Cloning runs nothing and consumes no diagnostics.
- Mutable state is independent; immutable function syntax may share
  `Arc<Function>` storage. Function/class redefinitions, mutations, deletion,
  rollback, diagnostic draining and `clear` affect only their own runtime.
- Object IDs and node keys keep their meanings inside each copy.
  `clone_from(&source)` replaces a destination with the same complete copy.
  Existing execution errors, `clear` behavior and runtime limits are unchanged,
  including the known run-time value-nesting gap.
- The [normative library contract](../nucleoid.spec.md#runtime-cloning) governs
  this API. It adds no Nucleoid syntax or built-in.

## Isolated steps of reasoning selections (NUC 170)

```
first = 1
second = first + 1
separate = 10
lonely = model |> isolated
assert(lonely.map(s -> s.node), ["separate"])
separate = first + 9
assert(lonely, [])
separate = 10
assert(lonely.map(s -> s.node), ["separate"])
assert(lonely.map(s -> s.holds), [10])
1
```

- This is the complete `Nucleoid keeps isolated selections live across
  dependency changes` program in `tests/reference.md`, without its title
  and expected-return metadata; it returns `1`.
- `SELECTION |> isolated` keeps exactly the intersection of the original
  selection's origins and outcomes. Computing outcomes after reducing the
  source to origins is a different query. The source is selected once.
- Isolation means no positive-length dependency path to or from any selected
  step, including self-reachability through a cycle. Paths through omitted
  or pending nodes count, and reasoning observers cut paths off, precisely
  as in [NUC 128](nuc-0128.md). Dependencies outside a one-step selection do
  not themselves exclude that step, and rule-governed steps may be isolated.
- Keep step identity, order, `node`, `holds`, `rule`, `state`, `from`,
  distances and most recent walk direction. Later filters, walks, set
  operations, `depth`, `path` and projections continue to work.
- Whole-source and intervening-path observations remain, even for an empty
  source or result. Edge rewiring with unchanged held values refreshes the
  result, and rollback restores its subscriptions. Undefined depth selections
  stay undefined; materialized selection bindings stay data rather than
  pipeline-source references.
- Only the contextual pipeline stage lowers this ordinary identifier.
  Bindings shadow it with `TypeError("isolated is not an operation")`
  before the source is selected. Ordinary bindings, functions, parameters,
  keys, properties, calls and juxtaposed statements keep their meanings.
- The complete accepted whole-input parser sequence, NUC 168 included,
  has priority, even when its result fails at runtime or ignores trailing
  tokens. Only its failure permits a finite retry with this additional
  stage; probes and interpolations preserve that retry's context. There is
  no lexer change, prefix/call alias or language/runtime switch.
- The [normative contract](../nucleoid.spec.md#isolated-steps-of-reasoning-selections)
  and Draft [NUC 170](nuc-0170.md) describe this candidate.

## Intermediate steps of reasoning selections (NUC 260)

```
price = 4
net = price * 3
fee = net / 2
bill = fee + 5
steps = affects price |> intermediates |> distances
assert(steps, [2])
bill = net + 5
assert(steps, [])
1
```

- `affects price` selects `net`, `fee` and `bill`. Only `fee` has both a
  selected input and a selected dependent. Its distance from `price`
  remains two. When `bill` bypasses it, `fee` becomes an outcome too.
- [NUC 260](nuc-0260.md) filters the source once, retaining records in
  order with their distances and walk direction. Paths can pass through
  omitted steps or return to the same step, but stop at observers. The
  result stays live even when empty.
- This stage alone gives the name `intermediates` special meaning.
  A binding shadows it with `TypeError("intermediates is not an operation")`.
  See the [normative contract](../nucleoid.spec.md#intermediate-steps-of-reasoning-selections).

## Input junctions of reasoning selections (NUC 263)

```
units = 4
price = 3
cost = units * price
tax = 2
bill = cost + tax
limit = 0
groups = (why bill |> depth(limit) |> junctions).map(.from)
assert(groups, [["cost", "tax"]])
limit = 1
assert(groups, [["cost", "tax"], ["units", "price"]])
cost = units * 3
assert(groups, [["cost", "tax"]])
1
```

- At depth zero the explanation contains only `bill`, but it still
  records both `cost` and `tax`. At depth one `cost` qualifies too.
  Replacing `price` by the literal `3` leaves the value of `cost`
  unchanged but removes its second input.
- `junctions` keeps each step whose `from` list has length two or more.
  This is the count reported by `indegrees`, not a count of paths or
  distinct values. A repeated read of one input counts once.
- Unlike `indegrees`, this filter returns a selection. It evaluates the
  source once, retains records in order with their distances and walk
  direction, and keeps all source observations even when nothing qualifies.
- Only the stage gives `junctions` special meaning. A binding shadows it
  with `TypeError("junctions is not an operation")`. See [NUC 263](nuc-0263.md)
  and the [normative contract](../nucleoid.spec.md#input-junctions-of-reasoning-selections).

## Input frontiers of reasoning selections (NUC 267)

```
a = 4
b = 3
part = a * b
due = part + a
d = 0
inputs = [s.from for s in why due |> depth(d) |> frontier]
assert(inputs, [["part", "a"]])
d = 1
assert(inputs, [["a", "b"]])
d = 2
assert(inputs, [])
1
```

- At depth zero, `due` is the only step and both its inputs are missing.
  At depth one, `part` and `a` are present, so `due` drops out. `part`
  still reads `b` outside the selection. Its record shows **both** `a`
  and `b`. At depth two the explanation includes every input.
- `frontier` compares direct input identities with the nodes selected
  before it drops any steps. It does not follow paths or count inputs.
  At depth one `origins` excludes `part` and `junctions` keeps both
  `part` and `due`, but only `part` is on the frontier.
- The stage selects its source once and keeps records in order with
  their distances and walk direction. The result stays live even when
  empty. Only the stage treats `frontier` specially. A binding shadows
  it with `TypeError("frontier is not an operation")`.
- See [NUC 267](nuc-0267.md) and the
  [normative contract](../nucleoid.spec.md#input-frontiers-of-reasoning-selections).

## Nearest and farthest steps of reasoning selections (NUC 269)

```
a = 3
b = 4
x = a + b
y = x + a
z = y + b
values = why z |> farthest |> holds
assert(values, [7, 3])
z = y + 4
assert(values, [4])
z = x + b
assert(values, [3])
1
```

- `why z` visits `z`, `y`, `b`, `x`, `a` with distances `0, 1, 1, 2, 2`.
  Both `x` and `a` are farthest. The longer route to `a` through `x`
  does not count: `y` already reads `a` directly.
- Replacing `b` with `4` leaves `z` at `14` but moves `b` three
  edges away. When `z` reads `x` and `b` directly, only `a` is two
  steps away.
- `nearest` keeps every step at the least distance left by earlier
  stages. Initially `why z |> nearest` keeps `z` itself, whereas
  `why z |> stated |> nearest` keeps `b`. A reference or `model` with
  no walk has all steps tied at zero.
- Both stages select once and keep records in order with their distances,
  direction and all source observations. Empty selections stay empty;
  undefined selections stay undefined. Both names remain ordinary
  identifiers. A binding shadows the corresponding stage with
  `TypeError("nearest is not an operation")` or
  `TypeError("farthest is not an operation")`.
- See [NUC 269](nuc-0269.md) and the
  [normative contract](../nucleoid.spec.md#nearest-and-farthest-steps-of-reasoning-selections).

## Sibling steps of reasoning selections (NUC 271)

```
left = 3
right = 5
a = left * 2
b = left + right
c = right * 2
total = a + b + c
limit = 1
values = why total |> depth(limit) |> siblings |> holds
assert(values, [6, 8, 10])
b = right + 3
assert(values, [8, 10])
c = 10
assert(values, [])
b = left + 5
assert(values, [6, 8])
limit = 0
assert(values, [])
1
```

- At depth one the explanation contains `total`, `a`, `b` and `c`.
  The inputs `left` and `right` lie outside it. `a` and `b` share
  `left`; `b` and `c` share `right`. `b` appears once, not twice.
- Replacing `left` with `3` in `b` removes `a` from the result.
  Stating `c` directly removes the second pair. The next edit restores
  the first pair. At depth zero only `total` is selected, so it has
  no sibling.
- Both readers must belong to the selection at the start of `siblings`.
  Compare their recorded direct inputs by node identity, not by value
  or indirect ancestry. The filter evaluates its source once and keeps
  the records in order with their distances, direction and all source
  observations. An undefined selection stays undefined.
- `siblings` is an ordinary name outside the stage. A binding shadows
  the stage with `TypeError("siblings is not an operation")`.
  See [NUC 271](nuc-0271.md) and the
  [normative contract](../nucleoid.spec.md#sibling-steps-of-reasoning-selections).

## Copyright

Copyright 2020 Nucleoid

This document is licensed under the Apache License, Version 2.0. See
[LICENSE](../LICENSE) for the full text.

## Borrowed Unicode string slices (Rust library)

- [NUC 276](nuc-0276.md) lets a host call
  `nucleoid::builtins::string_slice(text: &str, start: f64, end: Option<f64>) -> &str`.
  The result borrows the original UTF-8 bytes. It needs no `Runtime` or
  allocation.
- Positions count Unicode scalar values. `builtins::slice_index` resolves
  both bounds, counting negative positions from the end before truncation.
  The end is exclusive. `None` means the length, whereas `Some(f64::NAN)`
  means zero. An end at or before the start gives an empty view at that
  start.
- Nucleoid's [ordinary slices](#indexing-slicing-and-length) and string
  methods still return owned values. See the
  [Rust example](../FEATURES.md#borrowed-unicode-string-slices-from-rust)
  and [normative contract](../nucleoid.spec.md#borrowed-unicode-string-slices).

## Borrowed string splits (Rust library)

- [NUC 288](nuc-0288.md) lets a host call
  `nucleoid::builtins::string_split(text: &str, separator: &str)`, which
  returns the lazy iterator `builtins::StringSplit`. Its parts borrow the
  original UTF-8 bytes of `text` and may outlive the separator. It needs
  no `Runtime` or allocation.
- An empty separator yields each Unicode scalar value, and nothing for
  empty text. Any other separator yields the text around its
  non-overlapping occurrences from left to right, empty parts included,
  so empty text yields one empty part.
- The [built-in](#11-built-in-objects) `split` method and the character
  lists `chars()`, `toCharArray()` and `ToCharArray()` build their owned
  lists from these parts. See the
  [Rust example](../FEATURES.md#borrowed-string-splits-from-rust) and
  [normative contract](../nucleoid.spec.md#borrowed-string-splits).

## Reusable compiled programs (Rust library)

- [NUC 171](nuc-0171.md) adds the opaque owned
  `nucleoid::CompiledProgram`. `CompiledProgram::new(source: &str)` returns
  the existing typed `Result<CompiledProgram>` after validating source once.
  Construction runs nothing; the original source string can then be dropped.
  `CompiledProgram::from_json` makes one from a
  [JSON fact source](#json-fact-sources) instead.
- `Runtime::run_compiled(&mut self, program: &CompiledProgram)` returns
  `Result<Value>` without reparsing. Borrow one program repeatedly in the
  same runtime or in different independent runtimes, always using the
  receiver's current model rather than a captured state.
- Each call shares `run`'s fresh scope, atomic transaction, propagation,
  histories, deletion handling, deferred suites, return/error positions and
  assertion accounting. Syntax remains immutable; standing declarations
  installed by execution may outlive the compiled program.
- No mutable/raw AST getter or unchecked constructor is exposed. Compile and
  runtime errors retain their exact kinds, messages and source positions,
  including accepted sources that fail only when executed.
- `run`, `check`, `clear`, runtime cloning and every existing source form
  remain unchanged. This adds no language syntax, built-in or mode flag.
  The [normative embedding contract](../nucleoid.spec.md#reusable-compiled-programs)
  specifies the complete execution and rollback semantics.

## Atomic compiled program batches (Rust library)

- `Runtime::run_compiled_batch(&mut self, programs: &[CompiledProgram])`
  returns `Result<Vec<Value>>`, borrowing validated immutable programs in
  input order without reparsing. Each program gets its own fresh scope,
  source positions, deletion-tracking reset, propagation and deferred suites.
- One transaction encloses the whole batch. A program's normal/return value
  contributes one result; its return does not skip later programs. Deferred
  work completes before the next program, and earlier model writes are visible
  there. Execution locals do not cross program boundaries.
- Commit only after every program succeeds. An escaping execution error
  stops the batch and restores all batch state and graph writes, including
  earlier histories, declarations, properties, instances and populations.
  Its original kind, message, thrown value and source position are unchanged.
- Reached assertion counts and actual/expected diagnostics survive rollback.
  Failed assertions remain diagnostics rather than exceptions. Result values
  keep the ordinary value model, including references to the receiving model.
- Empty input returns an empty vector with no runtime changes. Checked result
  reservation precedes mutation; its only new error is
  `TypeError("Cannot allocate compiled batch results")` without a source position.
- All existing APIs and language syntax remain unchanged. NUC 173 in
  `nuc-0173.md` and the normative "Atomic compiled program batches" section
  in `nucleoid.spec.md` specify this embedding capability.

## Undoable compiled program batches (Rust library)

- [NUC 264](nuc-0264.md) adds
  `Runtime::run_compiled_batch_undoable(&mut self, programs: &[CompiledProgram])`.
  It returns `Result<(Vec<Value>, Transaction)>`: the same ordered results
  as [an atomic batch](#atomic-compiled-program-batches-rust-library) and
  one inactive `nucleoid::transaction::Transaction` for the whole batch.
- Programs and [JSON fact sources](#json-fact-sources) share one step
  budget. Each program has its own scope, returns and deferred work.
  An empty slice changes nothing and returns empty results and an empty
  log. An error rolls back the whole batch and returns only the original
  error. Reached assertions keep their counts and diagnostics.
- To undo, pass `&mut runtime.state` and `&mut runtime.graph` to the log's
  `rollback` method. Use `rollback_undoable` instead to get an inverse log
  for redo. Undo the newest commit first and redo the most recent undo
  first. Neither operation runs source again. Dropping the original log
  leaves the batch committed.
- See the [Rust example](../FEATURES.md#undoable-compiled-batches-from-rust)
  and the [normative contract](../nucleoid.spec.md#undoable-compiled-program-batches).

## Indexed compiled batch errors (Rust library)

- [NUC 277](nuc-0277.md) adds
  `Runtime::run_compiled_batch_indexed(&mut self, programs: &[CompiledProgram])`
  returning `std::result::Result<Vec<Value>, BatchError>`. It runs the same
  [atomic batch](#atomic-compiled-program-batches-rust-library), with the
  same ordered results, shared step limit and whole-batch rollback.
- On failure, `nucleoid::BatchError::program_index()` gives the zero-based
  index of the program whose error escaped. If a JSON update triggers a
  rule from an earlier program, the index identifies the JSON source and
  the position still points to the entry. Only a failure to reserve results
  before execution gives `None`.
- `error()` borrows the original `Error`, including its thrown value and
  [trace](#error-traces). `into_error()` gives it back by value. The wrapper
  displays the batch context and exposes that same error as its source.
  See the [Rust example](../FEATURES.md#indexed-compiled-batch-errors-from-rust)
  and [normative contract](../nucleoid.spec.md#indexed-compiled-batch-errors).

## Execution step limits (Rust library and command line)

- [NUC 185](nuc-0185.md) lets a host bound programs it did not write.
  `Runtime::set_step_limit(&mut self, limit: Option<NonZeroU64>)` sets an
  optional limit and `Runtime::step_limit(&self)` reads it; there is none by
  default.
- `run`, `run_compiled`, `run_compiled_batch`, their `_undoable`
  counterparts and `run_compiled_batch_indexed` start a fresh count for
  each execution; a nonempty batch keeps one count for all its programs.
  On the command line,
  `nucleoid --max-steps N` limits a file run and every submission in the
  line REPL and the full-screen workspace, where
  [`.steps`](#interactive-step-limits) changes the limit of the inputs that
  follow.
- A step is each statement the runtime starts, wherever it runs, each
  re-evaluation propagation makes, each test of an
  [event rule](#event-rules)'s condition, each call of a function, method,
  lambda, callback or constructor, each loop iteration and each member that a
  quantifier tests or a `for` clause of a
  [generator argument](#generator-arguments) visits. Built-ins and operators
  spend no step of their own, so a limit counts steps, not time.
- The step past the limit raises `TypeError("Step limit exceeded")` at the
  running top-level statement, and the whole run rolls back like any failed
  run. Every further step of that run raises the same error; `try` does not
  catch it, and no `finally` or deferred suite can replace it.
- Without a limit, or within one, every program runs exactly as before. A
  clone copies the limit and `clear` keeps it. No program can read or change
  the limit, and no syntax is added. The
  [normative contract](../nucleoid.spec.md#execution-step-limits) gives the
  unit construct by construct.

## Execution step usage (Rust library)

- [NUC 265](nuc-0265.md) lets a host call `runtime.step_usage()` after
  a top-level run, even if it failed. The result is `Option<nucleoid::StepUsage>`:
  `None` before the first run or after an unlimited one, otherwise a
  snapshot you can copy and keep.
- `limit()` is the original `NonZeroU64`, not the setting for the next
  run. `spent()` counts admitted steps and `remaining()` gives the unused
  balance, both as `u64`. If the balance is zero, `exceeded()` distinguishes
  a refusal (`true`) from an exact fit (`false`). A refused step costs
  nothing, even if deferred work tries again.
- Source and compiled runs, including their undoable forms, each replace
  the report. A nonempty batch shares one budget. Rolled-back work counts.
  Empty source spends zero steps; an empty slice or an error before
  execution leaves the previous report intact.
- Evaluating an AST or calling `Nuc::run` directly can still spend steps
  under the current limit without changing the saved report.
- Changing the limit, `clear`, undo and redo do not change usage. Clones
  start with the same report and then run independently. In a session, a
  bare [`.steps`](#interactive-step-limits) prints it. See the
  [Rust example](../FEATURES.md#execution-step-usage-from-rust) and
  [normative contract](../nucleoid.spec.md#execution-step-usage).

## Interactive step limits

- [NUC 280](nuc-0280.md) adds `.steps` to the line REPL and the full-screen
  workspace. `.steps N` gives each input that follows a
  [step limit](#execution-step-limits-rust-library-and-command-line) of `N`
  steps, `.steps off` lifts it, and a bare `.steps` shows the limit and how
  many steps the last run spent, so a session can bound a loop that might
  run away, or find out what an input costs, without leaving the session:

  ```text
  > n = 0
  0
  > .steps 50
  steps 50.
  > while n < 100: n = n + 1
  TypeError: Step limit exceeded (line 1, column 1)
  > .steps
  steps 50.
  Last run spent 50 of 50 steps and ran out.
  > n
  0
  > .steps off
  steps off.
  > while n < 100: n = n + 1
  null
  > n
  100
  ```

- A session starts with the limit that `--max-steps` sets, none without
  it, also after `-i`. `N` is a positive integer, read as `--max-steps`
  reads it. After `.steps N`, every input and every `.load` runs under a
  limit of `N` steps of its own, as under `--max-steps N`, and after
  `.steps off` without a limit, so a session that begins with `.steps N`
  prints what it prints when started with `--max-steps N`. The line REPL
  prints `steps N.` or `steps off.` on standard output, as `.json`,
  `.graph` and `.trace` print theirs, and the workspace shows the reply as
  a message in either mode.
- A bare `.steps` adds the line `Last run spent S of L steps.`, or
  `... and ran out.`, once a run has had a limit. It reads
  [`Runtime::step_usage()`](#execution-step-usage-rust-library), so `L` is
  the limit that the last run started with, and inputs that do not compile,
  `.load`s that cannot read or compile their file, and commands leave it as
  it was.
- `.steps` changes nothing but the limit: how steps are counted, the
  error, the rollback, results, exit statuses and the run that `-i`
  performs before the session stay as they are. It is not a step that
  [`.undo`](#interactive-session-undo) takes back or that
  [`.save`](#interactive-session-saving) writes, and `.clear`, `.undo`,
  `.redo` and `.load` keep the limit. Any other argument, as in
  `.steps 0` or `.steps on`, prints `Usage: .steps [N|off]` and changes
  nothing. `.help` lists the command after `.trace`, and the workspace
  completes it from `.ste`. The
  [normative contract](../nucleoid.spec.md#interactive-step-limits) gives
  the replies, the report, the spelling in each front end and the history.

## Fixed runtime clock (Rust library and command line)

- [NUC 191](nuc-0191.md) lets a host fix the current time, so that world
  models that read the clock can be replayed, compared, cached and tested.
  `Runtime::set_fixed_time(&mut self, time: Option<SystemTime>)` sets it and
  `Runtime::fixed_time(&self)` returns it; by default there is none, and
  every reading uses the system clock.
- With a fixed time, `Date()` without an argument returns that date, and
  `Date.now()` and `Date.UTC(...)`, whatever its arguments, return its
  milliseconds since the Unix epoch, rounded down to a whole millisecond.
  Every other date operation is unchanged.
- On the command line, `nucleoid --now TIME`, beside `--max-steps N`, fixes
  the time for a file run and every submission in the line REPL and the
  full-screen workspace, until [`.now`](#interactive-fixed-clock) changes
  it. `TIME` is a whole number of milliseconds, such as
  `1796299200000` or `-1000`, or a date text that `Date(text)` accepts, such
  as `2026-12-03T12:00:00Z`.
- The setting configures the runtime: readings record no dependency, so
  changing it re-derives nothing until something a declaration reads
  changes. Rollback leaves it, `clear` keeps it, a clone copies it, and
  compiled programs and batches read it when they run. No program can change
  it, though a session's [`.now`](#interactive-fixed-clock) can, and no
  syntax is added. The
  [normative contract](../nucleoid.spec.md#fixed-runtime-clock) gives the
  rounding, the limits and the times `--now` accepts.

## Interactive fixed clock

- [NUC 281](nuc-0281.md) adds `.now` to the line REPL and the full-screen
  workspace. `.now TIME` fixes the time that the inputs that follow read,
  the [fixed time](#fixed-runtime-clock-rust-library-and-command-line) that
  `--now` fixes for a whole session, `.now off` returns them to the system
  clock, and a bare `.now` shows the setting, so a session can try its
  rules at another time without leaving the session:

  ```text
  > .now 2026-12-03T12:00:00Z
  now 1796299200000.
  > due = Date.now() + 86400000
  1796385600000
  > .now 2026-12-04T12:00:00Z
  now 1796385600000.
  > Date.now() >= due
  true
  > .now off
  now off.
  ```

- A session starts with the time that `--now` sets, the system clock
  without it, also after `-i`. `TIME` is read as `--now` reads it, once the
  whitespace around it is removed: a whole number of milliseconds since the
  Unix epoch, such as `-1000` or `2026`, which is never read as a year, or a
  date text that `Date(text)` accepts, such as `2026-12-03T12:00:00Z` or
  `2026-12-03 12:00:00`. The line REPL prints `now N.`, with the time in
  whole milliseconds, or `now off.` on standard output, as `.json`,
  `.graph`, `.trace` and `.steps` print theirs, and the workspace shows the
  reply as a message in either mode.
- After `.now TIME`, every input and every `.load` reads that time, as
  under `--now TIME`, so a session that begins with `.now TIME` prints what
  it prints when started with `--now TIME`. A reading records no
  dependency, so a value already read keeps its time, and a declaration
  that is re-evaluated later reads the time in force then.
- `.now` changes nothing but the setting. It is not a step that
  [`.undo`](#interactive-session-undo) takes back or that
  [`.save`](#interactive-session-saving) writes, and `.clear`, `.undo`,
  `.redo` and `.load` keep the setting. A saved file run again reads the
  clock in force when it runs, not the times that `.now` fixed. Any other
  argument, as in `.now x` or `.now on`, prints `Usage: .now [TIME|off]`
  and changes nothing. `.help` lists the command after `.steps`, and the
  workspace completes it from `.n`. The
  [normative contract](../nucleoid.spec.md#interactive-fixed-clock) gives
  the replies, the spelling in each front end and the history.

## Command-line syntax check

- [NUC 194](nuc-0194.md) lets a script or an agent ask whether a file parses
  without running it. `nucleoid --check FILE` reads the file as a run does
  and compiles it with `Runtime::check`, the step a run takes before any
  statement executes, or as a [JSON fact source](#json-fact-sources).
  Nothing runs, so nothing is printed or derived, and the clock is not
  read.
- A file that compiles prints nothing and exits with status 0. A file that
  does not prints exactly the error that a run of it prints, such as
  `SyntaxError: Unexpected ',' (line 2, column 10)`, on standard error and
  exits with status 1, and so does a file that cannot be read.
- Errors raised while a program runs, run-time `SyntaxError`s such as
  `Cannot assign to [a,b]` included, are out of its reach. `--json`,
  `--graph`, `--plain`, `--max-steps`, `--now` and
  [`--error-trace`](#error-traces) are accepted and have no effect,
  `--check` without a file, `-e` or `--stdin` is a usage error with exit
  status 2, and runs without `--check` are unchanged. The
  [normative contract](../nucleoid.spec.md#command-line-syntax-check)
  describes the errors it reports.

## Multi-file runs

- [NUC 203](nuc-0203.md) runs several files in one invocation, so a world
  model can stay in one file while the scenarios and questions that use it
  come in files of their own: `nucleoid model.nuc scenario.nuc query.nuc`
  runs the files in command-line order in one runtime, and each file sees
  what the files before it declared.
- Every file is read and compiled before any runs, so a syntax error in any
  file means nothing runs. Each file then runs as its own run, with its own
  transaction, step count and line numbers, and a top-level `return` ends
  only its own file. The first failing run ends the invocation.
- When every file has run, the last file's result is printed, then the
  graph with `--graph`, then every file's failed assertions in file order.
  With several files, each error and failed assertion is printed after its
  file's path, as in
  `query.nuc: ReferenceError: missing is not defined (line 2, column 1)`.
- `nucleoid --check` takes several files the same way and reports the first
  that fails, after its path. With no file or one file nothing changes. The
  [normative contract](../nucleoid.spec.md#multi-file-runs) gives the
  output order and exit statuses.

## Inline program arguments

- [NUC 205](nuc-0205.md) lets a script or an agent pass program text on the
  command line, as `python -c` and `node -e` take it:
  `nucleoid -e 'x = 2' -e 'x * 21'` prints `42`, and
  `nucleoid model.nuc -e 'Room(width=2, depth=3).area'` loads a model from
  its file and asks its question inline, without a temporary file.
- `-e CODE`, or `--eval CODE`, may repeat. Inline texts run after every
  file, in command-line order, in the same runtime, as more sources of a
  [multi-file run](#multi-file-runs): every source compiles before any
  runs, each runs as its own run, and the first failure ends the
  invocation. The last source's result is printed, then the graph with
  `--graph`, then every source's failed assertions.
- With several sources, each inline text is named `-e 1`, `-e 2` and so
  on in errors and failed assertions, as files are named by their paths; a
  lone inline text is unprefixed. An inline text with no file opens no REPL
  or workspace unless [`-i`](#interactive-sessions-after-runs) is given,
  and `nucleoid --check -e CODE` checks inline texts too.
  Command lines without `-e` are unchanged, and `--help` does not list the
  option. The
  [normative contract](../nucleoid.spec.md#inline-program-arguments) gives
  the order, names and exit statuses.

## Standard input programs

- [NUC 215](nuc-0215.md) lets a script or an agent pipe a program in, as
  `python -` and `node -` read one: `generate | nucleoid --stdin` reads
  standard input to its end and runs it exactly as `nucleoid FILE` runs a
  file that holds the same text, with the same result, `--json` and
  `--graph` output, errors and exit status, under `--max-steps` and `--now`.
- Standard input is decoded as a file is, as UTF-8 and otherwise unchanged,
  and empty input is an empty program. Input that cannot be read or is not
  UTF-8 fails as an unreadable file does, with
  `nucleoid: cannot read --stdin: <reason>` and exit status 1.
- Standard input is one more source of a
  [multi-file run](#multi-file-runs): it runs after every file and before
  every [inline text](#inline-program-arguments), wherever `--stdin`
  stands, so `generate | nucleoid model.nuc --stdin -e 'r.area'` loads a
  model, runs the generated program and asks its question. With several
  sources, its errors and failed assertions are named `--stdin`.
- `nucleoid --check --stdin` checks the text without running it. With
  `--stdin` no REPL or workspace opens; on a terminal, the program is what
  is typed until the end of input. Without it nothing changes: a pipe still
  feeds the line REPL, and `-` still names a file. The
  [normative contract](../nucleoid.spec.md#standard-input-programs) gives
  the order, names and exit statuses.

## Interactive sessions after runs

- [NUC 216](nuc-0216.md) opens the interactive session after a run, as
  `python -i` does: `nucleoid -i model.nuc` runs the model exactly as
  `nucleoid model.nuc` runs it, printing the same output, and then opens
  the session on the same runtime, so the model's classes, instances,
  declarations and rules are there to query and extend. The session is the
  one the bare command opens: the full-screen workspace on a terminal, or
  the line REPL with `--plain` or when standard input or output is not a
  terminal.
- `-i`, or `--interactive`, takes no value and combines with files and `-e`
  texts. The session opens whatever the run's outcome: after failed
  assertions the run's state stays; after a run error, the sources before
  the failing one keep their state and the failing one rolls back, its
  failed assertions discarded unprinted; after a source that cannot be
  read or does not compile, nothing has run and the session starts empty.
- The run's output comes first, then the session's, starting with the line
  REPL's banner; the workspace opens on the alternate screen, so the run's
  output is in view again when it closes. The session's `.json`,
  `.graph` and [`.trace`](#interactive-error-trace-toggle) settings start
  from `--json`, `--graph` and [`--error-trace`](#error-traces), which also
  applies to the run, the [`.steps`](#interactive-step-limits) limit starts
  from `--max-steps`, which also applies to the run, and `--now` applies to
  the run and to every submission until [`.now`](#interactive-fixed-clock)
  changes it. The session's error format starts `human` whatever
  [`--error-format`](#json-diagnostics) says, until
  [`.errors`](#interactive-json-diagnostics) changes it.
- The exit status is 1 when the run fails, whatever the session does, and
  otherwise the session's, 0 when it ends normally and 1 when it fails or
  stops at an error after [`.bail on`](#interactive-bail-on-error). `-i`
  without a source opens the session exactly as `nucleoid` does, and with
  `--check` or `--stdin` it is a usage error with exit status 2: a check
  runs nothing, and a program read from standard input leaves nothing for
  the session to read. `--help` lists the option after `--stdin`. The
  [normative contract](../nucleoid.spec.md#interactive-sessions-after-runs)
  gives the output order and exit statuses.

## Interactive session undo

- [NUC 221](nuc-0221.md) adds `.undo` to the line REPL and the full-screen
  workspace. It restores the runtime's state and logic graph to what they
  were before the last input that changed them, so a mistyped declaration,
  an unwanted rule or an accidental `.clear` can be taken back without
  restarting the session and entering its inputs again. Each further
  `.undo` steps back one more input, and
  [`.redo`](#interactive-session-redo) brings them back.
- Every input that runs successfully and changes something is a step, a
  multi-line block included, and so is every `.clear` and every
  [`.load`](#interactive-file-loading) that changes something. Inputs
  that change nothing, such as expressions, queries and `assert` calls,
  failed inputs, which already roll back, and the other commands are not
  steps. Undoing
  an input also takes back what it triggered: the rules, derived values,
  instances and dependencies it filed go, and what it overwrote or deleted
  comes back with its version history.
- `.undo` prints `Undid 'b = a + 1'.`, naming the first line of the input
  it undid and adding ` ...` for a longer one, or the `.load` line of a
  loaded file, as in `Undid '.load model.nuc'.`, or `Nothing to undo.` when
  no step is left. It takes no argument, so `.undo 2` is an unknown
  command. The message is plain text whatever `.json` says, and no graph
  follows it.
- Only the state and the graph go back, with the program that
  [`.save`](#interactive-session-saving) writes. The transcript,
  the input history,
  the `.json`, `.table`, `.graph` and
  [`.trace`](#interactive-error-trace-toggle) settings, the editor and chat
  modes, the step limit that `--max-steps` and
  [`.steps`](#interactive-step-limits) set, and the time that `--now` and
  [`.now`](#interactive-fixed-clock) fix stay, and
  `.undo` runs nothing and reads no clock. The workspace's editor and chat
  modes share one history, and with
  [`-i`](#interactive-sessions-after-runs) `.undo` stops at the state the
  run left.
- The history keeps the last 50 steps and drops older ones while the steps
  it keeps hold more than 20,000 changes, always keeping the last step. As
  after a failed input, `.graph` can list a restored node's `updates` in
  another order. The
  [normative contract](../nucleoid.spec.md#interactive-session-undo) gives
  the messages, the bound and the library's `Runtime::run_undoable`.

## Interactive session redo

- [NUC 257](nuc-0257.md) adds `.redo` to the line REPL and the full-screen
  workspace, pairing [`.undo`](#interactive-session-undo) with redo as
  editors do. `.redo` takes back the last `.undo`: the state and logic
  graph return to what they were right before it, with the undone
  input's declarations, instances, rules, derived values, dependencies
  and version histories, without running the input again. Each further
  `.redo` brings back one more step that `.undo` took back, a `.clear` or
  a `.load` included, in the order the inputs ran, and `.undo` takes a
  redone step back again.
- A redone input reads no clock and a redone `.load` reads no file:
  `t = Date.now()` comes back with the time it read, a loaded file's text
  comes back as it ran even after the file changed, and instances come
  back with their names. As in an editor, an input that changes
  something, a `.clear` and a `.load` that changes something forget what
  could be redone; queries, failed inputs, `.undo` and the other
  commands, such as `.state`, `.dot` and `.save`, keep it.
- `.redo` prints `Redid 'b = a + 1'.`, naming the step as `.undo` names
  it, or `Nothing to redo.` when nothing can be redone. It takes no
  argument, so `.redo 2` is an unknown command. The message is plain text
  whatever `.json` says, and no graph follows it.
- [`.save`](#interactive-session-saving) follows `.redo`: a redone
  input's text is part of the saved program again. The history's bound
  of 50 steps and 20,000 changes covers both the steps `.undo` can take
  back and those `.redo` can bring back, and an undone step keeps its
  memory until `.redo` brings it back or a new step forgets it. After an
  input that failed, or rolled back changes of its own, between the
  `.undo` and the `.redo`, listing orders, such as the `updates` that
  `.graph` lists, can differ. The
  [normative contract](../nucleoid.spec.md#interactive-session-redo)
  gives the messages, the bound and the library's
  `Transaction::rollback_undoable`.

## Interactive file loading

- [NUC 223](nuc-0223.md) adds `.load FILE` to the line REPL and the
  full-screen workspace, much as Node's `.load` and Ruby's `load` run a
  file in a running session. `.load model.nuc` reads the file and runs its
  text in the current session exactly as an input holding that text runs,
  or a [JSON fact source](#json-fact-sources) as the program of its entries,
  so a model, a scenario or a generated program can join a session without
  pasting its text or restarting and losing the session's state.
- The file runs as one input, in one transaction on the session's runtime:
  its declarations react to the session's instances, and the session's
  rules to its instances. Its result, errors, failed assertions and, with
  `.graph on`, the logic graph are reported as an input's are, and a file
  whose run fails rolls back whole. Errors carry no file name and count the
  file's lines, as `nucleoid FILE` reports them; after
  [`.errors json`](#interactive-json-diagnostics) their records name the
  path as their `source`.
- The path is the rest of the line, without surrounding whitespace, so
  spaces need no quotes and quotes are part of the name; a relative path is
  resolved against the current working directory. The file is read as a
  file argument is, anew at every `.load`. A file that cannot be read, or
  is not UTF-8, runs nothing and reports
  `nucleoid: cannot read <path>: <reason>`, as the command line does, or
  its `ReadError` record after [`.errors json`](#interactive-json-diagnostics),
  and `.load` without a path reports `Usage: .load FILE`.
- A `.load` that changes something is one step of
  [`.undo`](#interactive-session-undo), named by its line:
  `Undid '.load model.nuc'.`, and [`.redo`](#interactive-session-redo)
  brings it back without reading the file again. At the start of a
  session it leaves the state that
  [`-i`](#interactive-sessions-after-runs) leaves, though a run prints an
  object result as text and an input as JSON. `.loadx` and `.Load` stay
  unknown commands, and a `.load` line inside a pending block belongs to
  the block. The
  [normative contract](../nucleoid.spec.md#interactive-file-loading) gives
  the reporting, the errors and the equivalences.

## Interactive session saving

- [NUC 231](nuc-0231.md) adds `.save FILE` to the line REPL and the
  full-screen workspace, much as Node's `.save` and IPython's `%save`
  write a session to a file. `.save model.nuc` writes the inputs that
  built the session's state, so a model built interactively can be read,
  edited, versioned and run like any program, and `nucleoid -i model.nuc`
  or `.load model.nuc` takes it up again.
- The file holds every input that changed the state and that neither
  `.undo` nor `.clear` took back, or that `.redo` brought back, in the
  order the inputs ran, each as the
  text that ran: a loaded file's text instead of its `.load` line, a
  [JSON fact source](#json-fact-sources) as the program of its entries, and
  with [`-i`](#interactive-sessions-after-runs) the run's sources first.
  Inputs that failed or changed nothing, and commands, are left out. Each
  text ends with one line break, and a line `pass` separates two texts
  where the second begins indented, or where the first ends with a class
  header such as `class Room:`, which would take the next statement as the
  class's body.
- The path is read as [`.load`](#interactive-file-loading) reads it.
  `.save` creates the file or truncates it and writes the program into it
  as it goes, and reports `Saved 3 inputs to model.nuc.`, or
  `nucleoid: cannot write <path>: <reason>` when the path cannot be
  written; `.save` without a path reports `Usage: .save FILE`. A write
  that fails part way, as on a full disk, or a session killed while it
  saves, can leave the file partly written, and `.save` can then write it
  again. `.save` is not a step of [`.undo`](#interactive-session-undo) and
  changes nothing in the session.
- Running the file rebuilds the session's state, except where one file
  differs from separate inputs: a top-level `return` or `defer:` acts on
  the whole file, clock reads read the clock in force when the file runs,
  not the times that [`.now`](#interactive-fixed-clock) fixed,
  `--max-steps` counts the whole file, whatever limits
  [`.steps`](#interactive-step-limits) set for its inputs, failed
  assertions fail again,
  anonymous instances are named from `obj:0` again, after inputs whose
  changes were rolled back `.graph` can list `updates` in another order,
  and a class header with a parent and no body that ends an indented
  block and its text, as in a loaded file without a final line break,
  fails once the file gives it a line break. The
  [normative contract](../nucleoid.spec.md#interactive-session-saving)
  gives the file, the writing, the messages and each exception.

## JSON diagnostics

- [NUC 224](nuc-0224.md) lets a script, an editor or an agent read a run's
  failures as data, as `rustc --error-format=json` and
  `cargo build --message-format=json` report theirs.
  `nucleoid --error-format json model.nuc query.nuc` prints each diagnostic
  that the run prints on standard error as one JSON object on a line of
  its own, such as
  `{"column":1,"kind":"ReferenceError","line":2,"message":"missing is not defined","source":"query.nuc"}`.
- Every object names its `source`, the path, `--stdin` or `-e N`, even in
  a run of one source, its `kind` and its `message`, and gives `line` and
  `column` when the position is known. The kinds are `ReadError`,
  `SyntaxError`, `ReferenceError`, `TypeError`, `Thrown`, `RenderError` for
  a result that `--json` cannot render, and `AssertionFailure`.
- A thrown value carries `value`, and a failed assertion `expected` and
  `actual`, as the JSON that `--json` prints for them, so
  `assert("2", 2)` reports `"actual":"2","expected":2.0` where the text
  reads `expected 2, got 2`. A value without a faithful JSON, such as a
  circular structure or an object that the failed run rolled back, is left
  out, and the message keeps its text. With
  [`--error-trace`](#error-traces), an error that a run raises carries its
  `trace` too.
- The option applies to file, `--stdin` and `-e` runs, to `--check` and to
  the run before an [`-i`](#interactive-sessions-after-runs) session; the
  session itself reports in text until
  [`.errors json`](#interactive-json-diagnostics). Standard output and exit
  statuses do not change, and the default, `human`, prints exactly what the
  command line printed. `--help` lists the option under `Diagnostics:`.
  The [normative contract](../nucleoid.spec.md#json-diagnostics) gives the
  members, the kinds and an example of each.

## Interactive JSON diagnostics

- [NUC 283](nuc-0283.md) adds `.errors` to the line REPL and the full-screen
  workspace. `.errors json` makes the inputs that follow report their
  errors and failed assertions as the JSON lines of
  [`--error-format json`](#json-diagnostics), `.errors human` returns them
  to text, and a bare `.errors` shows the setting, so a tool or an agent
  that drives a session reads its failures as data:

  ```text
  > .errors json
  errors json.
  > x
  {"column":1,"kind":"ReferenceError","line":1,"message":"x is not defined","source":"session"}
  > assert(1, 2)
  null
  {"actual":1.0,"expected":2.0,"kind":"AssertionFailure","message":"expected 2, got 1","source":"session"}
  > .errors
  errors json.
  > .errors human
  errors human.
  > x
  ReferenceError: x is not defined (line 1, column 1)
  ```

- A session starts with `human` whatever `--error-format` says, also after
  `-i`: the option governs runs and the command the session. Each record is
  the one that a run prints for the same report, with the `source`
  `session` for an input and the path as given for `.load FILE`, whose
  unreadable file reports a `ReadError` record. While traces are on, the
  record of an error that ends a run carries its `trace`. The line REPL
  prints the records on standard error, where it prints the text, and the
  workspace shows them where it shows the text, in every view and mode.
- `.errors` changes nothing but the setting. Replies, usage errors, the
  messages of the other commands and the output of `.state`, `.dot` and
  `.graph` stay text, and it is not a step that
  [`.undo`](#interactive-session-undo) takes back or that
  [`.save`](#interactive-session-saving) writes; `.clear`, `.undo`, `.redo`
  and `.load` keep the setting. Any other argument, as in `.errors on` or
  `.errors JSON`, prints `Usage: .errors [human|json]` and changes nothing.
  `.help` lists the command after `.now`, and the workspace completes it
  from `.er`. The
  [normative contract](../nucleoid.spec.md#interactive-json-diagnostics)
  gives the records, the reports that no run pairs with, the spelling in
  each front end and the history.

## Interactive bail on error

- [NUC 284](nuc-0284.md) adds `.bail` to the line REPL. After `.bail on`,
  the session ends at the first input or command that reports an error,
  right after everything that it prints, and exits with status 1, so a
  script piped into `nucleoid --plain` stops where it first goes wrong and
  its caller sees the failure in the exit status:

  ```text
  > .bail on
  bail on.
  > x = 1
  1
  > missing
  ReferenceError: missing is not defined (line 1, column 1)
  ```

- `.bail off` lets the session go on after errors again, as every session
  does when it starts, and a bare `.bail` toggles the setting; each replies
  `bail on.` or `bail off.`. An error is anything that an input or command
  reports on standard error: an input's error or failed assertion, a
  `.load` that fails, a `.save` that cannot write, an unknown command and
  every usage error, `Usage: .bail [on|off]` included. Results, replies and
  the errors reported while the setting is off never stop the session, and
  `.exit` still ends it with status 0.
- `.bail` changes neither the state nor what
  [`.save`](#interactive-session-saving) writes, and it is not a step that
  [`.undo`](#interactive-session-undo) takes back; `.clear`, `.undo`,
  `.redo` and `.load` keep the setting. It starts off after `-i` too, where
  a failed run still makes the exit status 1. The full-screen workspace has
  no `.bail`, and the line REPL's `.help` lists it after `.errors`. The
  [normative contract](../nucleoid.spec.md#interactive-bail-on-error) gives
  what stops the session, the order of its last output and the spelling.

## Error traces

- [NUC 258](nuc-0258.md) shows how a statement led to the error of a rule,
  as Excel's tracer arrows lead from a cell's error to the cells behind it.
  A rule runs because something that it read changed, so its error carries
  the position of a statement that may never mention it. With
  `nucleoid --error-trace rooms.nuc`, the rule and the changes that led to
  it follow the error. For a `rooms.nuc` that holds
  `class Room(this.temp)`, `every Room.hot = .temp > 30`,
  `if any Room.hot: throw "too hot"`, `lab = Room(25)` and
  `lab.temp = 35`, it prints:

  ```text
  too hot (line 5, column 1)
    in if($Room.hot)@lab
    after lab.hot = true ($Room.hot = $Room.temp>30)
    after lab.temp = 35.0
  ```

- Each line explains the one above it. `in` names the rule that was being
  evaluated, and `after` the change that had queued it: the fact, the value
  that the change gave it and, in parentheses, the rule that made the
  change. A change without parentheses is what the running statement did,
  and ends the trace.
- Nodes are named as `--graph` names them, rules are written as `why` writes
  them, and values as `--json` prints them. A class-level rule that fails for
  a new instance is explained by its creation, as
  `after a = {"balance":-5.0,"id":"a"}`. A value that is circular, deeper than
  124 levels or longer than 10,000 characters is left out.
- The trace follows one path, the change that put the rule into the queue,
  and lists a repeated step once, so rules that keep feeding each other show
  as a loop of a few lines. The functions that a rule calls, and what else
  it read, are not in it.
- With `--error-format json`, the steps are the member `trace` of the error's
  line, such as `{"holds":35.0,"node":"lab.temp","step":"change"}`. An error
  that the statement raises itself has no steps.
- The option applies to file, `--stdin` and `-e` runs, and has no effect
  with `--check`. In the line REPL and the workspace it turns on the traces
  of every input and every `.load`, which
  [`.trace`](#interactive-error-trace-toggle) turns on or off for the inputs
  that follow. Results, exit statuses and what a `catch` binds do not
  change.
- In Rust, `runtime.set_error_traces(true)` asks for the traces, and
  `error.trace()` gives the steps, each with its kind, node, value and rule.
  The [normative contract](../nucleoid.spec.md#error-traces) gives every step,
  the values that are left out and the errors that have a trace.

## Interactive error trace toggle

- [NUC 273](nuc-0273.md) adds `.trace` to the line REPL and the full-screen
  workspace. `.trace on` and `.trace off` turn the
  [error traces](#error-traces) of the inputs that follow on and off, and a
  bare `.trace` toggles them, so a session can show how an error that it
  has just met came about without leaving the session:

  ```text
  > class Room(this.temp)
  null
  > every Room.hot = .temp > 30
  null
  > if any Room.hot: throw "too hot"
  null
  > lab = Room(25)
  {"hot":false,"id":"lab","temp":25.0}
  > lab.temp = 35
  too hot (line 1, column 1)
  > .trace on
  trace on.
  > lab.temp = 35
  too hot (line 1, column 1)
    in if($Room.hot)@lab
    after lab.hot = true ($Room.hot = $Room.temp>30)
    after lab.temp = 35.0
  ```

- A session starts with the traces that [`--error-trace`](#error-traces)
  asks for, off without it, also after `-i`. After `.trace on`, every input
  and every `.load` reports what it reports in a session started with the
  option, and after `.trace off` what it reports in one started without it,
  a rule that a failed input left in the queue included. The line REPL
  prints `trace on.` or `trace off.` on standard output, as `.json` and
  `.graph` print theirs, and the workspace shows the reply as a message in
  either mode.
- `.trace` changes nothing but these reports: results, what a `catch`
  binds, exit statuses and the run that `-i` performs before the session
  stay as they are. It is not a step that
  [`.undo`](#interactive-session-undo) takes back or that
  [`.save`](#interactive-session-saving) writes, and `.clear`, `.undo`,
  `.redo` and `.load` keep the setting. Any other argument, as in
  `.trace yes`, prints `Usage: .trace [on|off]` and changes nothing.
  `.help` lists the command after `.graph`, and the workspace completes it
  from `.tr`. The
  [normative contract](../nucleoid.spec.md#interactive-error-trace-toggle)
  gives the replies, the spelling in each front end and the reports.

## State output after runs

- [NUC 238](nuc-0238.md) shows what a run computed, as Prolog's `listing`
  and CLIPS's `(facts)` and `(instances)` show a database:
  `nucleoid --state model.nuc` prints the result as before, then every
  top-level variable with its value and every declared class with its
  instances. For a `model.nuc` that holds `class Person(this.name)`,
  `class Robot`, `ann = Person("Ann")`, `Person("Bob")` and
  `Person.length`, it prints:

  ```text
  2

  state (1 variable, 2 classes)
    ann = {"id":"ann","name":"Ann"}
    class Person (2 instances)
      ann = {"id":"ann","name":"Ann"}
      obj:0 = {"id":"obj:0","name":"Bob"}
    class Robot (0 instances)
  ```

- Variables come in the order of their declarations, named instances and
  enums among them, and a variable that `delete` removed is left out.
  Classes come in the order of their declarations, each with its
  instances in the order of their creation, named by their ids, so an
  instance that no variable names, such as `obj:0` above, is listed too.
  Functions, class-level declarations and locals are not entries;
  properties show inside their objects.
- Each value is written as `--json` writes a result, so `1` shows as `1.0`
  and objects show their properties instead of `[object obj:0]`. A value
  that `--json` cannot write, such as two instances that refer to each
  other, shows its error instead:
  `ann (TypeError: Converting circular structure to JSON)`. With `--json`,
  the listing is one JSON line after the result, such as
  `{"classes":[],"variables":[{"name":"a","value":1.0}]}`.
- The listing prints when `--graph` would print the graph, after it: after
  a run that reaches its end, failed assertions included, for file,
  `--stdin` and `-e` runs alike, and before the session of
  [`-i`](#interactive-sessions-after-runs) opens. A run that ends in an
  error, and `--check`, list nothing, and exit statuses do not change.
  Without a program, `--state` is a usage error with exit status 2, and
  `--help` lists it after `--graph`. The
  [normative contract](../nucleoid.spec.md#state-output-after-runs) gives
  the formats and the order.

## Interactive state listing

- [NUC 242](nuc-0242.md) adds `.state` to the line REPL and the
  full-screen workspace, much as IPython's `%whos`, MATLAB's `whos` and
  R's `ls()` list what a session holds. It prints the listing of
  [state output after runs](#state-output-after-runs) for the session as
  it is at that moment: every top-level variable with its value and every
  declared class with its instances. After `class Person(this.name)`,
  `ann = Person("Ann")`, `Person("Bob")` and `total = 2`, it prints:

  ```text
  state (2 variables, 1 class)
    ann = {"id":"ann","name":"Ann"}
    total = 2.0
    class Person (2 instances)
      ann = {"id":"ann","name":"Ann"}
      obj:0 = {"id":"obj:0","name":"Bob"}
  ```

- While `.json` is on, the line REPL prints the listing as the one JSON
  line that `--state --json` prints, such as
  `{"classes":[],"variables":[{"name":"x","value":1.0}]}`. No empty line
  comes before the listing and, with `.graph on`, no graph after it. A
  value that cannot be written shows its error inside the listing, on
  standard output.
- The workspace adds one transcript entry that keeps the listing of the
  moment `.state` ran: the text listing in its text and table views and
  the JSON line in its JSON view. Control characters other than the
  listing's line breaks show escaped, such as DEL as `\u{7f}`, as the
  workspace's messages show them; every other character is that of the
  listing that `--state` prints.
- `.state` only reads: it is not a step that
  [`.undo`](#interactive-session-undo) takes back or that
  [`.save`](#interactive-session-saving) writes, and the state it lists
  follows every input, `.load`, `.clear`, `.undo` and `.redo`. It takes
  no argument, so `.state x` stays an unknown command, and inside a
  pending multi-line block a `.state` line is block source, as every
  command line is. `.help` lists it after `.graph`, and the workspace
  completes it from `.st`. The
  [normative contract](../nucleoid.spec.md#interactive-state-listing)
  gives the output, the workspace entry and the spelling.

## Graphviz logic graph output

- [NUC 247](nuc-0247.md) draws the logic graph that `--graph` lists:
  `nucleoid --dot model.nuc` prints it as a Graphviz DOT digraph, alone on
  standard output and in place of the result, so
  `nucleoid --dot model.nuc | dot -Tsvg -o model.svg` renders it. For a
  `model.nuc` that holds `a = 1` and `b = a + 1`, it prints:

  ```dot
  digraph "logic graph" {
    n0 [label="a [variable]"]
    n1 [label="b [variable]"]
    n0 -> n1
  }
  ```

- Each node of the logic graph is a node `n0`, `n1` and so on, in the order
  that `--graph` lists them, labelled with its key and kind as `--graph`
  writes them. Each `updates` relation is a solid edge to the node it
  updates, and each `observes` relation a dashed edge from what is
  observed, so every edge points the way a change flows. `reads`, which
  `--graph` lists as the other side of `updates`, adds no edge.
- `model`, the membership of the model, and an object's entries, such as
  `{...obj:0}`, are not nodes of the logic graph. Each one that a node
  observes is one dashed node, `x0`, `x1` and so on, apart from any node
  with the same text, such as a variable named `model`.
- Labels show the keys exactly. `\` and `"` are escaped as DOT's quoted
  strings need, and a line break as `\n`; a carriage return is written as
  `&#13;`, and an `&` that would start an HTML entity, such as that of
  `&amp;` in a key, as `&amp;`, both of which Graphviz reads back as the
  character. Other text, `&&` included, stays as it is, in UTF-8.
- The digraph prints when `--graph` would print the graph: after a run
  that reaches its end, failed assertions included, for file, `--stdin`
  and `-e` runs alike, with one digraph for all the sources. A run that
  ends in an error, and `--check`, print nothing on standard output, and
  standard error and exit statuses do not change. With `--graph`,
  `--state`, `--json` or `-i`, or without a program, `--dot` is a usage
  error with exit status 2. `--help` lists it after `--json`. The
  [normative contract](../nucleoid.spec.md#graphviz-logic-graph-output)
  gives the format.

## Interactive Graphviz output

- [NUC 248](nuc-0248.md) adds `.dot` to the line REPL and the full-screen
  workspace. It prints the session's logic graph as it is at that moment
  as the Graphviz DOT digraph that
  [`--dot`](#graphviz-logic-graph-output) prints after a run, so a world
  model built input by input can be drawn without leaving the session.
  After `a = 1` and `b = a + 1`, it prints:

  ```dot
  digraph "logic graph" {
    n0 [label="a [variable]"]
    n1 [label="b [variable]"]
    n0 -> n1
  }
  ```

- The line REPL prints the digraph alone on standard output, exactly as
  `--dot` prints it, also while `.json` is on, and with `.graph on` no
  listing follows it. As the first input of the session that
  `nucleoid -i model.nuc` opens, it prints what `nucleoid --dot model.nuc`
  prints, when the run reaches its end.
- The workspace adds one transcript entry that keeps the digraph of the
  moment `.dot` ran, the same text in its text, JSON and table views.
  Control characters other than its line breaks show escaped, such as a
  tab as `\t`, as the workspace's messages show them; every other
  character is that of the digraph that `--dot` prints.
- `.dot` only reads: it is not a step that
  [`.undo`](#interactive-session-undo) takes back or that
  [`.save`](#interactive-session-saving) writes, and the graph it draws
  follows every input, `.load`, `.clear`, `.undo` and `.redo`. It takes
  no argument, so `.dot x` stays an unknown command, and inside a pending
  multi-line block a `.dot` line is block source, as every command line
  is. `.help` lists it after `.state`, and the workspace completes it from
  `.d`. The
  [normative contract](../nucleoid.spec.md#interactive-graphviz-output)
  gives the output, the workspace entry and the spelling.

## JSON fact sources

- [NUC 254](nuc-0254.md) lets the facts of a world model come as the JSON
  that services, sensors and tools write, much as Terraform reads its
  variables from a `.tfvars.json` file. `nucleoid facts.json model.nuc`
  assigns each entry of the object in `facts.json` to the variable of its
  name, in order, and then runs the model on them. A later source changes
  facts the same way: in `nucleoid facts.json model.nuc update.json`, where
  `update.json` holds `{"price": 12}`, the rules follow the new price.
- A source is a JSON object when its text begins with `{`, a string in
  double quotes and `:`, which no program does. A file's name plays no
  part, so files, [`--stdin`](#standard-input-programs) and
  [`-e`](#inline-program-arguments) texts take one alike, in any mix with
  programs, and so does [`.load`](#interactive-file-loading) in a session.
  Every other text, `{}` and `[1, 2]` among them, stays a program, and so
  does everything typed into a session.
- Each entry is a fact like any other, as the statement `NAME = LITERAL`
  states one: the rules follow it, a rule that throws refuses the whole
  source, and an entry replaces a declaration of its name. The values are
  data, never code: `${...}`, `$name` and `{{...}}` in a string stay text,
  and JSON's escapes are decoded. Objects come in as plain objects;
  `rows.map(row -> Item.from(row))` builds an instance from each of `rows`.
  The rules follow each entry before the next one. A program changes several
  facts at once in a [simultaneous update](#simultaneous-updates).
- An entry's name must be one that a program can assign, so
  `{"unit price": 9}` fails with
  `SyntaxError: Cannot assign to 'unit price' (line 1, column 2)`. A text
  that is not one JSON object fails with the reason and the place of its
  first mistake, as in
  `SyntaxError: Invalid JSON: expected ',' or '}' (line 3, column 3)`. Both
  are compile errors: nothing has run when they are reported, and `--check`
  reports them too.
- In a session, [`.undo`](#interactive-session-undo) takes a loaded JSON
  source back as one step, and [`.save`](#interactive-session-saving)
  writes it as the program text of its entries, such as `price = 12`, so a
  saved session replays its facts.
- In the Rust library, `CompiledProgram::from_json` compiles a JSON object,
  `CompiledProgram::to_source` returns the program text that `.save`
  writes, and `Runtime::run_compiled_undoable` runs a compiled program as
  `run_undoable` runs its source. Both [undoable](#undoable-compiled-program-batches-rust-library)
  and [indexed](#indexed-compiled-batch-errors-rust-library) batches can mix
  fact sources and programs. No syntax, option or command is added.
  The [normative contract](../nucleoid.spec.md#json-fact-sources) gives the
  values, the errors, the saved text and the limits.
