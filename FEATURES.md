# Nucleoid Features

What each language feature does, with runnable examples, in roughly the order
the features were added. Each section links the proposal
([NUC](docs/nuc-0000.md)) that introduced it. The
[README](README.md) introduces the language, the
[language reference](docs/README.md) describes it as a whole, and
[nucleoid.spec.md](nucleoid.spec.md) is normative.

`cargo test` runs every `nuc` block on this page as a test named after the bold
claim above it. New proposals add their sections here, not to the README.

## Comments and words

### C-style comments

Hash (`#`) line comments, `//` line comments and non-nesting `/* ... */`
blocks all work in files and both interactive interfaces:

```
total = 12 /* units */ / 2 // half of twelve
# hash comments still work
assert(total, 6)
```

Comments take delimiter priority outside literals, so `//` is a comment, not
an empty regex; write `/(?:)/` for an empty-matching regex (with pattern text
`(?:)`, not an empty string). Strings, template text and nonambiguous regexes
stay literal, and interpolations read comments too. Comments retain newlines
and source positions and cannot join tokens or supply indentation. An
unclosed block reports `SyntaxError: Unterminated block comment` at its
opening slash. Plain input buffers an open block across blank lines until it
closes or EOF. They no longer need the removed `--c-style-comments` flag; see
[NUC 76](docs/nuc-0076.md).

### Is assignments

An assignment can also be written `target is value`, with quotes optional
around a single word:

```
status is OPEN
label is "shipped"
assert([status, label], ["OPEN", "shipped"])
OPEN = "open"
assert(status, "open")
delete OPEN
assert(status, "OPEN")
```

`a is 5`, `o.x is "good"` and `this.total is total * 2` mean their `=`
spellings. A value of one bare word reads the variable, class, function or
built-in of that name when one exists, and otherwise stores its own text, so
`status` above follows `OPEN` while it is defined. `is` comparisons such as
`if status is OPEN:` keep working inside conditions and parentheses. It no
longer needs the removed `--is-assignment` flag, so `a is good` assigns
rather than reading as three statements; see [NUC 93](docs/nuc-0093.md).

### Conditional words

A branch of a conditional `is` value can be a bare word too:

```
ready = false
status is OPEN if ready else WAITING
assert(status, "WAITING")
ready = true
assert(status, "OPEN")
```

`a is A if c else B` and `a is c ? A : B` read each branch that is one bare
word as a word value is read: the variable, class, function or built-in of
that name when one exists, otherwise its own text. Conditions and parenthesized
operands are not words, so `a is (A if c else B)` needs `A` and `B` to be
defined. It no longer needs the removed `--conditional-words` flag; see
[NUC 94](docs/nuc-0094.md).

### Item words

A list item, a dictionary value or a named argument inside an `is` value can
be a bare word too:

```
colors is [RED, GREEN]
pair is {left: RED, right: BLUE}
assert([colors, pair], [["RED", "GREEN"], {"left": "RED", "right": "BLUE"}])
RED = "red"
assert([colors[0], pair.left], ["red", "red"])
```

`colors is [RED, GREEN]`, `glow is {small: DIM, large: BRIGHT}[size]` and
`first is Light(color=RED, parts=[GREEN, GREEN])` read each item, dictionary
value and named argument that is one bare word as a word value is read,
wherever the list, dictionary or call stands in the value, outside function
bodies, comprehension elements, template interpolations and inner
assignments. Keys keep their text, `{A}` still reads the variable `A`, a
parenthesized item such as `[(A)]` is a reference, and a conditional item
such as `[A if c else B]` has word branches. It needs no flag, and `=` keeps
the reference reading, so `colors = [RED, GREEN]` needs `RED` and `GREEN` to
be defined; see [NUC 95](docs/nuc-0095.md).

### At variables

Inside an `is` value, `@name` reads the variable `name`, never the word:

```
a is 1
b is @a + 2
RED = "red"
colors is [@RED, GREEN]
assert([b, colors], [3, ["red", "GREEN"]])
```

`@a` is read exactly as `(a)` is, so `b is @c + 3` raises
`ReferenceError("c is not defined")` while nothing defines `c`, and so does
`b is @c`, where `b is c` would store the word `"c"`. The mark works
wherever an operand begins in an `is` value, outside function bodies,
comprehension elements, template interpolations, inner assignments and
targets, and in the right operand of an `is` comparison, as in
`if state is @OPEN:`. Everywhere else a leading `@` is still a syntax error,
`x@first` is still a version, and `b is @first` still reads as `b` followed
by `is@first`; see [NUC 96](docs/nuc-0096.md).

## Statements, functions and math

The isolated [NUC 47 revision](docs/nuc-0047.md) uses ordinary class headers:
`class Point(x, y)` accepts positional, named and positional-then-named calls.
`Point(y=4, x=3)` binds labels without caller assignments; explicit grouped
assignments retain positional effects. The former star header is removed.
See the [paired reference example](docs/README.md#default-named-constructors).
Ordinary function/method calls retain assignment-expression behavior.

A Nucleoid program is a set of statements that remain true. An assignment is not an instruction that runs once and finishes, it is a relationship the runtime records and maintains.

**An assignment states a relationship, not a result**

```nuc
a = 1
b = a + 2

a = 3

assert(b, 5)
```

`b` is never stale. It is the sum of `a` and `2`, so changing `a` brings it up to date, and the same holds for properties, class-level rules and everything else the reference covers.

**Compound assignments keep their reactive relationships**

```nuc
amount = 10
step = 2
amount += step
assert(amount, 12)
step = 3
assert(amount, 15)
```

The compound operators `+=`, `-=`, `*=`, `/=`, and `%=` are short
spellings of `target = target op (expression)`, not a new mutation mode.
Plain names and dotted paths are supported; old assignment syntax remains
valid. [NUC 13](docs/nuc-0013.md) passed independent per-case evaluation.
The crate is now `2.0.0` because the new public lexer token variants affect
downstream exhaustive Rust matches; existing Nucleoid programs remain valid.

**Empty types need no placeholder body**

```nuc
class Entity
entity1 = Entity()
$Entity.enabled = true
assert(typeof Entity, List)
assert(entity1.enabled, true)
assert(Entity.length, 1)
```

A bare class header is equivalent to an indented pass-only body. Optional
parameters keep their existing binding behavior and do not create properties
automatically. Nonempty bodies and inheritance retain the colon syntax.
[NUC 14](docs/nuc-0014.md) specifies the accepted syntax and its independent
per-case evaluation.

**Parent constructors omit empty call parentheses**

```nuc
class Counter:
    def init():
        this.total = 1

class Counted: Counter
    def init():
        super
        this.total = this.total + 1

counted = Counted()

assert(counted.total, 2)
```

Bare `super` is the zero-argument expression `super()`, running the parent
constructor on the same instance and returning `null`. Calls with arguments
still use `super(arguments...)`. [NUC 16](docs/nuc-0016.md) describes this
candidate shorthand; its proposal status remains Draft.

**Object fields reuse their identifier names**

```nuc
amount = 4
label = "meter"
reading = { amount, label }

assert(reading.amount, 4)
assert(reading.label, "meter")

amount = 6

assert(reading.amount, 6)
```

In this isolated [Draft NUC 17](docs/nuc-0017.md) candidate, an ordinary
identifier field in an object expression is shorthand for `name: name`.
Explicit fields still mix with shorthand; quoted and numeric keys still need
a value. The existing AST, canonical expanded source, scope lookup, dependencies,
snapshots, and transactions are unchanged. This prototype does not change
the accepted language until independent evaluation and caller integration.

**Single input named arrows omit parameter parentheses**

```nuc
def square amount => amount * amount

assert(square(3), 9)
assert(square(4), 16)
```

[NUC 18](docs/nuc-0018.md) specifies parameter-parenthesis omission for named
arrow definitions and methods with exactly one untyped ordinary identifier
parameter. Nullary definitions and calls still use parentheses; the optional
untyped and typed/mixed multiple-parameter arrow spellings are
demonstrated below. `def square(amount) => amount * amount` remains valid.
The body, binding, reactivity, snapshots, receivers and initializer behavior
remain those of [NUC 12](docs/nuc-0012.md).

**Single input block definitions omit parameter parentheses**

```nuc
def square amount =>
    amount * amount

assert(square(3), 9)
assert(square(4), 16)
```

[NUC 19](docs/nuc-0019.md) specifies the same optional single-untyped-identifier
spelling before an indented colon suite, including methods and `init`.
The sole-return example above uses NUC32's equivalent indented arrow;
`def square amount:` or `def square(amount):` with explicit
`return amount * amount` remains valid. The colon must lead to
a real indented body; inline/brace suites, empty and typed/mixed multiple-parameter
block signatures retain their parentheses. The optional untyped multiple-parameter
indented spelling is demonstrated below. Typed single-parameter indented blocks
have the separate optional spelling below. Block returns, parameter binding, live
dependencies and runtime behavior are unchanged.

**Typed single input named arrows omit parameter parentheses**

```nuc
source = 3

def double amount: int => amount * 2

result = double(source)

assert(result, 6)

source = 5

assert(result, 10)
```

[NUC 20](docs/nuc-0020.md) specifies only the immediate
single-identifier typed-arrow header. `def double(amount: int) => amount * 2`
remains valid with identical parameter/type metadata and named return-block
behavior. Annotations retain their existing handling, not new variable lookup
or type enforcement. Typed bare inline/braced blocks and logical header breaks
are not added. The separate NUC29 extension below adds only typed/mixed
multiple-parameter arrows; calls and NUC18/19 spellings are unchanged.

**Numeric clamping keeps values within live bounds**

```nuc
reading = 12
upper = 10

bounded = Math.clamp(reading, 0, upper)

assert(bounded, 10)

reading = 3

assert(bounded, 3)

upper = 2

assert(bounded, 2)
```

[NUC 21](docs/nuc-0021.md) specifies static numeric clamping as the ordered
composition `Math.min(Math.max(value, lower), upper)` with existing numeric
coercion. Reversed bounds yield the upper bound, numeric `NaN` propagates,
and omitted inputs supply numeric `NaN`. Extra argument expressions still run
left to right and participate in the existing undefined gate. The proposal
header records its status; no range-validation error or callable Math method
reference is introduced.

**Numeric interpolation blends live values**

```nuc
start = 0
end = 10
weight = 0.5

mixed = Math.lerp(start, end, weight)

assert(mixed, 5)

end = 20

assert(mixed, 10)

weight = 0.25

assert(mixed, 5)
```

[NUC 22](docs/nuc-0022.md) specifies static `Math.lerp(start, end, weight)`;
its header records its status. After intrinsic numeric conversion, it computes
`end - start`, multiplies by `weight`, then adds `start`, using ordinary ordered
arithmetic without fused operations, endpoint shortcuts or weight clamping.
Negative or greater-than-one weights extrapolate; special values and rounding
follow that exact formula. Omissions supply numeric `NaN`; every supplied
expression runs once left to right, including extras and the existing undefined
gate. Live-null/deferred assignment contexts, shadowing and unsupported Math
method-value reads remain unchanged.

**Unit-interval saturation normalizes live progress**

```nuc
# Unit-interval saturation normalizes live progress

ratio = 0.3
progress = Math.saturate(ratio)

assert(progress, 0.3)

ratio = 1.5

assert(progress, 1)

ratio = -0.5

assert(progress, 0)
```

[NUC 23](docs/nuc-0023.md) specifies static `Math.saturate(value)` as exactly
ordered `Math.clamp(value, 0, 1)` through
the accepted min/max folds, with intrinsic numeric conversion, not host range
validation or endpoint shortcuts. Omission produces numeric `NaN`; extra
expressions still run once left to right and retain reads, effects and the
existing undefined gate. Live-null/deferred handling, rollback, namespace
shadowing and unsupported method-value reads remain unchanged. The normative
contract is [Reactive unit-interval saturation](nucleoid.spec.md#reactive-unit-interval-saturation).

**Typed block definitions preserve live bounded progress**

```nuc
# Typed block definitions preserve live bounded progress

ratio = 0.3

def normalize amount: ArbitraryType =>
    Math.saturate(amount)

progress = normalize(ratio)

assert(progress, 0.3)

ratio = 1.5

assert(progress, 1)

ratio = -0.5

assert(progress, 0)
```

[NUC 24](docs/nuc-0024.md) describes the optional single typed parameter spelling
before a real indented suite. `def normalize(amount: ArbitraryType):` with the
same body remains valid. The immediate name/colon/annotation/colon prefix and
real indent preserve the full parameter metadata and named block AST.
Annotations introduce no lookup or runtime type constraint. Header-line breaks,
inline/braced bare suites and other parameter/type forms are not added; calls,
NUC18/19/20 spellings, block returns and live dependencies are unchanged.

**Logical compound assignments preserve short-circuiting**

```nuc
def fail():
    throw "UNREACHABLE"
enabled = true
enabled ||= fail()
assert(enabled, true)
disabled = false
disabled &&= fail()
assert(disabled, false)
```

[Accepted NUC 26](docs/nuc-0026.md) defines optional `&&=` and `||=`.
They lower exactly to `target = target && (rhs)` and
`target = target || (rhs)`, not JavaScript-style conditional writes.
A standing assignment installs its relationship even when logical evaluation
skips the right operand. Existing `=`, `&&`, `||`, `and`, `or`, and arithmetic
compounds remain supported; snapshots, dependencies and rollback are unchanged.
The public lexer enum additions require a human-owned API semver decision;
this revision changes no project version.

**Named arrows can omit parentheses around multiple parameters**

```nuc
def add left right => left + right
assert(add(2, 3), 5)
def scaled left right factor => (left + right) * factor
assert(scaled(2, 3, 4), 20)
```

[Accepted NUC 27](docs/nuc-0027.md) adds only a complete
comma-separated list of two or more untyped ordinary identifiers immediately
followed by `=>` on the same logical header line, including methods and `init`.
`def add(left, right) => left + right` remains valid and exactly equivalent.
Trailing bare commas, bare inline/braced blocks, defaults,
destructuring, rest parameters and return annotations are not added.
Typed/mixed arrow lists have the separate NUC29 spelling below.
No logical newline, semicolon or comment-induced break is skipped. Calls retain
their parentheses and anonymous arrows retain their existing grammar; the
single-parameter typed and block alternatives above remain unchanged.

**Indented blocks can omit parentheses around multiple parameters**

```nuc
def add left right =>
    left + right
assert(add(2, 3), 5)
```

[NUC 28](docs/nuc-0028.md) adds the optional spelling of
`def add(left, right):` with the same indented body, including methods and `init`.
The complete comma-separated list contains two or more untyped ordinary
identifiers on one logical header line. After the colon require an immediate
newline or indent and a real indent after only normal newline/semicolon layout;
a colon immediately followed by a semicolon does not qualify. Blank/comment
lines before a genuine body keep their existing grammar.
NUC30 separately adds typed/mixed multiple indented headers below; NUC28's
identifier-only forms remain unchanged. Inline/braced bare suites, trailing bare
commas and logical breaks within the header remain unsupported. Parenthesized
forms, arrows, single-parameter guards and calls are unchanged. Block returns,
scope, receivers, live relationships, snapshots and rollback retain the
parenthesized behavior; there is no implicit last-expression return.

**Typed multiple parameter named arrows can omit parentheses**

```nuc
def add left: int, right: int => left + right
assert(add(2, 3), 5)
```

- [NUC 29](docs/nuc-0029.md) adds this optional arrow spelling;
  `def add(left: int, right: int) => left + right` remains
  valid and exactly equivalent, including methods and `init`.
- Require at least two ordinary identifier parameters, with at least one
  existing `: Identifier` annotation for the new typed/mixed forms. Untyped
  multiple lists retain NUC27 behavior; annotations stay metadata, not runtime
  type checks. Mixed lists may annotate any parameter.
- The complete comma-separated header must immediately end in `=>`, without
  logical breaks or skipped separators. NUC29 does not itself add blocks;
  NUC30's separate typed/mixed indented spelling follows below. Bare inline/braced
  suites, trailing bare commas, new parameter/type grammar and call-site omission
  remain unsupported. Single guards and NUC28 untyped blocks are unchanged.
- Binding, named return-block lowering, expression bodies, receivers,
  reactivity, snapshots, graph dependencies and rollback remain unchanged.

**Typed multiple parameter blocks can omit parentheses**

```nuc
def add left: int, right: int =>
    left + right
assert(add(2, 3), 5)
```

- [NUC 30](docs/nuc-0030.md) describes the optional spelling of
  `def add(left: int, right: int):` with the same real indented body, including
  methods and `init`. Mixed headers such as `def add left: int, right:` also
  preserve the complete named block and ordered annotation metadata.
- Require at least two ordinary identifier parameters, with at least one
  existing `: Identifier` annotation for the new forms. Entirely untyped lists
  remain NUC28 behavior; annotations introduce neither lookup nor type checking.
- Scan the complete header without consuming tokens or skipping logical breaks.
  The suite colon must immediately lead to a newline or indent and a real indent
  after only normal newline/semicolon layout; `:;` never qualifies.
  A final untyped parameter's colon belongs to the suite, not an annotation.
- Parenthesized forms, NUC24 single typed blocks, NUC28 untyped blocks, NUC29
  arrows and calls remain unchanged. Bare inline/braced suites, trailing commas,
  new type/parameter grammar and return annotations are not added.
- Block returns, local shadowing, receivers, reactive inputs, live aliases,
  definition snapshots, redefinition and rollback keep the parenthesized
  behavior, with no implicit final-expression return.

**Named source loops can bind it implicitly**

```nuc
class Task
task = Task()
task.done = false
for Task:
    it.done = true
assert(task.done, true)
```

- Accepted [NUC 31](docs/nuc-0031.md) specifies optional `for NAME:` with a
  genuine indented body as exactly `for it of NAME:` with that same body.
  `NAME` is one ordinary identifier; the body binds each visited value to
  local `it`, restoring any outer binding afterward.
- The source is evaluated once: class populations and lists visit only current
  registered typed instances in order. Primitives, null elements and plain
  objects in lists are skipped; this is not general array iteration or a
  standing rule. A named noniterable source raises the existing TypeError.
- The [NUC 51 candidate](docs/nuc-0051.md) additionally accepts String sources
  as scalar snapshots, without changing that object-only List policy.
- The [NUC 127 draft](docs/nuc-0127.md) also permits `for NAME` without its
  colon before that same genuinely indented body. `NAME` is exactly one Rust
  `Identifier`, including contextual names such as `while`, `enum` and `model`.
- Require the immediate identifier and optional colon, then a newline or indent
  and a real indent after only normal newline/semicolon layout. No header-line `;` or `:;`,
  inline/braced/missing-indent or expression-source shorthand is added.
- Explicit `for variable of expression` and `for variable in expression`
  remain valid with their existing arbitrary expressions and colon-required suite forms.
  Two-name entry loops also keep their colon.
  Nested scopes, receivers, returns, snapshots, graphs and rollback are unchanged.

Reasoning stays live too: `why b` explains its dependencies, and `affects a`
reports its downstream impact. Both update when relationships are rewritten,
added, or removed, even if their values stay the same. The implemented stages of
[NUC 11](docs/nuc-0011.md) cover selections, pipelines, and structural subscriptions;
its later stages remain proposals.

**Named arrows can indent a single expression**

```nuc
def square value =>
    value * value
assert(square(4), 16)
```

[NUC 32](docs/nuc-0032.md) specifies an optional genuinely indented expression
after the existing named `=>`. It is exactly the colon suite containing
`return value * value`; existing inline arrows and colon suites remain valid.
It does not add an arbitrary statement suite or an implicit final-statement
return, and nullary definitions still require `()`.
Earlier sole-return block examples above use this equivalent layout where
applicable; existing colon suites, including multi-statement bodies, are
unchanged alternatives.

**Cubic smoothstep keeps input changes live**

```nuc
value = 0.25
unit = Math.saturate(value)
eased = Math.smoothstep(0, 1, value)
assert(unit, 0.25)
assert(eased, 0.15625)
value = 0.75
assert(eased, 0.84375)
```

- [Accepted NUC 33](docs/nuc-0033.md) defines static
  `Math.smoothstep(lower, upper, value)`, with bounds before the value.
- The independent `unit` control remains live; the intrinsic normalizes and
  clamps before applying the ordered cubic, retaining existing special-value,
  deferred-read and transactional behavior.

**Indented else suites keep live inputs concise**

```nuc
enabled = false
raw = 2
if enabled:
    display = raw
else
    display = raw + 1
assert(display, 3)
enabled = true
assert(display, 2)
raw = 5
assert(display, 5)
```

- Accepted [NUC 34](docs/nuc-0034.md) permits this optional final-`else` spelling
  only before a real indented body. `else:` remains valid and equivalent.
- This legacy control deliberately retains its condition colon.
  [NUC 49](docs/nuc-0049.md) also permits omission for genuine-indented
  `if`/`else if` suites; inline, semicolon-separated and braced alternatives
  still require their accepted colons, except after a branch that `then`
  opens, as [If-then-else statements and expressions](#if-then-else-statements-and-expressions)
  shows. A header-line semicolon cannot qualify.
- Nested branch association, live inputs, scope, returns and rollback are
  unchanged. Strings and comments containing `else:` are not rewritten.

**Quintic smootherstep keeps input changes live**

```nuc
value = 0.25
unit = Math.saturate(value)
eased = Math.smootherstep(0, 1, value)
assert(unit, 0.25)
assert(eased, 0.103515625)
value = 0.75
assert(eased, 0.896484375)
```

- Accepted [NUC 35](docs/nuc-0035.md) adds static
  `Math.smootherstep(lower, upper, value)` beside unchanged cubic
  `Math.smoothstep`. The independent `unit` control remains live.
- Normalize and clamp before the exactly ordered quintic; do not clamp its
  result, which can round beyond the unit interval. Existing numeric coercion,
  special values, deferred reads, argument effects and rollback are preserved.

**Floor fractional parts keep negative inputs live**

```nuc
value = -1.25
whole = Math.floor(value)
fraction = Math.fract(value)
assert(whole, -2)
assert(fraction, 0.75)
value = 3.5
assert(fraction, 0.5)
```

- Accepted [NUC 36](docs/nuc-0036.md) adds static `Math.fract(value)` as
  intrinsic numeric conversion followed by floor and subtraction, retaining
  the independent `whole` control and accepted floor-subtraction spelling.
- Negative fractions subtract floor, not truncation. Tiny negative inputs can
  round to exactly one, so the result is not promised strictly in `[0, 1)`.
  Numeric coercion, ignored-extra effects/reads, deferral and rollback remain.

**Named arrow parameters can omit every comma**

```nuc
def add left right => left + right
assert(add(2, 3), 5)
def scaled left right factor => (left + right) * factor
assert(scaled(2, 3, 4), 20)
```

- [NUC 37](docs/nuc-0037.md) adds optional all-comma-free
  bare named arrows with at least two untyped ordinary identifiers on one
  logical header line. The comma-bearing and parenthesized forms remain
  valid. Typed/mixed lists still need commas; the separate NUC40 below
  adds the wholly untyped, genuinely indented colon-suite counterpart.

**Inverse interpolation keeps live inputs unclamped**

```nuc
start = 0
end = 8
sample = 2
weight = Math.inverseLerp(start, end, sample)
assert(weight, 0.25)
sample = 12
assert(weight, 1.5)
end = 16
assert(weight, 0.75)
```

- Accepted [NUC 38](docs/nuc-0038.md) adds only static
  `Math.inverseLerp(start, end, value)`, the unclamped ordered composition
  `(value - start) / (end - start)` with intrinsic numeric conversion.
- Descending ranges and results outside `[0, 1]` are intentional. Equal
  endpoints, nonfinite values and span overflow follow separate subtraction,
  subtraction and division, without endpoint shortcuts or scaling.
- The accepted arithmetic spelling remains available. Ignored-extra reads,
  effects, strict failures, live-null deferral and rollback remain unchanged;
  the authoritative [contract](nucleoid.spec.md#reactive-inverse-interpolation)
  defines the complete numeric and compatibility rules.

**Range remapping keeps live values unclamped**

```nuc
start = 0
end = 8
targetStart = 0
targetEnd = 100
sample = 2
mapped = Math.remap(start, end, targetStart, targetEnd, sample)
assert(mapped, 25)
sample = 12
assert(mapped, 150)
end = 16
assert(mapped, 75)
```

- Accepted [NUC 39](docs/nuc-0039.md) adds only static
  `Math.remap(start, end, targetStart, targetEnd, value)`, the unclamped numeric
  composition of accepted inverse interpolation and interpolation.
- Keep six separate ordered operations, with no rescaling, range ordering,
  endpoint shortcuts or fused arithmetic. Both ranges may descend.
- The accepted nested spelling remains available. Its target arguments run
  before inner source arguments; the new call instead evaluates its listed
  five arguments left to right. Pure-read paired cases preserve behavior.
- Ignored-extra effects/reads, live-null deferral and rollback use unchanged
  machinery; the authoritative
  [contract](nucleoid.spec.md#reactive-range-remapping) gives the full rules.

**Indented blocks can omit every parameter comma**

```nuc
def add left right:
    return left + right
left = 2
right = 3
total = add(left, right)
assert(total, 5)
left = 5
assert(total, 8)
```

- [NUC 40](docs/nuc-0040.md) adds only the optional complete
  `def add left right:` header before a real indented statement suite.
  `def add left, right:` and `def add(left, right):` with the same body
  remain valid and equivalent.
- Require at least two wholly untyped ordinary identifiers and omit all
  parameter commas or none. The final colon and real indentation are required;
  typed/mixed lists, inline/braced bare suites, calls and anonymous functions
  do not gain comma omission. Explicit, bare and absent returns are unchanged.
- The authoritative [contract](nucleoid.spec.md#comma-free-bare-indented-blocks)
  keeps all accepted syntax, body punctuation, live dependencies and rollback.

## Reactive flat mapping

**Flat mapping produces zero or many results per input**

```nuc
numbers = [1, 2, 3]
def copies(value):
    if value > 1:
        return [value, value * 10]
    return []
expanded = numbers.flatMap(copies)
assert(expanded, [2, 20, 3, 30])
assert(numbers, [1, 2, 3])
numbers.push(4)
assert(expanded, [2, 20, 3, 30, 4, 40])
```

- Accepted [NUC 41](docs/nuc-0041.md) provides one read-only
  `flatMap(callback)` query for lists and class populations.
- Each snapshotted item invokes the callback once, in order, with one argument.
  A returned list contributes one level of items; other values contribute
  one item. Order, duplicates and live object/function identities remain.
- Callback validation, eager supplied arguments (including extras), real
  null/deferred reads, dependencies and transactional errors use existing
  machinery. Functions and properties named `flatMap` remain ordinary names.
- Existing `map`, `reduce` and `concat` stay supported. See the
  [authoritative contract](nucleoid.spec.md#reactive-flat-mapping) for snapshot
  timing and the distinction between returning null and actually reading it.

## Reactive literal string replacement

**Literal replacements normalize every occurrence**

```nuc
source = "todo:one|todo:two|todo:one"
normalized = source.replaceAll("todo:", "")
assert(normalized, "one|two|one")
source = "todo:three"
assert(normalized, "three")
assert(source, "todo:three")
```

- Accepted [NUC 42](docs/nuc-0042.md) adds a read-only string-instance
  `replaceAll(search, replacement)` for literal, non-overlapping matches.
- Replacement text is literal too; empty search inserts at Unicode scalar
  boundaries, including both ends (one boundary for an empty receiver).
- Inputs retain ordinary reactive reads, snapshots, argument evaluation and
  transactional errors. Existing first-only `replace` and split/join recipes
  remain valid. See the [root contract](nucleoid.spec.md#reactive-literal-string-replacement).

## Direct conditional alternatives

**Conditional alternatives omit the second keyword**

```nuc
def label(state):
    if state == "done"
        return "archive"
    else state == "ready"
        return "send"
    else:
        return "wait"
state = "ready"
result = label(state)
assert(result, "send")
state = "done"
assert(result, "archive")
state = "queued"
assert(result, "wait")
```

- [NUC 43](docs/nuc-0043.md) optionally omits the second `if` only
  before a complete condition with a genuine indented body.
  `elif condition:` is the same optional spelling through the existing
  `elif` alias for `else`.
- [NUC 49](docs/nuc-0049.md) additionally makes the header colon optional
  for initial `if`, explicit `else if`/`elif if`, and these direct alternatives,
  only before a genuine indented suite. The CLI recognizes initial colon-free
  headers and autoindents without treating literal/comment punctuation as syntax.
- Explicit `else if` remains supported, including inline/braced bodies.
  Final `else:`/`elif:` and genuine-indented colon-free final alternatives
  retain their unconditional meaning. No standalone or inline direct
  conditional alternative is added.
- Parsing lowers to the same nested conditional, keeping first-match
  evaluation, live dependencies, scopes, returns and rollback unchanged.
  See the [root contract](nucleoid.spec.md#colon-free-indented-conditional-suites).

## Comma-free explicit object properties

**Explicit object fields omit redundant commas**

```nuc
# Explicit object fields omit redundant commas

name = "sensor"
reading = 4
record = {name: name reading: reading unit: "C"}
assert(record.name, "sensor")
assert(record.reading, 4)
reading = 9
assert(record.reading, 9)
```

- [NUC 44](docs/nuc-0044.md) permits the next explicit
  string, identifier or numeric key followed immediately by `:` after the
  preceding value has been fully parsed. Existing commas retain priority.
- Comma-bearing forms remain valid; shorthand, lists, calls, parameters and
  block syntax do not gain general comma omission. Canonical records still
  render with quoted keys and commas.
- Live dependencies, aliases, snapshots, class receivers and transaction
  behavior remain unchanged. See the
  [root contract](nucleoid.spec.md#comma-free-explicit-object-properties).
- The [number-led spelling](#colon-free-number-led-object-values)
  extends the post-value guard only after all original whole-input parses
  fail; it does not change the ordinary value expression's priority.

## Colon-led assertion statements (Accepted NUC 45)

**Assertions have a compact statement spelling**

```nuc
# Assertions have a compact statement spelling

status = "ready"
record = {status: status}
assert: record.status, "ready"
status = "sent"
assert: record.status, "sent"
```

- Accepted [NUC 45](docs/nuc-0045.md) adds an optional statement spelling
  for the existing two-argument `assert(actual, expected)` helper.
- The old call syntax remains supported, including expression uses.
  This is an equality check, not a truthiness assertion or generic bare call.
- Both forms use the same AST, evaluation order, failure collection,
  counters, transactions and exclusion from program results and model nodes.
  See the [root contract](nucleoid.spec.md#colon-led-assertion-statements).

## Colon-free indented exception suites (Accepted NUC 46)

**Indented error recovery omits redundant colons**

```nuc
# Indented error recovery omits redundant colons

quantity = 3
total = quantity * 2
try
    quantity = 5
    throw "CANCEL"
catch error
    assert(error, "CANCEL")
assert(quantity, 3)
assert(total, 6)
```

- Accepted [NUC 46](docs/nuc-0046.md) permits either exception-suite colon to
  be omitted only when its complete existing header has a real indented body.
  `try:` and `catch error:` with the same bodies remain valid and equivalent.
- Default `catch`, named `catch issue` and parenthesized `catch(issue)`
  keep the existing bindings. Inline/braced suites still require their colons.
- The native REPL buffers a complete lexical bare `try` header through its
  catch until blank-line commit or EOF, including trailing header comments.
- Recovery uses the same transactional rollback and live dependency model,
  not a new error API, scope or continuation rule. See the
  [root contract](nucleoid.spec.md#colon-free-indented-exception-suites).

**Degree to radian conversion follows live inputs**

```nuc
degrees = 180
radians = Math.toRadians(degrees)
assert(radians, Math.PI)
degrees = 90
assert(radians, Math.PI / 2)
```

- The [NUC 50 candidate](docs/nuc-0050.md) adds only static
  `Math.toRadians(value)`, retaining the accepted `value * (Math.PI / 180)`
  arithmetic. Intrinsic conversion multiplies by the separately computed
  `f64` factor `PI / 180.0`, not by PI before division.
- Supplied expressions, including ignored extras, retain left-to-right
  evaluation, reactive reads, errors and the existing supplied-Undefined gate.
  See the [root contract](nucleoid.spec.md#reactive-degree-to-radian-conversion).

- [NUC 142](docs/nuc-0142.md) adds native static `Math.copySign(value, sign)`.
  Intrinsic first-two-value conversion copies the non-NaN sign bit without
  changing magnitude bits, including signed zeros, subnormals and infinities.
  A NaN or omitted sign yields numeric NaN; NaN payload/sign bits are not
  promised. Ignored extras retain eager reads, effects and strict errors;
  any top-level Undefined still gates the call before conversion. Live-null
  deferral, shadowing, class rules and rollback remain unchanged. No aliases,
  receiver methods or syntax are added. See the
  [root contract](nucleoid.spec.md#reactive-sign-copying).

- [NUC 143](docs/nuc-0143.md) adds only native static
  `Math.square(value)`: intrinsically convert the first value, then compute
  exactly `first * first` with ordinary multiplication, not exponentiation.
  Either zero sign squares to positive zero; overflow, underflow, infinities
  and NaN classification retain multiplication's behavior. Extras still
  evaluate once left to right with effects, strict errors and subscriptions;
  any supplied top-level Undefined gates the call before conversion.
  Omission gives numeric NaN. Live/parameter-null deferral, shadowing,
  native method-value reads and existing rollback remain unchanged.
  See the [root contract](nucleoid.spec.md#reactive-squaring) and
  [argument-dependency case](docs/README.md#reactive-squaring-argument-dependencies).

- The [NUC 146 candidate](docs/nuc-0146.md) adds native static
  `Math.cube(value)`: intrinsically convert the first value, square it, then
  multiply by that same value, using two separate ordinary multiplications.
  Ordered rounding, negative zero, signed underflow, overflow and nonfinite
  classification follow those operations, not a universal `** 3` alias.
  All arguments evaluate once left to right; ignored extras retain effects,
  strict errors and subscriptions without conversion. The supplied
  top-level-Undefined gate, live/parameter-null deferral, shadowing, captures
  and transaction behavior remain unchanged. No aliases or syntax are added.
  See the [root contract](nucleoid.spec.md#reactive-cubing) and
  [argument-dependency case](docs/README.md#reactive-cubing-argument-dependencies).

## String iteration

**String iteration reads characters directly**

```nuc
word = "NUC"
letters = []
for character of word:
    letters.push(character)
assert(letters, ["N", "U", "C"])
```

- The [NUC 51 candidate](docs/nuc-0051.md) extends the existing `of`, `in`
  and named-source implicit-`it` loops to Strings, without new syntax.
- Evaluate the source once and snapshot one String per Unicode scalar in
  source order; an empty String runs no body. Bodies remain one-shot and
  imperative, with ordinary scopes, receivers, returns and rollback.
- This is not byte, UTF-16 or grapheme traversal and does not normalize text.
  Primitive lists still skip their entries; split/map expressions remain
  available but return different intermediate values. See the
  [root contract](nucleoid.spec.md#string-iteration).

## Read-only state versions

**Named state versions read earlier variable values**

```nuc
name = "Can"
name = "Daphne"
firstName = name@first
lastName = name@last
previousName = name@previous
assert(firstName, "Can")
assert(lastName, "Daphne")
assert(previousName, "Can")
```

- [NUC 53](docs/nuc-0053.md) defines automatic retention of actual
  changes to variable and object-property storage, including reactive updates.
  `@0` is the first version; `@first`, `@last` and `@previous` select literal
  positions without mirror lists. Equal writes add nothing.
- Selectors are read-only, oldest-first and never negative. Histories persist
  until deletion/clear and roll back with state. Returned objects keep normal
  identity semantics, not deep snapshots. Ordinary fields named `first`,
  `last` and `previous`, negative list indexes and `.value` remain unchanged.
  See the [root contract](nucleoid.spec.md#read-only-state-versions).

## Literal parameter defaults

**Literal defaults fill omitted trailing arguments**

```nuc
def total(quantity, unit = 5) => quantity * unit
one = total(1)
two = total(2)
three = total(3)
assert(one, 5)
assert(two, 10)
assert(three, 15)
```

- Parenthesized user-defined signatures may supply immutable scalar literals
  for absent arguments. Explicit null/falsy arguments are not replaced;
  annotations and bare signatures keep their existing behavior.
- Defaults are finite signed numbers, quoted Strings, Booleans or null, not
  expressions or shared mutable values. See the
  [root contract](nucleoid.spec.md#literal-parameter-defaults).

## Class-level state version anchors

**Class conditionals shift each instance from its first recorded coordinates**

```nuc
class Obj(x: int, y: int, orientation: int):
    this.x = x
    this.y = y
    this.orientation = orientation
if $Obj.orientation == 180:
    $Obj.tag = "l4214"
    $Obj.x = $Obj.x@first - 1
    $Obj.y = $Obj.y@first - 1
first = Obj(10, 20, 180)
second = Obj(30, 40, 180)
assert([first.x, first.y, first.tag], [9, 19, "l4214"])
assert([second.x, second.y, second.tag], [29, 39, "l4214"])
first.orientation = 0
first.orientation = 180
assert([first.x, first.y], [9, 19])
assert([first.x@0, second.x@first], [10, 30])
```

- Draft NUC 55 extends accepted NUC53 histories to stable class self-anchors:
  `@first` means the instance/property slot's first recorded value, not the
  value when its rule activates. `@0` is the same anchor.
- Ordinary class property rules can use fixed self-history too. Missing
  fixed self-entries wait for actual input. Moving `@last`/`@previous` reads
  retain accepted imperative conditional effects; direct moving self-rules
  still raise Circular Dependency. Histories stay read-only, slot-owned and
  transactional. See the root
  `nucleoid.spec.md` **Class-level state version anchors** contract.
- With [NUC 85](docs/nuc-0085.md), a class rule may also read another
  property of its own receiver at a fixed position, so
  `$Box.width = $Box.height@first` with `$Box.height = $Box.width@first`
  swaps each box's first recorded values. Such a cycle stands only when every
  read on it is fixed; a live or moving read still raises Circular
  Dependency. Fixed reads stay tracked through deletion and recreation. See
  **Fixed cross-property class anchors** in `nucleoid.spec.md`.

**Reactive base two powers**

```nuc
level = 2
multiplier = Math.exp2(level)
assert(multiplier, 4)
level = 5
assert(multiplier, 32)
```

- Accepted [NUC 56](docs/nuc-0056.md) names `Math.exp2(value)` while retaining
  the exact accepted `Math.pow(2, value)` numeric operation and reactive call
  behavior. Ordinary `Math.pow` remains supported.
- The [NUC 100 candidate](docs/nuc-0100.md) adds unshadowed static
  `Math.cot(value)`, exactly the existing `1 / Math.tan(value)` in radians:
  intrinsic conversion, tangent, then reciprocal with the same rounding.
  Missing-first NaN, signed-zero infinities, ignored-extra evaluation and
  dependencies, live-null/parameter deferral, shadowing and rollback retain
  Math's existing behavior. It adds no syntax or callable method reference.
  See the [contract](nucleoid.spec.md#reactive-cotangent) and
  [reactive direction example](docs/examples.md#reactive-cotangent).
- The [NUC 141](docs/nuc-0141.md) names only native static
  `Math.csc(value)`, exactly the accepted reciprocal of sine in radians.
  Intrinsic conversion, rounded sine and reciprocal stay in that order;
  zero signs retain signed infinities, and PI uses the actual rounded sine.
  Eager extras, the supplied-Undefined gate, live-null/parameter deferral,
  dependency subscriptions, shadowing and rollback remain unchanged.
  See the [contract](nucleoid.spec.md#reactive-cosecant) and
  [argument-dependency case](docs/README.md#reactive-cosecant-argument-dependencies).

**Thin arrows and lambdas spell the same callbacks**

```nuc
limit = 2
items = [1, 2, 3]
over = items.filter(item -> item > limit)
under = items.filter(lambda item: item <= limit)
assert(over, [3])
assert(under, [1, 2])
limit = 1
assert(over, [2, 3])
assert(under, [1])
```

- [NUC 57](docs/nuc-0057.md) accepts `->` wherever `=>` is accepted, including
  named `def` headers, and Python-style `lambda first, second: expression` as
  exactly `(first, second) => (expression)`. `=>` stays canonical, and
  `lambda` is still an ordinary name wherever accepted syntax owns its colon.

## Operator functions

**Operator functions sort numbers and fold live lists**

```nuc
scores = [12, 9, 100]
assert(scores.sort(), [100, 12, 9])
assert(scores.sort((-)), [9, 12, 100])
stock = [40, 5, 12]
left = stock.reduce((-))
stock.push(3)
assert([stock, left], [[40, 5, 12, 3], 20])
```

- [NUC 243](docs/nuc-0243.md) writes a binary operator alone in
  parentheses as the two-parameter function that applies it: `(-)` is
  `(a, b) -> a - b`, so `scores.sort((-))` orders numbers rather than their
  string forms, and `stock.reduce((-))` keeps folding the live list from
  its first item. The operators are `+`, `-`, `*`, `%`, `**`, `==`, `!=`,
  `===`, `!==`, `<`, `<=`, `>`, `>=`, `&&`, `||` and `??`; see the
  [contract](nucleoid.spec.md#parenthesized-operator-functions).

## Conditional expressions

**Conditional expressions pick live values in either spelling**

```nuc
price = 120
shipping = 0 if price > 100 else 5
label = price > 100 ? "free shipping" : "standard"
assert(shipping, 0)
assert(label, "free shipping")
price = 40
assert(shipping, 5)
assert(label, "standard")
```

- [NUC 59](docs/nuc-0059.md) adds `condition ? consequent : alternate`
  and Python's `consequent if condition else alternate`. Both build one
  expression that evaluates its condition once and then only the selected
  branch, so a falsy consequent such as `0` works where
  `price > 100 && 0 || 5` would always give `5`.
- The declarations stay live and switch branches when the condition changes.
  `if` statements, including one written after an expression on the same
  line, keep their accepted readings. See the
  [root contract](nucleoid.spec.md#conditional-expressions).

## Conditional list items and object entries

**Conditional items and entries come and go with their conditions**

```nuc
door = "open"
temp = 18
alerts = ["door open" if door == "open", "cold" if temp < 15]
heating = {target: 21, boost: 3 if temp < 15}
assert: alerts, ["door open"]
assert: heating, {target: 21}
temp = 12
door = "closed"
[alerts, heating]
# return: [["cold"],{"boost":3,"target":21}]
```

- [NUC 222](docs/nuc-0222.md) lets a list item `VALUE if CONDITION` and an
  object entry `KEY: VALUE if CONDITION`, written without `else`, belong to
  their literal only while the condition holds. A left-out member leaves no
  item, no key and no hole, and its value is not evaluated. Another member
  stands beside it in the same literal: a lone `[x if c]` keeps its error,
  and `c ? [x] : []` spells it.
- The declarations stay live: members come and go in their written order as
  their conditions change, where `c ? [a, b] : [a]` would repeat the other
  members for every combination of conditions. `VALUE if CONDITION else
  OTHER` stays a conditional expression. See the
  [root contract](nucleoid.spec.md#conditional-list-items-and-object-entries).

## Nullish coalescing

**Nullish coalescing defaults unknown values and keeps zero**

```nuc
price = null
shown = price ?? "TBD"
discount = 0
rate = discount ?? 10
assert(shown, "TBD")
assert(rate, 0)
price = 12
assert(shown, 12)
```

- [NUC 60](docs/nuc-0060.md) adds `left ?? right`, which yields `left` unless
  it is null and otherwise its default. `price ?? "TBD"` stays live, and
  `discount ?? 10` keeps a real `0` where `discount || 10` would give `10`.
- A null read inside `left` no longer settles the declaration to `null`, as it
  does for `price || "TBD"`, so `??` is the expression-level way to default an
  unknown value. See the
  [root contract](nucleoid.spec.md#nullish-coalescing).

## Nil as null

**A nil token keeps a Go-style sign-in check and its default live**

```nuc
token = nil
if token != nil:
    state = "signed in"
else:
    state = "guest"
user = token ?? "anonymous"
assert([state, user, typeof nil], ["guest", "anonymous", "null"])
token = "ada"
[state, user]
# return: ["signed in","ada"]
```

- [NUC 237](docs/nuc-0237.md) reads `nil`, which Ruby, Go, Swift and Lua
  write for the absent value, as `null`, as Nucleoid already reads `None`
  and `undefined`. It stays a name, so a variable, parameter, class or
  function named `nil` keeps its reading, and only reads that raised
  `ReferenceError("nil is not defined")` change.
- `state` and `user` follow `token` once it arrives: the standing `if`
  takes its other branch and `??` stops defaulting. Parameter defaults and
  enum member values take `nil` as the literal `null`, as in
  `def greet(name, title = nil)`, while `x is nil` keeps the word `"nil"`.
  See the [root contract](nucleoid.spec.md#nil-as-null).

## Abbreviated combined comparisons

**Abbreviated comparisons let a vending machine accept genuine coins**

```nuc
class Coin
dime = Coin(grams=2.27)
slug = Coin(grams=3.1)
genuine = coin => coin.grams >= 2.2 and <= 2.35 or >= 5.6 and <= 5.75
accepted = Coin.filter(genuine)
assert: [genuine(dime), genuine(slug), accepted], [true, false, [dime]]
slug.grams = 5.67
[genuine(slug), accepted.length]
# return: [true,2]
```

- [NUC 241](docs/nuc-0241.md) lets a comparison after `and`, `or`, `&&`
  or `||` leave out its left operand when the comparison written last
  before it has the same one, as COBOL's abbreviated combined conditions
  do: `coin.grams >= 2.2 and <= 2.35` is
  `coin.grams >= 2.2 and coin.grams <= 2.35`.
- Each abbreviation continues the comparison written last, so the second
  weight window goes on from `coin.grams` after `or`. The parser builds
  the written-out comparisons, so `accepted` follows the slug's new
  weight. See the
  [root contract](nucleoid.spec.md#abbreviated-combined-comparisons).

## Instance list ranges and list queries

**Instance lists slice like lists and answer live queries**

```nuc
class Task(title):
    this.title = title
plan = Task("plan")
build = Task("build")
recent = Task[-1:]
newest = Task.at(-1).title
assert(recent, [build])
ship = Task("ship")
assert(recent, [ship])
assert(newest, "ship")
assert(Task.list(), [plan, build, ship])
assert(Task.findLastIndex(task => task.title.length == 4), 2)
```

- [NUC 61](docs/nuc-0061.md) lets a class's instance list take list ranges,
  such as `Task[-1:]` and `Task[:]`, and lists every instance with
  `Task.list()` or `Task.all()`. Each stays live as instances are created.
- Lists and instance lists gain JavaScript's `at`, `lastIndexOf`, `findIndex`,
  `findLast` and `findLastIndex` beside the existing `includes`, `indexOf`,
  `concat` and `slice`. All of them are read-only queries that follow the
  list, the population and what their callbacks read. See the
  [root contract](nucleoid.spec.md#instance-list-ranges-and-list-queries).

## Reactive rightmost substring search

**Find the final separator in a routing topic**

```nuc
topic = "local::tasks::open"
cut = topic.lastIndexOf("::")
leaf = topic[cut + 2:]
assert(cut, 12)
assert(leaf, "open")
topic = "archive::closed"
assert(cut, 7)
assert(leaf, "closed")
topic = "draft::"
assert(cut, 5)
assert(leaf, "")
1
# return: 1
```

- Each topic here contains `::`. The last separator starts at `cut`;
  skipping its two characters gives the leaf, even when the leaf is empty.
  Both declarations follow edits to `topic`.
- `lastIndexOf` counts Unicode scalar values and returns `-1` for a
  missing separator. Matches can overlap: `"ababa".lastIndexOf("aba")`
  is `2`. See [NUC 272](docs/nuc-0272.md) and the
  [root contract](nucleoid.spec.md#reactive-rightmost-substring-search).

## Reactive literal substring counts

**Count the placeholders a template will replace**

```nuc
letter = "Dear [name], your table is ready. See you soon, [name]!"
slot = "[name]"
blanks = letter.countMatches(slot)
assert(blanks, 2)
slot = "[table]"
assert(blanks, 0)
letter = "[name], [table] is ready."
assert(blanks, 1)
assert(letter.replaceAll(slot, "table 4"), "[name], table 4 is ready.")
blanks
# return: 1
```

- `blanks` tells how many places `replaceAll` would fill, before anything is
  filled. It follows edits to the letter and to the slot. The brackets are
  plain text, not a pattern.
- `countMatches` goes from left to right without overlap:
  `"aaaaa".countMatches("aa")` is `2`. An empty needle matches at every
  Unicode scalar boundary, both ends included, and gives `text.length + 1`.
  See [NUC 275](docs/nuc-0275.md) and the
  [root contract](nucleoid.spec.md#reactive-literal-substring-counts).

## Quantifiers

**Quantifiers keep claims about every instance live**

```nuc
class Task(skill):
    this.skill = skill
class Worker(skill):
    this.skill = skill
Task("rust")
Task("docs")
Worker("rust")
covered = all t in Task: any w in Worker: w.skill == t.skill
assert(covered, false)
Worker("docs")
assert(covered, true)
```

- [NUC 62](docs/nuc-0062.md) adds `all NAME in COLLECTION: CONDITION` and
  `any NAME in COLLECTION: CONDITION`. They quantify over class instances,
  lists and reasoning selections, and they nest, because a condition reads
  the binders around it.
- `covered` is a live declaration: it re-evaluates when a task or a worker is
  created or a skill changes. Everywhere else `all` and `any` stay ordinary
  names. See the [root contract](nucleoid.spec.md#quantifiers).

## Exponentiation

**Exponentiation keeps compound growth live**

```nuc
rate = 0.5
years = 2
balance = 100 * (1 + rate) ** years
assert(balance, 225)
years = 3
assert(balance, 337.5)
rate = 1
assert(balance, 800)
```

- [NUC 64](docs/nuc-0064.md) adds `base ** exponent` and its compound
  assignment `target **= exponent`. `a ** b` gives exactly `Math.pow(a, b)`,
  binds tighter than `*` and groups to the right, so `2 ** 3 ** 2` is `512`.
- `balance` is a live declaration: it re-evaluates when `rate` or `years`
  changes. As in Python, `-x ** 2` means `-(x ** 2)`; write `(-x) ** 2` to
  raise a negative base. See the
  [root contract](nucleoid.spec.md#exponentiation).

## Member compound assignment

**Member compound assignment updates a value through its own members**

```nuc
user = {name: " ada ", email: "  Ada@Example.COM "}
domain = user.email.split("@")[1]
assert: [user.name, domain], [" ada ", "Example.COM "]
user.name .= trim()
user.email .= trim().toLowerCase()
[user.name, user.email, domain]
# return: ["ada","ada@example.com","example.com"]
```

- [NUC 240](docs/nuc-0240.md) adds member compound assignment,
  `target .= chain`, the mutating method call of Raku: `user.name .= trim()`
  is `user.name = user.name.trim()`, so the target is written once. The
  chain after `.=` starts with a property name and goes on with any
  members, calls, subscripts and picks, as after a written `.`.
- The update is the written-out assignment, so it keeps every relationship:
  `domain`, which reads `user.email`, follows the cleaned address. Targets
  are those of `+=`, and the update renders, explains and rolls back as its
  written-out form does. See the
  [root contract](nucleoid.spec.md#member-compound-assignment).

## Reactive common divisors and multiples

**Math.lcm and Math.gcd keep a sum of fractions in lowest terms**

```nuc
x = 6
y = 3
den = Math.lcm(x, y)
num = den / x + den / y
unit = Math.gcd(num, den)
sum = [num / unit, den / unit]
assert: [den, sum], [6, [1, 2]]
y = 4
[den, sum]
# return: [12,[5,12]]
```

- [NUC 233](docs/nuc-0233.md) adds `Math.gcd(value, ...)` and
  `Math.lcm(value, ...)`, the greatest common divisor and the least common
  multiple of any number of integers, as Python's `math.gcd` and
  `math.lcm` compute them. Signs do not matter, `Math.gcd()` is `0`,
  `Math.lcm()` is `1`, and a NaN, infinite or fractional argument gives
  NaN.
- `x` and `y` are the denominators of `1/x + 1/y`. `den` is their least
  common denominator, `num` the numerator over it and `unit` the common
  factor that reduces the sum, so `sum` holds the reduced numerator and
  denominator. Both follow `x` and `y`: 1/6 + 1/3 is 1/2 over a common
  denominator of 6, and 1/6 + 1/4 is 5/12 over 12. See the
  [root contract](nucleoid.spec.md#reactive-common-divisors-and-multiples).

## Reactive hyperbolic functions

**Math.cosh keeps the sag of a hanging cable live**

```nuc
span = 100
a = 30
sag = Math.round(a * Math.cosh(span / 2 / a) - a)
assert: sag, 52
span = 120
sag
# return: 83
```

- [NUC 236](docs/nuc-0236.md) adds `Math.sinh(value)`, `Math.cosh(value)`
  and `Math.tanh(value)`, the hyperbolic sine, cosine and tangent, and
  their inverses `Math.asinh(value)`, `Math.acosh(value)` and
  `Math.atanh(value)`, as JavaScript's `Math` and Python's `math` name
  them. `Math.acosh` is NaN below `1` and `Math.atanh` outside `-1` to
  `1`, `Math.atanh(1)` is `Infinity`, and `Math.sinh` and `Math.cosh`
  reach `Infinity` once the argument passes about `710.48`.
- A cable hanging between two supports at the same height takes the shape
  of a catenary, `a * Math.cosh(x / a)`, where `a` is its horizontal
  tension divided by its weight per unit of length. Its sag at mid-span
  is `a * Math.cosh(span / 2 / a) - a`: 52 for a span of 100, and 83 once
  `span` grows to 120. See the
  [root contract](nucleoid.spec.md#reactive-hyperbolic-functions).

## Reactive floored modulo

**Math.floorMod keeps a compass course within one turn**

```nuc
heading = 88.8
turn = -725.3
course = Math.floorMod(heading + turn, 360)
assert: course, 83.5
turn = 45
course
# return: 133.8
```

- [NUC 246](docs/nuc-0246.md) adds `Math.floorMod(dividend, divisor)`, the
  floored modulo, as Python's `%`, Java's `Math.floorMod` and Kotlin's
  `mod` compute it: a nonzero result has the sign of the divisor, so
  `Math.floorMod(-1, 3)` is `2`, while `-1 % 3` keeps the sign of the
  dividend and is `-1`. A zero divisor gives NaN.
- Turning 725.3 degrees to port from a heading of 88.8 passes two full
  turns and leaves a course of 83.5, never a negative bearing; turning 45
  degrees to starboard instead gives 133.8. See the
  [root contract](nucleoid.spec.md#reactive-floored-modulo).

## Reactive logarithms and exponentials near zero

**Math.expm1 keeps small changes visible on a large amount**

```nuc
amount = 1e21
rate = 1e-20
change = Math.round(amount * Math.expm1(rate))
assert(change, 10)
amount = 10000
rate = 0.05
assert(change, 513)
1
# return: 1
```

- `Math.expm1(rate)` converts a continuously compounded rate to a
  fractional change. Here `Math.exp(rate) - 1` would lose the first
  change entirely. The declaration follows both `amount` and `rate`.
- `Math.log1p` converts a fractional change back to a logarithmic rate
  without first rounding the sum with one. See [NUC 262](docs/nuc-0262.md)
  and the [root contract](nucleoid.spec.md#reactive-logarithms-and-exponentials-near-zero).

## Hypotheticals

**Suppose blocks answer what-if questions without changing the model**

```nuc
price = 80
shipping = price >= 100 ? 0 : 9
total = price + shipping
suppose price = 100: assert: shipping, 0
upgrade = suppose price = 120: total
assert: upgrade, 120
assert: total, 89
price = 90
assert: upgrade, 120
assert: total, 99
```

- [NUC 65](docs/nuc-0065.md) adds `suppose` blocks. `suppose PREMISE:`
  runs the premise and its suite in a hypothetical world, where rules
  propagate as usual, and then discards everything they did.
  `TARGET = suppose ...` keeps the value of the block's last expression as
  a snapshot, so `upgrade` stays `120` when `price` changes later.
- A thrown error, a `return` or a normal end all roll the block back, and
  values leave it as plain data. Everywhere else `suppose` stays an ordinary
  name. See the [root contract](nucleoid.spec.md#hypotheticals).

## Value assignment

**Value assignments take an action once while declarations stay live**

```nuc
price = 4
quantity = 3
quote = price * quantity
paid := price * quantity
price = 5
quantity = 2
assert: quote, 10
assert: paid, 12
assert: (why paid)[0].rule, "paid = 12"
```

- [NUC 66](docs/nuc-0066.md) adds the value assignment `TARGET := EXPR`, as
  in Go and Pascal. It evaluates the expression once, records no dependency,
  and stores the result as a stated fact, exactly as if the value had been
  written as a literal with `=`.
- `quote` is a declaration, a law that follows `price` and `quantity`. `paid`
  is an action taken at one moment, so it keeps `12`, and `why` shows the
  stated literal. See the [root contract](nucleoid.spec.md#value-assignment).
- [NUC 144](docs/nuc-0144.md) adds `TARGET ??:= EXPR` for a one-shot fill:
  only Null or Undefined takes the same action. Every other value skips the
  RHS and preserves the target's standing law, identity and history. Guard
  and action reads stay isolated from enclosing rules; see
  [Nullish value assignment](nucleoid.spec.md#nullish-value-assignment).
- [NUC 151](docs/nuc-0151.md) adds `TARGET &&:= EXPR` for a one-shot action
  only when the current target is truthy. Falsy skips evaluate no RHS and
  preserve the target's law, identity and history. Guard and action reads
  are isolated; a taken action retains `:=`'s top-level filing versus
  imperative-body carry-out distinction. See
  [Truthy value assignment](nucleoid.spec.md#truthy-value-assignment).

## Solve statements

**Solve statements find the price that reaches a profit**

```nuc
cost = 4
price = 7
profit = (price - cost) * (100 - price * 2)
solve price in [9, 12, 28, 35]: profit >= 900
assert: price@previous, 7
cost = 10
[price, profit]
# return: [28,792]
```

- [NUC 249](docs/nuc-0249.md) adds the statement
  `solve TARGET in DOMAIN: GOAL`. The rules of a model lead from facts to
  conclusions; a solve statement starts from a conclusion and finds the fact.
  It tries the candidates of `DOMAIN` in order, each in a hypothetical world
  where the rules follow it, and gives `TARGET` the first one for which
  `GOAL` holds. A price of 9 earns 410, 12 earns 608 and 28 earns 1056, so
  the search ends there, and 35, which would earn 930, is not tried.
- Only the answer is assigned, so `price@previous` is still `7`: the trials
  leave nothing behind. The answer is a stated fact. When the cost rises to
  10, the profit falls to 792 and the price stays.
- A domain is a list, a range or a class, whose instances are the
  candidates. Several targets are solved together, as in
  `solve width in [12, 15], length in [20, 30]: area >= 400`. A candidate
  for which a rule throws is passed over, and a goal that nothing meets
  raises a `TypeError` and leaves the model as it was. See the
  [root contract](nucleoid.spec.md#solve-statements).

## Maximize and minimize statements

**Maximize and minimize statements set the price that earns the most**

```nuc
price = 9
income = price * (60 - price)
maximize price in [20, 35, 28, 15]: income
assert: income@previous, 459
[price, income]
# return: [28,896]
```

- [NUC 252](docs/nuc-0252.md) adds the statements
  `maximize TARGET in DOMAIN: VALUE` and
  `minimize TARGET in DOMAIN: VALUE`. A
  [solve statement](#solve-statements) takes the first candidate that meets a
  goal. These take the best one: they try every candidate of `DOMAIN` in a
  hypothetical world where the rules follow it, and give `TARGET` the one for
  which `VALUE` is the largest, or the smallest.
- Every step up in the price loses a customer, so a price of 20 sells 40
  pieces and earns 800. 35 earns 875, 28 earns 896 and 15 earns 675, so 28 is
  the answer.
- Only the answer is assigned. `income@previous` is 459, what the old price of
  9 earned, because the four trials left no version.
- `minimize truck.depot in Depot: truck.cost` gives a truck the depot that
  costs it the least, chosen among the instances of a class. Of equal values
  the first one wins, and several targets are chosen together, as in
  `maximize price in [20, 28], ads in [0, 3]: income`.
- A candidate for which a rule throws is passed over. A value that cannot be
  compared, such as `null`, raises a `TypeError`, and so does a statement that
  is left without a candidate. The model then stays as it was. See the
  [root contract](nucleoid.spec.md#maximize-and-minimize-statements).

## Backward chaining goal queries

**Backward chaining goal queries name what a student still needs**

```nuc
class Student(credits, thesis, article):
    this.credits = credits
    this.thesis = thesis
    this.article = article
$Student.published = $Student.thesis or $Student.article
$Student.graduates = $Student.credits >= 180 and $Student.published
mia = Student(170, false, false)
assert: mia.graduates |> ways, [["mia.credits>=180", "mia.thesis"], ["mia.credits>=180", "mia.article"]]
mia.thesis = true
mia.graduates |> ways
# return: [["mia.credits>=180"]]
```

- [NUC 282](docs/nuc-0282.md) adds the stage `GOAL |> ways`. Rules run
  forward: a fact changes, and the conclusions follow. This stage asks them
  backward. It takes the rules that conclude `GOAL`, works their conditions
  back to facts, and lists the ways to make `GOAL` hold, each with the
  conditions that are still missing.
- Mia needs 180 credits and a thesis or an article, so there are two ways
  with two conditions each. Once the thesis is there, the article is no longer
  needed, and one condition remains.
- `[[]]` means that the goal holds already, and `[]` that no way was found.
  The query changes nothing. `why` explains the value that is there, and a
  [solve statement](#solve-statements) tries values that the program lists.
  `ways` needs no candidates.
- A stored query, `todo = mia.graduates |> ways`, follows every fact and rule.
  Standing `if` statements with `else`, and `any`, `all` and `none` over a
  class, are worked back as well. See the
  [root contract](nucleoid.spec.md#backward-chaining-goal-queries).

## Theorem statements

**Theorem statements check a discount over sample prices and name the price that breaks it**

```nuc
price = 80
discount = price > 50 ? price * 0.1 : 0
total = price - discount
def total_at(p):
    price = p
    return total
theorem never_free: all p in [10, 50, 60, 200]: total_at(p) > 0
try: theorem keeps_order: all p in [40, 50, 55]: total_at(p) >= total_at(p - 5)
catch: assert: error, "TypeError: theorem keeps_order is false for p = 55.0"
[price, total]
# return: [80,72]
```

- [NUC 287](docs/nuc-0287.md) adds the statement `theorem NAME: PROPOSITION`.
  It decides the proposition where it stands, in a hypothetical world: the
  statement goes on when the proposition is `true` and raises a `TypeError`
  when it is not.
- `total_at` sets the price and reads what the rules make of it. In the
  theorem's world that is safe: every price the propositions try is rolled
  back, so the price is still 80 afterwards.
- No sample price makes an order free, so `never_free` is proved. A dearer
  order should never cost less, but at 55 the discount starts and the total
  falls to 49.5, below the 50 of a price of 50. The refutation names that
  price, `p = 55.0`, as the counterexample.
- A proposition that is an `all` quantifier, or several nested ones, names
  every member of the counterexample. Any other value than `true` or `false`
  raises `theorem NAME is not a proposition`. A theorem is decided each time
  its statement runs and records no dependency, so a proved theorem changes
  nothing in the program. See the
  [root contract](nucleoid.spec.md#theorem-statements).

## Example statements

**Example statements check worked examples of a grading rule without naming them**

```nuc
def grade(score):
    return score >= 90 ? "A" : score >= 75 ? "B" : "C"
example: all s in [90, 95, 100]: grade(s) == "A"
example: all s in [75, 80, 89]: grade(s) == "B"
try: example: all s in [60, 70, 75]: grade(s) == "C"
catch: assert: error, "TypeError: example is false for s = 75.0"
grade(82)
# return: "B"
```

- [NUC 290](docs/nuc-0290.md) adds the statement `example: PROPOSITION`, the
  unnamed form of a theorem statement, as Lean writes `example : P`. It
  decides the proposition where it stands, exactly as a theorem statement
  does, and its messages say `example` where those of a theorem name it.
- The scores at the edges of each grade are worked examples. Every score that
  the first two examples list gets the grade they state, so both are proved.
  The third expects a `C` for 75, the lowest `B`, and its refutation names
  that score, `s = 75.0`.
- A proposition that is one bare name is written in parentheses, as in
  `example: (ready)`, because `example: ready` is a typed declaration. See the
  [root contract](nucleoid.spec.md#example-statements).

## Simultaneous updates

**Simultaneous updates move money under a law that either half would break**

```nuc
class Account
checking = Account(balance=100)
savings = Account(balance=0)
if checking.balance + savings.balance != 100: throw "money lost"
together:
    checking.balance -= 30
    savings.balance += 30
try: savings.balance += 10
catch: assert: error, "money lost"
[checking.balance, savings.balance]
# return: [70,30]
```

- [NUC 256](docs/nuc-0256.md) adds the statement `together:` with an indented
  suite. Its assignments happen at once: the suite computes every value from the
  world as it was before, then all its facts change, and only then do the rules
  run.
- A transfer changes two balances, and the law relates them. After any other
  statement the rules run at once, so the law refuses every change of one
  balance alone, whichever comes first, as it refuses the ten that `savings` is
  to gain at the end. In the suite both balances change before the law looks at
  them.
- No assignment in the suite sees another one, so `left = right` with
  `right = left` swaps two facts, and `for cell in Cell: cell.on = cell.left.on`
  moves a whole row one step from its old states. A rule that records or counts
  an event does so once.
- The suite holds assignments, also under `if` and in `for` and `repeat` loops.
  It changes each fact at most once, and a second assignment raises a
  `TypeError`. A rule that throws refuses the event as a whole and leaves the
  model as it was. See the
  [root contract](nucleoid.spec.md#simultaneous-updates).

## Intermediate steps of reasoning selections

**An explanation can show just the intermediate calculations**

```nuc
price = 4
subtotal = price * 3
fee = subtotal / 2
bill = fee + 5
trace = why bill |> intermediates |> nodes
assert(trace, ["fee", "subtotal"])
bill = subtotal + 5
assert(trace, ["subtotal"])
1
# return: 1
```

- [NUC 260](docs/nuc-0260.md) keeps the steps between the inputs and the
  result. When `bill` bypasses `fee`, the explanation drops it, even
  though `fee` is still a calculation in the model.
- Both ends refer to the original selection. The filter keeps its order
  and distances. See the
  [root contract](nucleoid.spec.md#intermediate-steps-of-reasoning-selections).

## Input junctions of reasoning selections

**Trace charges that combine independent inputs**

```nuc
net = 100
shipping = 5
due = net + shipping
pair = due + due
tax = 2
charge = pair + tax
amounts = affects net |> junctions |> holds
assert(amounts, [105, 212])
shipping = 10
assert(amounts, [110, 222])
due = net + net
assert(amounts, [402])
1
# return: 1
```

- `affects net |> junctions` keeps the calculations that combine at
  least two recorded inputs. `shipping` and `tax` count even though
  neither depends on `net`. Reading `due` twice gives `pair` only one
  input.
- When `due` starts reading only `net`, the live query drops it. `charge`
  still combines `pair` and `tax`. See [NUC 263](docs/nuc-0263.md) and
  the [root contract](nucleoid.spec.md#input-junctions-of-reasoning-selections).

## Input frontiers of reasoning selections

**Find calculations that use inputs outside a change**

```nuc
price = 6
fee = 1
cost = price * 2
net = cost + fee
bill = net + cost
amounts = affects price |> frontier |> holds
assert(amounts, [12, 13])
fee = 2
assert(amounts, [12, 14])
net = cost + 2
assert(amounts, [12])
bill = net + price
assert(amounts, [12, 20])
1
# return: 1
```

- `affects price` selects `cost`, `net` and `bill`. `cost` reads
  `price` itself, outside that selection. `net` reads `fee` from
  outside too, even though its other input, `cost`, is inside.
  `bill` initially reads only selected steps.
- `frontier` keeps the calculations that read an outside input.
  When `net` stops reading `fee`, it leaves the frontier. When `bill`
  starts reading `price` directly, it joins. See [NUC 267](docs/nuc-0267.md)
  and the [root contract](nucleoid.spec.md#input-frontiers-of-reasoning-selections).

## Nearest and farthest steps of reasoning selections

**Find the most distant effects of a change**

```nuc
units = 1
cost = units + 1
price = cost * 2
retail = price + 1
exported = price + 2
stock = units + 7
ends = affects units |> farthest |> nodes
assert(ends, ["retail", "exported"])
retail = units + 4
assert(ends, ["exported"])
exported = units + 5
assert(ends, ["price"])
price = units + 3
assert(ends, ["cost", "stock", "retail", "exported", "price"])
1
# return: 1
```

- A change to `units` reaches `retail` and `exported` through `cost`
  and `price`, three steps away. `stock` is a final result too, but
  only one step away. `farthest` keeps both three-step effects.
- Each edit leaves the amounts unchanged but shortens a path. Once
  every calculation reads `units` directly, all five tie at one step.
  `nearest` keeps the closest steps instead. Both filters keep ties
  in selection order. See [NUC 269](docs/nuc-0269.md) and the
  [root contract](nucleoid.spec.md#nearest-and-farthest-steps-of-reasoning-selections).

## Sibling steps of reasoning selections

**Find calculations that share a direct input**

```nuc
units = 4
net = units * 3
tax = net / 2
total = net + tax
stock = units + 1
linked = affects units |> siblings |> nodes
assert(linked, ["net", "stock", "tax", "total"])
total = tax + 12
assert(total, 18)
assert(linked, ["net", "stock"])
stock = 5
assert(linked, [])
1
# return: 1
```

- `net` and `stock` both read `units`, even though `affects units`
  leaves `units` itself out. `tax` and `total` both read `net`.
  `siblings` keeps the four readers in the order of the walk.
- Replacing the direct read of `net` with `12` leaves `total` at `18`.
  It still depends on `net` through `tax`, but that indirect link does
  not make them siblings. Once `stock` stops reading `units`, no pair
  remains. See [NUC 271](docs/nuc-0271.md) and the
  [root contract](nucleoid.spec.md#sibling-steps-of-reasoning-selections).

## List and population sums

**Sums keep totals live as instances change**

```nuc
class Item(price, qty):
    this.price = price
    this.qty = qty
pen = Item(2, 10)
ink = Item(30, 2)
total = Item.sum(item -> item.price * item.qty)
units = Item.sum(item -> item.qty)
assert(total, 80)
assert(units, 12)
ink.qty = 3
Item(5, 1)
assert(total, 115)
assert(units, 14)
```

- [NUC 68](docs/nuc-0068.md) adds `sum()` and `sum(selector)` to lists and
  class instance lists. `Item.sum(item -> item.price * item.qty)` totals
  every instance, adding left to right from `0`, and an empty list or class
  totals `0`.
- `total` and `units` are live declarations: they re-evaluate when an
  instance is created or a quantity changes. Summed values convert to numbers
  as in arithmetic, so `true` counts `1` and `null` counts `0`. See the
  [root contract](nucleoid.spec.md#list-and-population-sums).

## List and population extremes

**Extremes keep the highest and lowest bids live as bids change**

```nuc
class Bid(bidder, amount):
    this.bidder = bidder
    this.amount = amount
high = Bid.max(bid -> bid.amount)
low = Bid.min(bid -> bid.amount)
assert(high, Number.NEGATIVE_INFINITY)
assert(low, Number.POSITIVE_INFINITY)
ada = Bid("ada", 120)
Bid("bo", 90)
assert(high, 120)
assert(low, 90)
ada.amount = 60
Bid("cy", 150)
assert(high, 150)
assert(low, 60)
```

- [NUC 69](docs/nuc-0069.md) adds `max()`, `min()` and their selector forms
  to lists and class instance lists. `Bid.max(bid -> bid.amount)` is the
  largest amount over every instance, compared exactly as `Math.max`
  compares, and before the first bid `high` is `-Infinity` and `low` is
  `Infinity`, the values of `Math.max()` and `Math.min()`.
- `high` and `low` are live declarations: they re-evaluate when an instance
  is created or an amount changes. Compared values convert to numbers as in
  arithmetic, so the result is always a number. See the
  [root contract](nucleoid.spec.md#list-and-population-extremes).

## List and population distinct values

**Distinct values keep the regions of orders live as orders change**

```nuc
class Order(customer, region):
    this.customer = customer
    this.region = region
regions = Order.distinct(order -> order.region)
buyers = Order.distinct(order -> order.customer).length
assert(regions, [])
first = Order("ada", "north")
Order("bo", "south")
Order("ada", "north")
assert(regions, ["north", "south"])
assert(buyers, 2)
first.region = "east"
Order("cy", "south")
assert(regions, ["east", "south", "north"])
assert(buyers, 3)
```

- [NUC 71](docs/nuc-0071.md) adds `distinct()` and `distinct(selector)` to
  lists and class instance lists. `Order.distinct(order -> order.region)`
  lists each region once, in the order of the first order that has it, and an
  empty list or class gives `[]`.
- `regions` and `buyers` are live declarations: they re-evaluate when an order
  is created or its region changes. Values are compared with the deep
  equality of `includes` and never converted, so `1` and `"1"` stay apart.
  See the [root contract](nucleoid.spec.md#list-and-population-distinct-values).

## Object entry loops

**Entry loops read the keys and values of a record**

```nuc
class Item(shelf, name, qty):
    this.shelf = shelf
    this.name = name
    this.qty = qty
def stock(shelf, table):
    for name, qty of table: Item(shelf, name, qty)
    return Item.length
assert([stock("pantry", {rice: 4, oil: 2, salt: 1}), stock("fridge", {milk: 1, eggs: 12})], [3, 5])
assert(Item.map(item -> item.shelf + ":" + item.name + item.qty).join(" "), "pantry:rice4 pantry:oil2 pantry:salt1 fridge:milk1 fridge:eggs12")
```

- [NUC 72](docs/nuc-0072.md) adds `for KEY, VALUE of SOURCE:`, also spelled
  with `in`. It visits an object's own entries in insertion order, binds each
  key and its value, and runs the body once per entry, as a single-name loop
  runs once per item.
- `stock` takes any table: the pantry and fridge tables have different keys,
  and the loop reads each one without naming them. A rolled-back `try` or a
  `suppose` block leaves every object's entries where they were, in the same
  order. Any other source raises `TypeError("<source> is not an object")`.
  See the
  [root contract](nucleoid.spec.md#object-entry-loops-with-ordered-rollback).

## While loops

**While loops step a world model until a goal holds**

```nuc
class Tank(level):
    this.level = level
tank = Tank(2)
full = tank.level >= 10
hours = 0
while not full:
    tank.level = tank.level + 3
    hours = hours + 1
assert(tank.level, 11)
assert(hours, 3)
assert(full, true)
```

- [NUC 63](docs/nuc-0063.md) adds `while CONDITION:` with an indented or
  same-line body. The condition is tested with the truthiness of `if` before
  every iteration, and each iteration sees the live values that its own
  changes caused, such as `full` here.
- A loop runs once, imperatively, like `for`: it leaves no standing rule and
  does not run again when `tank.level` changes later. A runaway loop stops
  after 100,000 iterations with `TypeError("Loop did not terminate")` and
  rolls back. `while` stays an ordinary name everywhere else. See the
  [root contract](nucleoid.spec.md#while-loops).

## Destructuring

**Destructuring declares one live name per field or position**

```nuc
size = {width: 3, height: 2}
{width, height} = size
area = width * height
corner = [4, 1]
x, y = corner
size.width = 5
corner = [0, 7]
assert: [width, height, area], [5, 2, 10]
assert: [x, y], [0, 7]
```

- [NUC 67](docs/nuc-0067.md) adds destructuring declarations: object patterns
  such as `{width, height} = size`, renamed targets such as
  `{width: wide} = size`, and Python-style unpacking such as `x, y = corner`.
- Each name is an ordinary declaration of its own, `width = size.width` and
  `x = corner[0]`, so every name stays live: changing `size` or `corner`
  updates it. See the [root contract](nucleoid.spec.md#destructuring-declarations).

## Predicate counts

**Predicate counts keep the number of open tickets live as tickets change**

```nuc
class Ticket(open): this.open = open
pending = Ticket.count(ticket -> ticket.open)
first = Ticket(true)
second = Ticket(false)
assert: pending, 1
second.open = true
assert: pending, 2
first.open = false
assert: pending, 1
```

- [NUC 73](docs/nuc-0073.md) adds `count(predicate)` to lists and class
  populations. It returns `filter(predicate).length` without allocating the
  filtered result, and calls the predicate once per item in receiver order.
- Counts remain live in declarations and class-level rules. A valid empty
  receiver gives `0`; a missing or non-function predicate raises
  `TypeError("count expects a function")`. The accepted `filter` spelling
  remains unchanged. See the
  [root contract](nucleoid.spec.md#list-and-population-predicate-counts).

## Final rest parameters

**Final rest parameters collect positional extras without changing fixed defaults**

```nuc
def collect(head = 1, ...tail) => [head, tail]
assert(collect(), [1, []])
assert(collect(2, 3, 4), [2, [3, 4]])
assert(collect(5, [6, 7]), [5, [[6, 7]]])
```

- A final `...name` in a parenthesized user signature receives a fresh list,
  including `[]` when there are no extras. Functions, methods and
  constructors share binding; a constructor label may fill a fixed slot,
  not its rest slot. No bare rest form or call-site spread is introduced.
  See [NUC 74](docs/nuc-0074.md) and the
  [root contract](nucleoid.spec.md#final-rest-parameters).

## List and population modes

**Modes keep the most requested size live as orders change**

```nuc
class Order(customer, size):
    this.customer = customer
    this.size = size
popular = Order.mode(order -> order.size)
assert(popular, null)
first = Order("ada", "M")
Order("bo", "L")
Order("cy", "L")
assert(popular, "L")
first.size = "S"
Order("di", "S")
Order("ed", "S")
assert(popular, "S")
```

- [NUC 75](docs/nuc-0075.md) adds `mode()` and `mode(selector)` to lists
  and class instance lists. `Order.mode(order -> order.size)` is the size
  that the most orders have; on a tie, the size that appears first wins, and
  an empty list or class gives undefined, stored as `null`.
- `popular` is a live declaration: it re-evaluates when an order is created
  or its size changes. Items are matched with the deep equality of
  `includes` and never converted, as `distinct` matches them, so `1` and
  `"1"` are counted apart. See the
  [root contract](nucleoid.spec.md#list-and-population-modes).

## Noun list queries

**Noun queries read like the model they describe**

```nuc
class Order(customer, amount):
    this.customer = customer
    this.amount = amount
revenue = sum of Order.map(order -> order.amount)
largest = max of Order.map(order -> order.amount)
regular = mode of Order.map(order -> order.customer)
Order("ada", 20)
second = Order("bo", 45)
Order("ada", 15)
assert: [revenue, largest, regular], [80, 45, "ada"]
second.amount = 70
Order("cy", 60)
assert: [revenue, largest, regular], [165, 70, "ada"]
amounts = [45, 20, 15]
amounts.sort()
assert: [amounts, min of amounts], [[15, 20, 45], 15]
```

- Revision 2 of [NUC 75](docs/nuc-0075.md) adds `NOUN of OPERAND` for the
  list queries named by nouns: `sum`, `max`, `min` and `mode`.
  `mode of list` means exactly `list.mode()`, and declarations that use it
  stay live the same way.
- Actions keep the method call: `amounts.sort()` sorts in place, while
  `min of amounts` reads a value. A selector stays a method argument, as in
  `Order.max(order -> order.amount)`, which equals
  `max of Order.map(order -> order.amount)`. See the
  [root contract](nucleoid.spec.md#noun-list-queries-with-of).

## List and population extreme items

**Extreme items keep the leading and lowest bids live as bids change**

```nuc
class Bid(bidder, amount):
    this.bidder = bidder
    this.amount = amount
leader = Bid.maxBy(bid -> bid.amount)
lowest = Bid.minBy(bid -> bid.amount)
assert(leader, null)
assert(lowest, null)
ada = Bid("ada", 120)
Bid("bo", 90)
Bid("cy", 120)
Bid("di", 90)
assert(leader.bidder, "ada")
assert(lowest.bidder, "bo")
ada.amount = 60
Bid("ed", 150)
assert(leader.bidder, "ed")
assert(lowest.bidder, "ada")
```

- [NUC 77](docs/nuc-0077.md) adds `maxBy(selector)` and `minBy(selector)`
  to lists and class instance lists. `Bid.maxBy(bid -> bid.amount)` is the
  bid with the largest amount, the instance itself, so `leader.bidder` names
  the bidder. Before the first bid `leader` and `lowest` are `null`, and on a
  tie the earlier bid wins: `cy` and `di` do not displace `ada` and `bo`.
- `leader` and `lowest` are live declarations: they re-evaluate when a bid is
  created or an amount changes. Keys compare as `>` and `<` compare them, so
  numbers compare as numbers, strings as text and dates by time. See the
  [root contract](nucleoid.spec.md#list-and-population-extreme-items).

## Extends clauses

**Extends clauses declare subclasses as JavaScript and Java do**

```nuc
class Sensor(name, reading):
    this.name = name
    this.reading = reading
$Sensor.alarm = $Sensor.reading > 50
class Thermometer extends Sensor
class Barometer(name, reading, unit) extends Sensor:
    this.name = name
    this.reading = reading
    this.unit = unit
kitchen = Thermometer("kitchen", 21)
roof = Barometer("roof", 1013, "hPa")
assert(kitchen.alarm, false)
assert(roof.alarm, true)
assert(roof.unit, "hPa")
kitchen.reading = 64
assert(kitchen.alarm, true)
assert(Sensor.length, 0)
```

- [NUC 78](docs/nuc-0078.md) accepts `extends` in a class header as an
  optional spelling of the colon parent. `class Thermometer extends Sensor`
  is the bodyless subtype that `class Thermometer: Sensor` with an indented
  `pass` declares, and `class Barometer(name, reading, unit) extends Sensor:`
  takes the indented body that `class Barometer(name, reading, unit): Sensor`
  takes.
- `$Sensor.alarm` applies to both subtypes, which use `Sensor`'s constructor
  or their own, and each subtype keeps its own instance list. `extends` stays
  an ordinary name everywhere else. See the
  [root contract](nucleoid.spec.md#extends-clauses-for-subclasses).

## Property selector arguments

**Selector arguments read properties without naming a parameter**

```nuc
class Order(customer, amount, paid):
    this.customer = customer
    this.amount = amount
    this.paid = paid
revenue = Order.sum(.amount)
largest = Order.maxBy(.amount)
settled = Order.filter(.paid).map(.customer)
Order("ada", 20, true)
bo = Order("bo", 45, false)
assert: [revenue, largest.customer, settled], [65, "bo", ["ada"]]
bo.paid = true
Order("cy", 60, false)
assert: [revenue, largest.customer, settled], [125, "cy", ["ada", "bo"]]
```

- [NUC 79](docs/nuc-0079.md) lets a call argument written `.amount`, or a
  dotted path such as `.address.city`, stand for the function
  `order -> order.amount` that reads it. `Order.sum(.amount)` totals every
  order, and `Order.filter(.paid).map(.customer)` names the customers who
  have paid.
- A selector stays live like the lambda it abbreviates: a new order or a
  changed amount re-evaluates `revenue` and `largest`. It is written only as
  a whole call argument, so `x = .amount` stays a syntax error. See the
  [root contract](nucleoid.spec.md#property-selector-arguments).

## Subscript selector arguments

**Subscript selectors read items by position without naming a parameter**

```nuc
stock = [["pen", 3], ["ink", 9], ["cap", 5]]
cheapest = stock.minBy(.[1])
dearest = stock.maxBy(.[1])
assert: [cheapest, dearest], [["pen", 3], ["ink", 9]]
stock.push(["box", 1])
cheapest[0]
# return: "box"
```

- [NUC 286](docs/nuc-0286.md) lets a call argument written `.[1]`, a dot
  followed by one or more subscripts such as `.[-1]`, `.[1:]` or `.[1][0]`,
  stand for the function `item -> item[1]` that subscripts its argument.
  `stock.minBy(.[1])` keeps the cheapest pair, and `stock.maxBy(.[1])` the
  dearest.
- A subscript selector stays live like the lambda it abbreviates: a new pair
  re-evaluates `cheapest`. It is written only as a whole call argument, and
  a path is all names or all subscripts, so `x = .[0]` and `.a[0]` stay
  syntax errors. See the
  [root contract](nucleoid.spec.md#subscript-selector-arguments).

## List and population averages

**Averages keep mean temperatures live as readings change**

```nuc
class Room(name, temps):
    this.name = name
    this.temps = temps
$Room.mean = $Room.temps.average()
lab = Room("lab", [21, 23])
hall = Room("hall", [17, 18])
building = Room.average(room -> room.mean)
assert: [lab.mean, hall.mean, building], [22, 17.5, 19.75]
hall.temps.push(25)
Room("attic", [12])
assert: [hall.mean, building], [20, 18]
```

- [NUC 80](docs/nuc-0080.md) adds `average()` and `average(selector)` to
  lists and class instance lists. `$Room.temps.average()` is the mean of each
  room's readings, and `Room.average(room -> room.mean)` the mean over every
  room: exactly `sum(...)` divided by the number of items.
- `$Room.mean` and `building` are live declarations: a new reading or a new
  room re-evaluates them. An empty list or class averages to NaN, as `0 / 0`
  does. See the
  [root contract](nucleoid.spec.md#list-and-population-averages).

## Object spread entries

**Spread entries keep derived listings in step with their products**

```nuc
class Product(name, price):
    this.name = name
    this.price = price
$Product.listing = {...$Product, currency: "USD"}
lamp = Product("lamp", 40)
draft = {...lamp.listing, price: lamp.price * 0.75}
assert: [lamp.listing.price, draft.price], [40, 30]
lamp.price = 60
lamp.stock = 3
assert: [lamp.listing, draft], [{id: "lamp", name: "lamp", price: 60, stock: 3, currency: "USD"}, {id: "lamp", name: "lamp", price: 45, stock: 3, currency: "USD"}]
```

- [NUC 81](docs/nuc-0081.md) adds spread entries to object literals:
  `...SOURCE` copies the entries of the object `SOURCE` holds, in order, and a
  later entry for the same key replaces its value. `$Product.listing` copies
  each product and adds a currency, and `draft` copies the listing with a
  discounted price.
- A spread stays live: a changed price and the new `stock` entry reach both
  records. A class-level rule that spreads its own receiver leaves out the
  property it declares, so `listing` never holds an older listing. See the
  [root contract](nucleoid.spec.md#object-spread-entries).
- [NUC 196](docs/nuc-0196.md) adds `**SOURCE`, the spelling of Python's
  dictionary displays and Ruby's hash literals, for the same spread entry:
  `{**base, "qty": 1}` is the spread that `{...base, "qty": 1}` writes. A
  value that `**` continues stays a power, so `{b: 3 **o}` keeps `3 ** o`
  as the value of `b`. See the
  [root contract](nucleoid.spec.md#double-star-spread-entries).

## Depth-limited reasoning selections

**Depth keeps an alarm's explanation to its direct causes**

```nuc
pressure = 120
limit = 100
temperature = 70
manual = false
strained = pressure > limit
hot = temperature > 90
alarm = [strained, hot, manual].includes(true)
causes = alarm |> why |> depth(1)
assert: causes.map(step -> step.node), ["alarm", "strained", "hot", "manual"]
assert: (why alarm).length, 7
pressure = 90
temperature = 95
assert: causes.map(step -> step.holds), [true, false, true, false]
```

- [NUC 82](docs/nuc-0082.md) adds the reasoning stage `|> depth(LIMIT)`. It
  keeps the steps of a selection that lie within `LIMIT` steps of where the
  walk that selected them began, in their order, so `alarm |> why |> depth(1)`
  is the alarm and the facts it reads directly: four steps, where
  `why alarm` selects seven.
- The selection stays live: new pressures and temperatures update the steps
  it keeps, and a limit read from a variable re-derives it when the variable
  changes. See the
  [root contract](nucleoid.spec.md#depth-limited-reasoning-selections).

## Hypothetical differences

**Diff lists what a warmer room would change in a heating plan**

```nuc
temperature = 18
target = 21
heating = temperature < target
fan = temperature > 30
cost = heating ? 4 : 0
suppose temperature = 24:
    changes = model |> diff
    assert: changes.map(step -> step.node), ["temperature", "heating", "cost"]
    target = 26
    assert: changes.map(step -> step.node), ["temperature", "target"]
assert: [heating, cost], [true, 4]
```

- [NUC 83](docs/nuc-0083.md) adds the reasoning stage `|> diff`. Inside a
  `suppose` block it keeps the steps of a selection that the block added or
  changed, so `model |> diff` answers what a hypothetical would do without
  naming any node: warming the room to 24 turns the heating off and drops its
  cost, while the fan, which also reads the temperature, keeps its value.
- The selection stays live inside the block: with the target raised to 26
  the heating is back on, so only the temperature and the target still
  differ. Outside a block the stage raises
  `TypeError("Cannot use 'diff' outside suppose")`. See the
  [root contract](nucleoid.spec.md#hypothetical-differences).

## List and population medians

**Medians keep typical delivery times live as orders arrive**

```nuc
class Order(city, minutes):
    this.city = city
    this.minutes = minutes
Order("oslo", 30)
Order("oslo", 25)
Order("bergen", 90)
late = Order("bergen", 105)
typical = Order.median(order -> order.minutes)
local = Order.filter(order -> order.city == "oslo").median(order -> order.minutes)
assert: [typical, local], [60, 27.5]
Order("oslo", 8)
late.minutes = 40
assert: [typical, local], [30, 25]
```

- [NUC 84](docs/nuc-0084.md) adds `median()` and `median(selector)` to lists
  and class instance lists. `Order.median(order -> order.minutes)` is the
  middle delivery time of every order, and with an even number of orders the
  mean of the two middle times.
- `typical` and `local` are live declarations: a new order or a changed time
  re-evaluates them. Once the late order takes 40 minutes, the 90-minute order
  is the slowest, so however slow it is, `typical` stays 30, while the mean of
  the five orders is 38.6. See the
  [root contract](nucleoid.spec.md#list-and-population-medians).

## Is comparisons

**Is matches quoted and bare words as == does**

```nuc
status = "PENDING"
if status is SHIPPED:
    stage = "done"
else:
    stage = "open"
late = (status is not 'SHIPPED')
assert: [stage, late], ["open", true]
status = "SHIPPED"
assert: [stage, late], ["done", false]
SHIPPED = "DELIVERED"
assert: [stage, late], ["open", false]
```

- [NUC 86](docs/nuc-0086.md) adds `is` and `is not` as spellings of `==`
  and `!=` for numbers, strings, booleans, null and property reads. A quoted
  right operand is a string in either quote, and a lone bare word such as
  `SHIPPED` reads the variable of that name, or its own text while nothing
  defines it. Defining, changing or deleting `SHIPPED` re-evaluates every
  rule that compares with it, while the quoted `'SHIPPED'` stays text.
- `is` works in conditions, parentheses, call arguments, lists and object
  values. Where a statement can follow, it stays an ordinary name, so write
  `late = (status is not 'SHIPPED')` rather than leaving the comparison bare.
  See the [root contract](nucleoid.spec.md#is-and-is-not-comparisons).

## Equals method aliases

**Equals names keep a sign-up form's password match and its chosen channels live**

```nuc
password = "secret"
confirm = "secrat"
chosen = ["email"]
matches = password.equals(confirm)
defaults = chosen.Equals(["email"])
assert: [matches, defaults], [false, true]
confirm = "secret"
chosen.push("sms")
[matches, defaults]
# return: [true,false]
```

- [NUC 261](docs/nuc-0261.md) adds `equals(other)`, as Java, Kotlin and
  Scala write it, and `Equals(other)`, as C# writes it, to numbers,
  strings, booleans and lists, as names of the accepted strict equality
  `value === other`.
- `matches` and `defaults` are declarations, so the corrected confirmation
  and the added channel compare again: strings compare their text, lists
  compare item by item, and values of different kinds are never equal. A
  call with no argument, or with two, keeps the error of an unknown method.
  See the [root contract](nucleoid.spec.md#equals-method-aliases).

## Lua-style inequality

**Lua inequality keeps a thermostat's heating flag and its idle rooms live**

```nuc
target = 21
reading = 21
heating = reading ~= target
idle = [18, 21, 23].filter(t => t ~= target)
assert: [heating, idle], [reading != target, [18, 23]]
reading = 19
target = 23
[heating, idle, 1 ~= "1"]
# return: [true,[18,21],false]
```

- [NUC 278](docs/nuc-0278.md) adds Lua's inequality `~=` as a second
  spelling of the accepted `value != other`: the same loose comparison,
  precedence, liveness and rollback, wherever `!=` stands.
- `heating` and `idle` are declarations, so the new reading and the new
  target compare again. `1 ~= "1"` is `false`, as `1 != "1"` is, where
  Lua's own `~=` gives `true` for values of different types. `~=` inside
  strings, comments, regular expressions and mustache groups keeps its
  text, `~=` never assigns, and rules render with `!=`. See the
  [root contract](nucleoid.spec.md#lua-style-inequality).

## Kotlin coercion method aliases

**Coercion names keep a game's health bar and speed within live limits**

```nuc
health = 130
maxHealth = 100
speed = -4
shown = health.coerceIn(0, maxHealth)
moving = speed.coerceAtLeast(0)
capped = (speed * 3).coerceAtMost(10)
assert: [shown, moving, capped], [100, 0, -12]
maxHealth = 150
speed = 5
[shown, moving, capped]
# return: [130,5,10]
```

- [NUC 266](docs/nuc-0266.md) adds Kotlin's `coerceIn(minimum, maximum)`,
  `coerceAtLeast(minimum)` and `coerceAtMost(maximum)` to numbers, as
  names of the accepted `Math.clamp(value, minimum, maximum)`,
  `Math.max(value, minimum)` and `Math.min(value, maximum)`, with the
  number as the value.
- `shown`, `moving` and `capped` are declarations, so the raised maximum
  and the new speed coerce again: the health bar shows all 130 points once
  the maximum allows it. Reversed bounds give the upper bound and a `NaN`
  bound gives `NaN`, as in the Math operations, and a call with another
  number of arguments keeps the error of an unknown method. See the
  [root contract](nucleoid.spec.md#kotlin-coercion-method-aliases).

## Bare rethrow in catch clauses

**A bare throw lets a checkout handle a missing tax and re-raise every other error**

```nuc
class Cart(prices):
    this.prices = prices
    def subtotal():
        return this.prices.reduce((sum, price) -> sum + price, 0)
def checkout(cart):
    try:
        return cart.subtotal() * (1 + tax)
    catch e:
        if not e.startsWith("ReferenceError"):
            throw
        return cart.subtotal()
basket = Cart([20, 30])
assert(checkout(basket), 50)
tax = 0.25
assert(checkout(basket), 62.5)
try:
    checkout("basket")
catch problem:
    refused = problem
[checkout(basket), refused]
# return: [62.5,"TypeError: basket.subtotal is not a function"]
```

- [NUC 270](docs/nuc-0270.md) lets a catch clause re-raise the error it is
  handling with a bare `throw`, as Python's bare `raise` does. The error
  leaves unchanged: the same kind, message, thrown value and error trace,
  where `throw e` throws the error's text as a thrown value.
- `checkout` handles only the ReferenceError of a tax that is not defined
  yet. The string `"basket"` has no `subtotal`, so its `TypeError` passes
  through the clause and reaches the caller as a `TypeError`. A bare
  `throw` stands in the body of a catch or except clause and the blocks
  nested there, not in the functions defined there; a rule that a clause
  files raises `TypeError("No caught error to rethrow")` when it runs after
  the clause. See the
  [root contract](nucleoid.spec.md#bare-rethrow-in-catch-clauses).

## Object keys, values, and entries

**Object.entries keeps the rows of a settings page live**

```nuc
settings = {sort: "size", size: null}
rows = Object.entries(settings)
assert: rows, [["sort", "size"], ["size", null]]
delete settings.sort
settings.size = settings.zoom = 2
assert: rows, [["size", 2], ["zoom", 2]]
settings = null
rows ?? "no settings"
# return: "no settings"
```

- [NUC 268](docs/nuc-0268.md) adds `Object.keys(object)`,
  `Object.values(object)` and `Object.entries(object)`, which list the names
  of an object, its values, and a `[name, value]` pair for each entry. They
  list what a spread `{...object}` copies, in the same order: an instance's
  `id` first, `null` values included.
- `rows` is a declaration, so the deleted `sort`, the added `zoom` and the new
  value of `size` each list the settings again. Once the object is let go,
  `rows` waits as `null`, and the last line gives its own text instead. A list
  of names alone is evaluated again only when the names change.
- A value that is not an object raises `TypeError`, such as
  `TypeError("sizes is not an object")` for a list. See the
  [root contract](nucleoid.spec.md#object-keys-values-and-entries).

## If-then-else statements and expressions

**If-then-else rules mark every overdue loan and compute its fine**

```nuc
class Loan
if $Loan.days > 14 then $Loan.status = "overdue" else $Loan.status = "on loan"
$Loan.fine = if $Loan.days > 14 then ($Loan.days - 14) * 0.5 else 0
novel = Loan(days=20)
atlas = Loan(days=3)
assert: [novel.status, novel.fine, atlas.status], ["overdue", 3, "on loan"]
atlas.days = 16
[atlas.status, atlas.fine]
# return: ["overdue",1]
```

- [NUC 274](docs/nuc-0274.md) accepts `then` after the condition of an `if`.
  `if C then S else T` is the statement `if C: S else: T`, and
  `if C then A else B` is the expression `C ? A : B`, so a rule reads as it
  is said: if a loan runs for more than 14 days, then it is overdue.
- Both lines are class-level rules, so the status and the fine of `atlas`
  change once it is kept for 16 days.
- A chain goes on with `else if C then` or `elif C then`, and a body may also
  stand in braces or in an indented suite. Everywhere else `then` remains a
  name, and every program that ran before keeps its meaning. See the
  [root contract](nucleoid.spec.md#if-then-else-statements-and-expressions).

## Reactive fixed-decimal number text

**Fixed-decimal texts show the prices of 1, 6 and 12 cans**

```nuc
price = 0.7
offer = `1, 6 and 12 cans cost ${[1, 6, 12].map(cans -> (cans * price).toFixed(2)).join(", ")} EUR`
assert: offer, "1, 6 and 12 cans cost 0.70, 4.20, 8.40 EUR"
price = 1.25
offer
# return: "1, 6 and 12 cans cost 1.25, 7.50, 15.00 EUR"
```

- [NUC 285](docs/nuc-0285.md) adds `number.toFixed(digits)`, JavaScript's
  name for the text of a number with exactly `digits` digits after the
  decimal point.
- Without it the first text would be
  `1, 6 and 12 cans cost 0.7, 4.199999999999999, 8.399999999999999 EUR`.
  `offer` follows `price`, so a new price writes all three amounts again.
- The result is a text, so calculate with the numbers first. A value exactly
  halfway goes away from zero, and `digits` goes from 0 to 100. See the
  [root contract](nucleoid.spec.md#reactive-fixed-decimal-number-text).

## Event rules

**Event rules start a fan once each time a room gets too warm**

```nuc
class Room
log = []
when $Room.temp > 30: $Room.temp -= 3; log.push($Room.id)
attic = Room(temp=28)
hall = Room(temp=35)
for room in Room: room.temp += 3
[log, attic.temp]
# return: [["hall","attic"],28]
```

- [NUC 289](docs/nuc-0289.md) adds the statement `when CONDITION: SUITE`. It
  carries out its suite once each time the condition turns true, here for each
  room on its own: a fan takes 3 degrees off, and the log notes the room.
- `attic` has 28 degrees when it is created, and nothing happens. `hall` is too
  warm when it is created, so its fan starts at that moment. It takes the room
  from 35 to 32 degrees, which still is too warm.
- When both rooms get 3 degrees warmer, the fan of `attic` starts and takes it
  back to 28. The fan of `hall` does not start again, because `hall` has been
  too warm all along.
- A standing `if` is a law. It applies its branch again whenever something that
  it reads changes, the log included. With `if` in the place of `when`, the fan
  of `hall` would start three times. Use `if` for what always holds, and `when`
  for what happens. See the [root contract](nucleoid.spec.md#event-rules).

## Look-alike if rules

**Two limits keep wrong readings out of the log of a thermometer**

```nuc
class Thermometer
if $Thermometer.log.some(t -> t > 60): throw "too high"
if $Thermometer.log.some(t -> t < -40): throw "too low"
attic = Thermometer(log=[21])
said = []
def note(reading):
    try: attic.log.push(reading)
    catch limit: said.push(limit)
note(135)
note(-99)
note(23)
[attic.log, said]
# return: [[21,23],["too high","too low"]]
```

- [NUC 295](docs/nuc-0295.md) makes sure that both limits hold. Their conditions
  look alike in the graph, which shows each arrow function as `function()`, but
  they are two conditions, so they are two rules.
- An `if` rule stands for its condition and its class. Stated again with the
  same condition, it replaces the earlier rule, so
  `if $Thermometer.log.some(t -> t > 60): pass` lifts the first limit.
- A rule for a class and one for its subclass are two rules, also with the same
  condition. An instance of the subclass follows both.
- In the graph the second limit is
  `if($Thermometer.log.some(function()))#2@attic`. See the
  [root contract](nucleoid.spec.md#look-alike-if-rules).

## List and population clusters

**Clusters join the flights that connect**

```nuc
flights = "OSL-MAD VIE-CPH JFK-BER LHR-DUB MAD-JFK OSL-CPH".split(" ")
networks = flights.clusters((a, b) -> a.endsWith(b[:3]))
assert: networks[1], ["VIE-CPH"]
flights.push("MAD-VIE") networks
# return: [["OSL-MAD","VIE-CPH","JFK-BER","MAD-JFK","MAD-VIE"],["LHR-DUB"],["OSL-CPH"]]
```

- [NUC 291](docs/nuc-0291.md) adds the query `clusters`. It lists the items
  that belong together, one list for each group. A function of two items says
  whether they are linked: here, whether flight `a` lands where flight `b`
  takes off.
- Links carry on. `OSL-MAD` and `JFK-BER` share no airport, but `MAD-JFK`
  connects them. The new flight `MAD-VIE` takes off where `OSL-MAD` lands, and
  it lands where `VIE-CPH` takes off, so it joins two networks into one.
  `LHR-DUB` and `OSL-CPH` connect with no other flight and stay alone.
- A function of one item gives a key instead:
  `orders.clusters(order -> order.customer)` lists the orders of each customer.
- The result follows the list and everything that the function reads. See the
  [root contract](nucleoid.spec.md#list-and-population-clusters).

## Growing lists and texts

**Growing lists keep the log of a sensor beside its latest reading and its mean**

```nuc
class Sensor
$Sensor.latest = $Sensor.log[-1]
$Sensor.mean = $Sensor.log[-3:].average()
attic = Sensor(log=[20, 21])
attic.log.push(22)
attic.log.push(32)
[attic.latest, attic.mean, attic.log@first]
# return: [32,25,[20,21]]
```

- `push` adds a reading, and both rules follow: `latest` is the last item of the
  log, and `mean` is the mean of its last three, `21`, `22` and `32`.
- The two rules read only the end of the log, so they cost the same after a year
  of readings as on the first day.
- Every version of the log stays readable. `attic.log@first` is the log as the
  sensor started, and `attic.log@previous` the one before the last reading.
  [NUC 292](docs/nuc-0292.md) keeps such a version as its difference from the one
  before. So all versions of a log that grows to n readings one by one hold
  fewer than 3 * n readings together.
- `attic.log := attic.log.concat([32])` gives the same log, but takes longer the
  longer the log is. See the
  [root contract](nucleoid.spec.md#growing-lists-and-texts).

## Generator arguments

**Totals, tests and texts about a list read like Python and stay live**

```nuc
words = ["live", "rules", "in"]
letters = sum(word.length for word in words)
spread = [min(word.length for word in words), max(word.length for word in words)]
space = " "
title = space.join(word.toUpperCase() for word in words if word.length > 2)
short = any(word.length < 3 for word in words)
long = all(word.length > 3 for word in words)
assert([letters, spread, title], [11, [2, 5], "LIVE RULES"])
assert([short, long], [true, false])
words.pop()
words.push("nucleoid")
assert([letters, spread, title], [17, [4, 8], "LIVE RULES NUCLEOID"])
assert([short, long], [false, true])
```

- [NUC 294](docs/nuc-0294.md) accepts Python's generator expressions as the
  only argument of `any`, `all`, `sum`, `min`, `max` and of `join`. The call
  goes through the list, leaves out what fails the `if`, and makes one value of
  the rest.
- When `in` leaves the list and `nucleoid` comes, all five values follow. `any`
  and `all` give a boolean, and they stop at the first word that decides it.
- The list may also be a class, for all of its instances, and there may be
  several `for` clauses. The call reads everything around it, so
  `def cost(rate): return sum(task.days * rate for task in Task)` works as in
  Python.
- `sum(words)` is still an error, because there is no function `sum`: write
  `words.sum()` for a list as it is. See the
  [root contract](nucleoid.spec.md#generator-arguments).

## Initializing constructor parameters

**Constructor parameters can assign the properties they name**

```nuc
class Room(this.name, this.temp, this.target = 21)
$Room.heating = $Room.temp < $Room.target
lab = Room("lab", 18)
hall = Room("hall", 23, 25)
assert: [lab.heating, hall.heating], [true, true]
lab.temp = 22
hall.target = 20
assert: [lab.heating, hall.heating], [false, false]
```

- [NUC 87](docs/nuc-0087.md) lets a constructor parameter written
  `this.name` or `self.name` also assign the property it names, so
  `class Room(this.name, this.temp, this.target = 21)` declares what
  `class Room(name, temp, target = 21):` declares with one indented
  `this.name = name` line per parameter. Types, literal defaults and
  labelled arguments work as before.
- The assignments run before the constructor's own statements, and the
  properties they make are ordinary: `$Room.heating` follows a changed
  temperature or target. Parameters without the prefix still create no
  properties. See the
  [root contract](nucleoid.spec.md#initializing-constructor-parameters).

## Derivation path selections

**Path shows how a discount tier reaches an order total**

```nuc
subtotal = 120
tier = "gold"
rate = tier == "gold" ? 20 : 5
discount = subtotal * rate / 100
shipping = 9
total = subtotal - discount + shipping
how = total |> why |> path(tier)
assert: how.map(step -> step.node), ["total", "discount", "rate", "tier"]
assert: (why total).length, 6
tier = "silver"
assert: how.map(step -> step.holds), [123, 6, 5, "silver"]
```

- [NUC 88](docs/nuc-0088.md) adds the reasoning stage `|> path(TARGET)`. It
  keeps the steps of a selection that lie on a dependency path between the walk
  and `TARGET`, in their order, so `total |> why |> path(tier)` is how the tier
  reaches the total: through the discount and its rate, four steps where
  `why total` selects six, leaving out the subtotal and the shipping.
- The selection stays live: once the tier is silver, the same four steps hold
  the new rate, discount and total, and a rule rewired to read the tier would
  join it. After `affects`, `|> path(TARGET)` keeps what a change moves on its
  way to `TARGET`. See the
  [root contract](nucleoid.spec.md#derivation-path-selections).

## Named function declarations

**Function declarations keep JavaScript-style functions live**

```nuc
rate = 5
function shipping(weight) { return rate * weight }
function total(price, weight) {
    return price + shipping(weight)
}
order = total(40, 2)
assert(order, 50)
rate = 4
assert(order, 48)
function shipping(weight) { return rate * weight + 1 }
assert(order, 49)
```

- [NUC 89](docs/nuc-0089.md) accepts the named function declaration of
  JavaScript, TypeScript and PHP. `function total(price, weight) { ... }`
  declares exactly the function that `def total(price, weight):` declares
  with the same statements, written in braces instead of an indented body.
- `order` stays live through both functions: a new rate updates it, and so
  does redeclaring `shipping`, whichever spelling either declaration uses.
  Declarations are not hoisted, and in an expression `function` still takes
  only an anonymous literal. See the
  [root contract](nucleoid.spec.md#named-function-declarations).

## Enum declarations

**Enums name a model's categories once**

```nuc
enum Stage: TODO, DOING, DONE
class Task(title, stage):
    this.title = title
    this.stage = stage
$Task.active = $Task.stage == Stage.DOING
write = Task("write", Stage.TODO)
review = Task("review", Stage.DOING)
assert([write.active, review.active], [false, true])
write.stage = Stage.DOING
assert(Task.count(t -> t.active), 2)
```

- [NUC 90](docs/nuc-0090.md) adds enum declarations.
  `enum Stage: TODO, DOING, DONE` declares `Stage` as an object whose
  members hold their own names, so `Stage.DOING` is `"DOING"`. A member may
  instead take a literal value, as in `enum Level: LOW = 1, HIGH = 3`, and
  `enum Stage:` followed by an indented block lists one member per line.
- Rules that read a member stay live like any other: moving `write` to
  `Stage.DOING` makes it active, and the count follows. The enum itself is
  read-only, so `Stage.DONE = "X"` raises `TypeError("Enums are read-only")`.
  See the [root contract](nucleoid.spec.md#enum-declarations).

## List comprehensions

**List comprehensions keep Python-style lists live**

```nuc
class Item(name, price):
    this.name = name
    this.price = price
budget = 10
cheap = [item.name for item in Item if item.price <= budget]
Item("pen", 3)
ink = Item("ink", 12)
assert(cheap, ["pen"])
budget = 15
assert(cheap, ["pen", "ink"])
ink.price = 20
assert(cheap, ["pen"])
```

- [NUC 92](docs/nuc-0092.md) accepts Python's list comprehensions.
  `[item.name for item in Item if item.price <= budget]` is exactly
  `Item.filter(item => item.price <= budget).map(item => item.name)`, and
  `for item of Item` is the same as `for item in Item`.
- `cheap` stays live like the arrow spelling: a new budget or a changed price
  updates it. A comprehension has one `for` and at most one `if`, and its
  lambdas read variables and their own name but not the parameters of an
  enclosing function. See the
  [root contract](nucleoid.spec.md#list-comprehensions).

## Implicit receiver properties

**A leading dot reads a property of the assigned object**

```nuc
class Box(w, h):
    this.w = w
    this.h = h
$Box.area = .w * .h
box = Box(2, 3)
box.label = `${.w}x${.h}`
assert([box.area, box.label], [6, "2x3"])
box.w = 5
box.h = 4
assert([box.area, box.label], [20, "5x4"])
```

- [NUC 102](docs/nuc-0102.md) reads `.w` in the value of an assignment to
  a property as a property of the same object, its receiver:
  `$Box.area = .w * .h` is `$Box.area = $Box.w * $Box.h`, and
  `` box.label = `${.w}x${.h}` `` reads `box.w` and `box.h`.
- The parser writes the path out, so the rule renders, depends, stays live
  and rolls back exactly as its spelled-out form. A call argument that starts
  with `.` stays a selector, and a leading dot anywhere without a property
  target keeps its error. See the
  [root contract](nucleoid.spec.md#implicit-receiver-properties).

## Any and all class references

**Any and all state a class condition and the rule it guards**

```nuc
class Object(number):
    this.number = number
every Object.label is square
if any Object.number > 4:
    all Object.color is red
a = Object(3)
b = Object(7)
assert([a.label, b.label], ["square", "square"])
assert([a.color, b.color], [null, "red"])
```

- [NUC 104](docs/nuc-0104.md) reads `any Object` and `all Object` as the
  class reference `$Object`, wherever [NUC 98](docs/nuc-0098.md) reads
  `every Object` as one and inside if statements, where NUC 98 rejects
  `every Object`. So `if any Object.number > 4:` is the class-level
  conditional `if $Object.number > 4:`, and `all Object.color is red` is the
  rule `$Object.color is red` it guards for each Object over 4.
- They are spellings, not quantifiers: each instance is tested on its own,
  so only `b` turns red. `any n in xs: n > 4` and `all n in xs: n > 4` stay
  the quantifiers of NUC 62, and variables named `all` and `any` work as
  before. See the
  [root contract](nucleoid.spec.md#any-and-all-class-references).

## Python-style True and False

**True and False keep a feature switch's theme and features live**

```nuc
dark = False
beta = True
theme = "dark" if dark else "light"
features = ["search", "chat"].filter(name => beta)
assert([theme, features], ["light", ["search", "chat"]])
dark = True
beta = False
[theme, features]
# return: ["dark",[]]
```

- [NUC 234](docs/nuc-0234.md) reads Python's `True` and `False` as the
  booleans `true` and `false`, as `None` already reads as `null`. They stay
  names, so a variable, parameter, class, enum or function named `True`
  keeps its reading, and only reads that raised
  `ReferenceError("True is not defined")` change.
- `theme` and `features` are declarations, so the flipped switches derive
  them again. Parameter defaults and enum member values take the two names
  as literals, as in `def toggle(flag = False)`, while `x is True` keeps
  the word `"True"`. See the
  [root contract](nucleoid.spec.md#python-style-true-and-false).

## List and population sorting by key

**Sorting by key keeps a live agenda while the list keeps its order**

```nuc
tasks = [{name: "ship", due: 3}, {name: "plan", due: 1}, {name: "build", due: 2}]
agenda = tasks.sortBy(task -> task.due)
assert(agenda.map(task -> task.name), ["plan", "build", "ship"])
tasks.push({name: "test", due: 2})
assert(agenda.map(task -> task.name), ["plan", "build", "test", "ship"])
tasks[2].due = 4
assert(agenda.map(task -> task.name), ["plan", "test", "ship", "build"])
assert(tasks.map(task -> task.name), ["ship", "plan", "build", "test"])
```

- [NUC 105](docs/nuc-0105.md) adds `sortBy(selector)` to lists and class
  populations. `tasks.sortBy(task -> task.due)` is a new list of the tasks
  themselves in ascending order of their due days, and tasks due the same day
  keep their list order, so `test` follows `build` until `build` moves to
  day 4.
- `agenda` is a live declaration that follows new tasks and changed days,
  while `tasks` keeps its own order, where `sort` would reorder `tasks`
  itself. Keys compare as `<` compares them, so numbers compare as numbers
  and strings as text. See the
  [root contract](nucleoid.spec.md#list-and-population-sorting-by-key).

## Intersect and except reasoning selections

**Intersect and except tell apart what two symptoms rest on**

```nuc
fan = 2
load = 40
voltage = 230
current = load / voltage * 100
heat = current * 3 + fan
noise = fan * 10
shared = why heat |> intersect(why noise)
own = why heat |> except(why noise)
assert(shared.map(step -> step.node), ["fan"])
assert(own.map(step -> step.node), ["heat", "current", "load", "voltage"])
noise = fan * 10 + load
assert(shared.map(step -> step.node), ["fan", "load"])
assert(own.map(step -> step.node), ["heat", "current", "voltage"])
```

- [NUC 106](docs/nuc-0106.md) adds the reasoning stages `|> intersect(OTHER)`
  and `|> except(OTHER)`. `why heat |> intersect(why noise)` keeps the steps
  of the heat's explanation whose node the noise's explanation also selects,
  here the fan, and `why heat |> except(why noise)` keeps the others: what
  only the heat rests on.
- Both keep the first selection's order and every field of the steps they
  keep, and they stay live: once the noise also reads the load, the load
  moves from the heat's own causes to the shared ones. See the
  [root contract](nucleoid.spec.md#intersect-and-except-reasoning-selections).

## Python-style self parameters

**Methods may declare self as Python methods do**

```nuc
class Account:
    def __init__(self, balance):
        self.balance = balance
    def deposit(self, amount):
        self.balance = self.balance + amount
        return self.balance
account = Account(100)
assert(account.deposit(5), 105)
assert(account.balance, 105)
```

- [NUC 107](docs/nuc-0107.md) lets a method in a class's indented body
  declare its receiver as a leading `self` parameter, as Python does.
  `def deposit(self, amount):` declares exactly `def deposit(amount):`, and
  the call `account.deposit(5)` passes no receiver.
- `def __init__(self, balance):` declares the class's `init` constructor,
  exactly `def init(balance):`, so `Account(100)` runs it. The bodies read
  the receiver through `self`, as every method does. See the
  [root contract](nucleoid.spec.md#python-style-self-parameters).

## List and population partitions

**Partition keeps shipped and pending orders apart in one live rule**

```nuc
class Order(total, shipped):
    this.total = total
    this.shipped = shipped
totals = Order.partition(order -> order.shipped).map(side -> side.map(order -> order.total))
Order(40, true)
late = Order(15, false)
Order(90, true)
assert(totals, [[40, 90], [15]])
late.shipped = true
Order(25, false)
assert(totals, [[40, 15, 90], [25]])
```

- [NUC 108](docs/nuc-0108.md) adds `partition(predicate)` to lists and class
  populations. `Order.partition(order -> order.shipped)` is a list of two
  lists: the orders the predicate keeps, as `filter` keeps them, and the
  orders it drops, each side in population order.
- The rule is stated once and runs once per order, where two `filter` calls
  state it twice, the second time negated. `totals` stays live: the late
  order joins the shipped side once it ships, and a new pending order takes
  its place on the other. See the
  [root contract](nucleoid.spec.md#list-and-population-partitions).

## Operator section arguments

**Operator sections pass a comparison without naming a parameter**

```nuc
cells = [0, 3, 0, 7, 7]
filled = cells.filter(!= 0)
sevens = cells.count(== 7)
assert([filled, sevens], [[3, 7, 7], 2])
cells.push(7)
assert([filled, sevens], [[3, 7, 7, 7], 3])
```

- [NUC 109](docs/nuc-0109.md) lets a call argument that begins with a
  binary operator stand for the function that applies the operator to its
  argument: `cells.filter(!= 0)` is `cells.filter(cell -> cell != 0)`, and
  `cells.count(== 7)` counts the sevens.
- The rest of the argument is read as if the item stood before the
  operator, with the usual precedence, so `xs.map(* 2 + 1)` maps
  `x -> x * 2 + 1`. Both declarations stay live like their lambdas: another
  seven extends `filled` and raises `sevens`. See the
  [root contract](nucleoid.spec.md#operator-section-arguments).

## Python string method aliases

**Python string methods classify files and list them**

```nuc
class File(name):
    this.name = name
$File.table = $File.name.endswith(".csv")
report = File("report.csv")
notes = File("notes.txt")
tables = ", ".join(File.filter(file -> file.table).map(file -> file.name))
assert([report.table, notes.table, tables], [true, false, "report.csv"])
notes.name = "notes.csv"
assert(tables, "report.csv, notes.csv")
```

- [NUC 110](docs/nuc-0110.md) adds Python's names for three string methods:
  `name.endswith(".csv")` is `name.endsWith(".csv")`,
  `name.startswith("draft_")` is `name.startsWith("draft_")`, and
  `", ".join(names)`, with the separator as the receiver, is
  `names.join(", ")`.
- `join` takes a list or a class's instances, so `", ".join(File)` joins
  the files as `File.join(", ")` does. The class-level rule and the list
  stay live: renaming the notes to a CSV file makes it a table and adds it
  to `tables`. See the
  [root contract](nucleoid.spec.md#python-string-method-aliases).

## Reactive string padding

**Padding keeps a price list aligned as it changes**

```nuc
item = "tea"
price = "4"
line = item.padEnd(8, ".") + price.padStart(3)
assert(line, "tea.....  4")
item = "honey"
price = "12"
assert(line, "honey... 12")
```

- [NUC 111](docs/nuc-0111.md) adds JavaScript's `padStart` and `padEnd` to
  strings: `price.padStart(3)` puts spaces before the price until it holds
  three characters, and `item.padEnd(8, ".")` puts dots after the item until
  it holds eight. A fill of several characters is cut to the gap, and text
  that already holds the length is returned as it is.
- `line` stays live like its `repeat` spelling,
  `item + ".".repeat(8 - item.length)`, so a new item and price realign it.
  See the [root contract](nucleoid.spec.md#reactive-string-padding).

## Node names of reasoning selections

**Nodes names the facts a heater rests on and what insulation moves**

```nuc
outside = 4
target = 21
insulation = 0.8
loss = (target - outside) * insulation
heater = loss * 2
causes = heater |> why |> stated |> nodes
moved = insulation |> affects |> nodes
assert(causes, ["target", "outside", "insulation"])
assert(moved, ["loss", "heater"])
solar = 5
heater = loss * 2 - solar
assert(causes, ["solar", "target", "outside", "insulation"])
```

- [NUC 112](docs/nuc-0112.md) adds the final reasoning stage `|> nodes`,
  which names the nodes of a selection's steps in their order.
  `heater |> why |> stated |> nodes` names the facts the heater rests on,
  and `insulation |> affects |> nodes` what a change of the insulation
  reaches.
- Both lists are the names that
  `(heater |> why |> stated).map(step => step.node)` and
  `(insulation |> affects).map(step => step.node)` give, and they stay live
  the same way: once the heater also accounts for the solar gain, `solar`
  joins the facts it rests on. See the
  [root contract](nucleoid.spec.md#node-names-of-reasoning-selections).

## List and population products

**Products keep the chance that a trip connects live as flights change**

```nuc
class Flight(code, onTime):
    this.code = code
    this.onTime = onTime
first = Flight("AB1", 0.5)
Flight("CD2", 0.75)
trip = Flight.product(flight -> flight.onTime)
assert(trip, 0.375)
first.onTime = 0.75
Flight("EF3", 0.5)
assert(trip, 0.28125)
```

- [NUC 114](docs/nuc-0114.md) adds `product` to lists and class
  populations, the multiplicative sibling of `sum`.
  `Flight.product(flight -> flight.onTime)` multiplies the chances that
  the flights are on time, so `trip` is the chance that all of them are,
  when the flights are independent.
- `trip` stays live like its `reduce` spelling,
  `Flight.reduce((total, flight) => total * flight.onTime, 1)`: a likelier
  first flight and a third connection both update it. Without a selector,
  `sides.product()` multiplies the items themselves, and an empty list or
  class gives `1`. See the
  [root contract](nucleoid.spec.md#list-and-population-products).

## Repeat loops

**Repeat loops advance a world model a counted number of steps**

```nuc
class Cup(temp):
    this.temp = temp
tea = Cup(90)
room = 20
cool = tea.temp < 40
minutes = 3
repeat minutes:
    tea.temp = tea.temp - (tea.temp - room) / 2
assert(tea.temp, 28.75)
assert(cool, true)
```

- [NUC 115](docs/nuc-0115.md) adds `repeat COUNT:` with an indented or
  same-line body, the count-controlled sibling of `while`. The count is read
  once, before the first iteration, and each iteration's changes, with what
  they propagate to standing rules such as `cool`, are live before the next
  iteration runs.
- Each minute the tea loses half of its difference from the room, so three
  minutes take it from `90` to `28.75`. The loop runs once, imperatively: it
  leaves no standing rule and does not run again when `minutes` changes
  later. A fraction truncates, a count of zero or less runs nothing, and a
  count of more than 100,000 iterations raises
  `TypeError("Repeat count is too large")` before the first one.
  `repeat` stays an ordinary name everywhere else, and `"ab".repeat(2)` is
  still `"abab"`. See the
  [root contract](nucleoid.spec.md#count-controlled-repeat-loops).

## Size and emptiness aliases

**Size and emptiness methods keep an order queue's rules live**

```nuc
orders = ["tea"]
idle = orders.isEmpty()
backlog = orders.size()
orders.push("cake", "pie")
assert([idle, backlog], [false, 3])
orders.pop()
orders.pop()
orders.pop()
assert([idle, backlog, orders.length], [true, 0, 0])
```

- [NUC 116](docs/nuc-0116.md) adds the size and emptiness methods that
  Java, Kotlin, C++ and Rust write, as aliases of `length` on lists, class
  populations and strings: `size()` and `len()` are `length`, `isEmpty()`
  and `is_empty()` are `length == 0`, and `isNotEmpty()` is `length > 0`.
  Strings also take Java's `length()`, as lists and populations do.
- `idle` and `backlog` are standing rules, so every push and pop of the
  queue updates them, as `orders.length == 0` and `orders.length` would.
  Reads without a call, such as `orders.size`, stay undefined, and other
  values keep their errors. See the
  [root contract](nucleoid.spec.md#size-and-emptiness-method-aliases).

## First and last element methods

**First and last methods keep a sensor's newest reading live**

```nuc
class Sensor(name):
    this.name = name
    this.readings = []
$Sensor.newest = $Sensor.readings.last()
$Sensor.firstAlarm = $Sensor.readings.first(reading -> reading > 40)
oven = Sensor("oven")
oven.readings.push(35, 52, 38)
assert([oven.newest, oven.firstAlarm], [38, 52])
oven.readings.push(41)
assert([oven.newest, oven.firstAlarm], [41, 52])
oven.readings.shift()
oven.readings.shift()
assert([oven.newest, oven.firstAlarm], [41, 41])
```

- [NUC 117](docs/nuc-0117.md) adds the `first` and `last` methods that
  Kotlin, Rust, Swift, Ruby and C#'s LINQ write, as aliases on lists and
  class populations: `first()` is `at(0)` and `last()` is `at(-1)`, and with
  a predicate, as Kotlin writes `orders.first { it.open }`, `first(test)` is
  `find(test)` and `last(test)` is `findLast(test)`.
- Each sensor's `newest` and `firstAlarm` follow its own readings through
  the class-level rules, as `$Sensor.readings.at(-1)` and
  `$Sensor.readings.find(reading -> reading > 40)` would: a new reading
  replaces the newest, and shifting out the old ones moves the first alarm
  to `41`. An empty list gives undefined and a predicate that accepts
  nothing `null`, as their spellings do. See the
  [root contract](nucleoid.spec.md#first-and-last-element-methods).

## Case conversion method aliases

**Case conversion methods keep a sensor's labels normalized**

```nuc
class Sensor(label):
    this.label = label
$Sensor.key = $Sensor.label.to_lowercase()
$Sensor.banner = $Sensor.label.uppercased()
door = Sensor("Front Door")
assert([door.key, door.banner], ["front door", "FRONT DOOR"])
door.label = "Side Door"
assert([door.key, door.banner], ["side door", "SIDE DOOR"])
```

- [NUC 118](docs/nuc-0118.md) adds the case conversion methods that
  Kotlin, Rust and Swift write, as aliases of `toUpperCase()` and
  `toLowerCase()` on strings: Kotlin's `uppercase()` and `lowercase()`,
  Rust's `to_uppercase()` and `to_lowercase()`, and Swift's `uppercased()`
  and `lowercased()`.
- Each sensor's `key` and `banner` follow its own label through the
  class-level rules, as `$Sensor.label.toLowerCase()` and
  `$Sensor.label.toUpperCase()` would. The mapping is the full Unicode one
  of those spellings, so `"Straße".uppercase()` is `"STRASSE"`, and other
  values keep their errors. See the
  [root contract](nucleoid.spec.md#case-conversion-method-aliases).

## Finally clauses

**Finally clauses record every attempt to unlock a door**

```nuc
train_attempts = []
def unlock(code):
    try:
        if code != 1234:
            throw "WRONG CODE"
        return "unlocked"
    catch reason:
        return reason
    finally:
        train_attempts.push(code)
assert(unlock(1111), "WRONG CODE")
assert(unlock(1234), "unlocked")
assert(train_attempts, [1111, 1234])
```

- [NUC 119](docs/nuc-0119.md) adds the `finally` clause of Python,
  JavaScript, Java, Kotlin and C# to complete `try`/`catch` statements:
  `finally:` and a suite, on the line after the catch suite, run however
  the statement ends.
- `unlock` returns from its body and from its catch suite, and the
  `finally` suite records the attempt on both paths before the value is
  returned. A failed body is rolled back before the catch suite runs, as
  without the clause, and a `return` in the `finally` suite would replace
  the pending result. See the
  [root contract](nucleoid.spec.md#finally-clauses).

## Union reasoning selections

**Union lists every fact behind either of two alarms**

```nuc
pressure = 5
flow = 3
temperature = 70
strain = pressure * flow
leak = flow > 2 && pressure > 4
overheat = temperature + strain > 80
inspect = why leak |> union(why overheat) |> stated
assert(inspect.map(step -> step.node), ["flow", "pressure", "temperature"])
valve = 1
leak = flow > 2 && pressure > 4 && valve == 1
assert(inspect.map(step -> step.node), ["flow", "pressure", "valve", "temperature"])
```

- [NUC 120](docs/nuc-0120.md) adds the reasoning stage `|> union(OTHER)`.
  `why leak |> union(why overheat)` keeps the steps of the leak's
  explanation and adds the steps of the overheat's explanation that it does
  not hold yet, so every node that either alarm rests on appears once: the
  flow and the pressure behind both alarms are listed with the leak's.
- The union is still a selection, so `|> stated` narrows it to the facts to
  inspect, and it stays live: once the leak rule also checks the valve, the
  valve joins them. See the
  [root contract](nucleoid.spec.md#union-reasoning-selections).

## Held values of reasoning selections

**Holds lists the readings behind a frost warning and what the wind moves**

```nuc
air = 3
ground = -1
wind = 12
chill = air - wind / 4
frost = chill + ground < 1
readings = frost |> why |> stated |> holds
moved = wind |> affects |> holds
assert(readings, [-1, 3, 12])
assert(moved, [0, true])
wind = 4
assert([readings, moved], [[-1, 3, 4], [2, false]])
```

- [NUC 121](docs/nuc-0121.md) adds the final reasoning stage `|> holds`,
  which gives the values of a selection's steps in their order.
  `frost |> why |> stated |> holds` lists the readings the frost warning
  rests on, and `wind |> affects |> holds` the values that a change of the
  wind reaches: the chill and the warning itself.
- Both lists are the values that
  `(frost |> why |> stated).map(step => step.holds)` and
  `(wind |> affects).map(step => step.holds)` give, and they stay live the
  same way: once the wind drops, the readings show its new speed and the
  warning clears. See the
  [root contract](nucleoid.spec.md#held-values-of-reasoning-selections).

## Python-style except clauses

**Except clauses fall back to another sensor when a reading fails**

```nuc
hall = 19
try:
    kitchen = cellar + 1
except Exception as fault:
    kitchen = hall - 1
    note = fault
heating = kitchen < 20
assert([kitchen, note, heating], [18, ReferenceError("cellar is not defined"), true])
hall = 22
assert([kitchen, heating], [21, false])
```

- [NUC 122](docs/nuc-0122.md) reads Python's catch-all clause headers:
  `except:` and `except Exception:` are `catch:`, and
  `except Exception as fault:` is `catch fault:`, with the same suite, the
  same rollback of the failed body and the same binding.
- The kitchen's reading derives from a cellar sensor that has not
  reported, so reading it fails, and the clause estimates the kitchen from
  the hall instead and records why. The estimate is a declaration like any
  other, so it follows the hall's reading, and the heating follows the
  estimate. See the
  [root contract](nucleoid.spec.md#python-style-except-clauses).

## List and population variances and standard deviations

**Standard deviations keep the scatter of delivery times live as orders change**

```nuc
class Delivery(minutes):
    this.minutes = minutes
Delivery(30)
Delivery(25)
late = Delivery(35)
scatter = Delivery.stdev(delivery -> delivery.minutes)
assert(scatter, 4.08248290463863)
late.minutes = 90
Delivery(40)
assert(scatter, 25.829972899714782)
```

- [NUC 123](docs/nuc-0123.md) adds `variance()` and `stdev()`, with and
  without a selector, to lists and class instance lists.
  `Delivery.stdev(delivery -> delivery.minutes)` is the population standard
  deviation of the delivery times: the square root of their mean squared
  distance from their mean.
- `scatter` is a live declaration, so a slower delivery and a new order both
  update it. The distances are taken from the mean, which keeps the spread
  of large values where the mean of the squares minus the square of the mean
  cancels it, and `variance()` gives the square of the same spread. See the
  [root contract](nucleoid.spec.md#list-and-population-variances-and-standard-deviations).

## List and population quantiles

**The ninetieth percentile keeps the slow tail of response times live**

```nuc
class Request(millis):
    this.millis = millis
Request(120)
Request(80)
spike = Request(300)
Request(95)
Request(110)
Request(140)
p90 = Request.quantile(0.9, request -> request.millis)
assert(p90, 220)
spike.millis = 100
Request(150)
assert(p90, 144)
```

- [NUC 124](docs/nuc-0124.md) adds `quantile(q)` and `quantile(q, selector)`
  to lists and class instance lists.
  `Request.quantile(0.9, request -> request.millis)` is the time that nine in
  ten requests stay within: the rank `0.9` lies halfway between the fifth and
  the sixth of the six sorted times, so the result interpolates between them,
  as NumPy's and pandas' `quantile` do.
- `p90` is a live declaration. Once the spike settles at 100 ms the slow tail
  shrinks, and a new 150 ms request moves the rank between the sixth and the
  seventh sorted time, which gives `0.6 * 140 + 0.4 * 150`. See the
  [root contract](nucleoid.spec.md#list-and-population-quantiles).

## Stepped slices

**Stepped slices deal the chores round-robin as roommates move in**

```nuc
chores = ["dishes", "laundry", "trash", "floors", "plants", "mail"]
class Roommate(turn):
    this.turn = turn
$Roommate.duties = chores[$Roommate.turn::Roommate.length]
ana = Roommate(0)
ben = Roommate(1)
assert([ana.duties, ben.duties], [["dishes", "trash", "plants"], ["laundry", "floors", "mail"]])
cy = Roommate(2)
chores.push("cooking")
assert([ana.duties, cy.duties], [["dishes", "floors", "cooking"], ["trash", "mail"]])
```

- [NUC 125](docs/nuc-0125.md) adds a step to slices:
  `SEQUENCE[start:stop:step]` takes every step-th item from the start, and a
  negative step walks backward, as Python's slices do.
  `chores[$Roommate.turn::Roommate.length]` starts at each roommate's turn and
  steps by the number of roommates, which deals the chores round-robin.
- `duties` is a class-level rule, so every roommate keeps a share of its own.
  When Cy moves in, the step grows to 3 and every share is dealt again, and
  the new chore joins the share whose turn it falls on. See the
  [root contract](nucleoid.spec.md#stepped-slices).

## Repeat-until loops

**Repeat-until loops move a lift to the next call**

```nuc
class Lift(floor):
    this.floor = floor
lift = Lift(1)
calls = [1, 4, 6]
stopped = calls.includes(lift.floor)
repeat: lift.floor += 1
until stopped
assert(lift.floor, 4)
calls.push(2)
assert([lift.floor, stopped], [4, true])
```

- [NUC 126](docs/nuc-0126.md) adds `repeat:` with an indented or same-line
  body, followed by `until CONDITION` on its own line after the body: the
  exit-controlled sibling of `while`. The body runs first, and the condition
  is tested after every iteration with the truthiness of `if`, so the body
  always runs at least once.
- The lift waits at a call on floor 1, so `stopped` already holds, yet the
  loop moves it on: one floor at a time, until `stopped`, a standing rule
  that follows every move, holds again at floor 4. A `while not stopped:`
  loop would not move it at all. The loop runs once, imperatively: it leaves
  no standing rule and does not run again when a new call arrives. A loop
  still unfinished after 100,000 iterations raises
  `TypeError("Loop did not terminate")` and rolls back, and `repeat` and
  `until` stay ordinary names everywhere else. See the
  [root contract](nucleoid.spec.md#exit-controlled-repeat-until-loops).

## Origins and outcomes of reasoning selections

**Origins and outcomes show where a change of pressure enters and which alarms it ends at**

```nuc
pressure = 5
flow = 3
temperature = 70
strain = pressure * flow
leak = flow > 2 && pressure > 4
overheat = temperature + strain > 80
shutdown = pressure > 9 || overheat
enters = pressure |> affects |> origins
alarms = pressure |> affects |> outcomes
assert(enters.map(step -> step.node), ["strain", "leak"])
assert(alarms.map(step -> step.node), ["leak", "shutdown"])
leak = flow > 2 && strain > 12
panel = [leak, shutdown]
assert([enters.map(step -> step.node), alarms.map(step -> step.node)], [["strain"], ["panel"]])
```

- [NUC 128](docs/nuc-0128.md) adds the reasoning stages `|> origins` and
  `|> outcomes`, which keep the two ends of a selection.
  `pressure |> affects |> origins` keeps where a change of the pressure
  enters the model: the strain and the leak check, which read it and rest
  on nothing else it moves. The shutdown reads the pressure too, but it
  also rests on the overheat, which the pressure moves through the strain.
- `pressure |> affects |> outcomes` keeps where the change ends: the leak
  check and the shutdown, which nothing reads. Both stay live: once the
  leak check reads the strain, the change enters at the strain alone, and
  once a panel shows both alarms, it ends at the panel. See the
  [root contract](nucleoid.spec.md#origins-and-outcomes-of-reasoning-selections).

## List and population zipping

**Zip weighs every grade by its credits for a live grade point average**

```nuc
grades = [4, 4, 3]
credits = [3, 2, 3]
gpa = grades.zip(credits, (grade, credit) -> grade * credit).sum() / credits.sum()
assert(gpa, 3.625)
grades.push(2)
credits.push(4)
assert(gpa, 3.0833333333333335)
```

- [NUC 129](docs/nuc-0129.md) adds `zip(other)` and `zip(other, combine)` to
  lists and class instance lists. `grades.zip(credits, ...)` pairs each grade
  with the credits at the same position and weighs it with the combiner, as
  Python's `zip`, Kotlin's `zip` with a transform and lodash's `zipWith` pair
  parallel sequences.
- `gpa` is a live declaration, so a new course and its credits update it. The
  two top grades carry different credits, which a spelling that finds
  positions with `indexOf` would confuse, and `zip` stops at the shorter
  sequence, so a grade waiting for its credits counts once they arrive. See
  the [root contract](nucleoid.spec.md#list-and-population-zipping).

## Reversal method aliases

**Reversal methods keep an undo history newest first**

```nuc
edits = ["draft", "trim intro"]
undo = edits.reversed()
top = edits.toReversed()[0]
assert([undo, top], [["trim intro", "draft"], "trim intro"])
edits.push("fix typo")
assert([undo, top, edits.length], [["fix typo", "trim intro", "draft"], "fix typo", 3])
```

- [NUC 131](docs/nuc-0131.md) adds `reversed()`, as Kotlin and Swift write
  it, and `toReversed()`, as JavaScript writes it, to lists and class
  instance lists, and `reversed()` and `reverse()`, as Kotlin and Ruby write
  them, to strings. On a list they are exactly the accepted `reverse()`,
  which returns a new list and leaves its receiver unchanged, and on a string
  exactly `text[::-1]`, which reverses its characters.
- `undo` and `top` are live declarations over the history, so the newest edit
  comes first after every push, while `edits` keeps the order the edits were
  made in. See the
  [root contract](nucleoid.spec.md#reversal-method-aliases).

## Edge lists of reasoning selections

**Edges draws the wiring behind a heat alarm**

```nuc
temp = 31
humidity = 70
heat = temp > 30
damp = humidity > 60
alarm = heat && damp
wiring = (alarm |> why |> edges).map(edge -> edge.join(" -> "))
assert(wiring, ["heat -> alarm", "damp -> alarm", "temp -> heat", "humidity -> damp"])
wind = 4
alarm = heat && damp && wind < 10
assert(wiring, ["heat -> alarm", "damp -> alarm", "wind -> alarm", "temp -> heat", "humidity -> damp"])
```

- [NUC 133](docs/nuc-0133.md) adds the final reasoning stage `|> edges`,
  which lists the dependency edges of a selection's steps: for each step,
  in the selection's order, one `[input, node]` pair for every input the
  step reads. `alarm |> why |> edges` gives the edges of the alarm's
  explanation, and mapping each pair to an arrow draws it.
- The pairs are the ones the steps' `from` lists record, and they stay live
  the way the explanation does: once the alarm also reads the wind, the
  wind's edge joins the wiring. See the
  [root contract](nucleoid.spec.md#edge-lists-of-reasoning-selections).

## Input counts of reasoning selections

- [NUC 145](docs/nuc-0145.md) adds the final stage `selection |> indegrees`,
  exactly `(selection).map(step -> step.from.length)` for that graph
  selection. `alarm |> why |> indegrees` reports how many recorded inputs
  each explanation step has, in its order; an alarm with two direct inputs
  starts with `2`, and one that also reads wind starts with `3`.
- Counts include inputs outside the selection, stay reactive through
  equal-valued rewiring, give `0` for zero-input steps and `[]` for an empty
  selection. The stage keeps the same source coercion, observer exclusion,
  shadowing and final-projection boundaries as `nodes`, `holds` and `edges`.
  See the [root contract](nucleoid.spec.md#input-counts-of-reasoning-selections)
  and its two executed, behavior-equivalent specification/reference cases.

## Reactive list flattening

**Flat turns nested lists into one live list**

```nuc
weeks = [["mon", "tue"], ["wed"]]
days = weeks.flat()
assert(days, ["mon", "tue", "wed"])
weeks.push(["thu", "fri"])
assert(days, ["mon", "tue", "wed", "thu", "fri"])
```

- [NUC 103](docs/nuc-0103.md) adds JavaScript's `flat` to lists
  and class populations: `weeks.flat()` is exactly
  `weeks.flatMap(v => v)`, and `weeks.flat(2)` flattens two levels, as two
  such steps do. `flat(0)` copies, and `flat(Number.POSITIVE_INFINITY)`
  flattens every level.
- `days` stays live like its `flatMap` spelling, so another week of days
  extends it. See the
  [root contract](nucleoid.spec.md#reactive-list-flattening).

## Membership tests

**Membership tests read in the order they are said**

```nuc
allowed = ["new", "paid"]
status = "paid"
open = status in allowed
closed = status not in allowed
assert([open, closed], [true, false])
allowed = ["new"]
assert([open, closed], [false, true])
```

- [NUC 97](docs/nuc-0097.md) adds `item in collection` and
  `item not in collection`, the shorter spellings of
  `collection.includes(item)` and `!collection.includes(item)` for lists,
  classes and strings. Both stay live, so changing `allowed` re-evaluates
  `open` and `closed`.
- A declaration over a null collection holds `null` until the collection is
  set, and any other value, such as a number or an object, raises
  `TypeError("<collection> is not a collection")`. `in` keeps its `for`,
  comprehension and quantifier readings. See the
  [root contract](nucleoid.spec.md#membership-tests).

## Every and predicate sentences

**Every states a class-level claim as it is said**

```nuc
class Human(name: str):
    this.name = name
every Human is mortal
every Human.legs is 2
socrates = Human("Socrates")
assert([socrates.mortal, socrates.legs], [true, 2])
assert(every h in Human: h.mortal, true)
```

- [NUC 98](docs/nuc-0098.md) reads `every Human` as the class reference
  `$Human`, so `every Human.legs is 2` is the class-level rule
  `$Human.legs = 2`, and `every h in Human: h.mortal` as the quantifier
  `all h in Human: h.mortal`.
- Inside an if statement `every Human` raises
  `SyntaxError("Use all instead of every inside if")` before the program
  runs, so a condition reads `if any Human.age > 60:` and the rule it guards
  `all Human.senior = true`.
- The statement `every Human is mortal`, like `$Human is mortal`, states
  `$Human.mortal = true` for every instance, and `why` reports it as that
  rule. Elsewhere `every` stays an ordinary name, so `xs.every(...)` and a
  variable named `every` work as before. See the
  [root contract](nucleoid.spec.md#every-quantifiers-class-references-and-predicate-sentences).

## Abbreviated membership tests

**Abbreviated membership tests admit members and their guests**

```nuc
members = ["ann"]
guests = ["bob"]
name = "bob"
admitted = name in members or in guests
fee = name in members ? 2 : 5
assert: [admitted, fee], [true, 5]
name = "cid"
assert: admitted, false
members.push("cid")
[admitted, fee]
# return: [true,2]
```

- [NUC 255](docs/nuc-0255.md) lets a membership test after `and`, `or`,
  `&&` or `||` leave out its left operand when the comparison written last
  before it has the same one, as abbreviated combined comparisons do:
  `name in members or in guests` is `name in members or name in guests`,
  and `not in` and `!in` abbreviate the same way.
- The parser builds the written-out tests, so `admitted` follows `name` and
  both lists, and `why` reports the written-out rule. See the
  [root contract](nucleoid.spec.md#abbreviated-membership-tests).

## Colon-free implicit iterator suites

**Named iterator suites use indentation without a colon**

```nuc
class Parcel(weight):
    this.weight = weight
light = Parcel(4)
heavy = Parcel(7)
total = 0
for Parcel
    total += it.weight
assert(total, 11)
```

- `for Parcel` uses the same one-shot population snapshot, local `it` and
  imperative suite as `for Parcel:`. The optional colon never replaces the
  accepted spelling or broadens the source expression.
- See [NUC 127](docs/nuc-0127.md) and the
  [root contract](nucleoid.spec.md#implicit-iterator-indented-loops).

## Rust string boundary method aliases

**Rust boundary methods keep file flags live**

```nuc
class File(name):
    this.name = name
$File.draft = $File.name.starts_with("draft_")
$File.table = $File.name.ends_with(".csv")
file = File("draft_report.csv")
assert([file.draft, file.table], [true, true])
file.name = "notes.txt"
assert([file.draft, file.table], [false, false])
[file.draft, file.table]
# return: [false,false]
```

- [NUC 132](docs/nuc-0132.md) adds Rust's familiar `starts_with` and
  `ends_with` names for the accepted string boundary queries. Each file's
  flags follow its name through the same class-rule dependencies.
- The first argument converts to Nucleoid text; missing arguments test
  `"undefined"` and further arguments are evaluated and ignored. Rust's
  pattern traits and static typing are not introduced. All accepted
  JavaScript and Python spellings remain available.
- See the [root contract](nucleoid.spec.md#rust-string-boundary-method-aliases).

## NumPy and pandas method aliases

**NumPy and pandas names keep a network's typical uptime, joint uptime and sites live**

```nuc
class Link(site, up):
    this.site = site
    this.up = up
Link("east", 0.5)
Link("west", 0.75)
typical = Link.mean(link -> link.up)
joint = Link.prod(link -> link.up)
sites = Link.unique(link -> link.site)
assert([typical, joint, sites], [0.625, 0.375, ["east", "west"]])
Link("east", 0.5)
[typical, joint, sites]
# return: [0.5833333333333334,0.1875,["east","west"]]
```

- [NUC 239](docs/nuc-0239.md) adds the method names of NumPy and pandas to
  lists and class instance lists, as names of the accepted queries: `mean`
  is `average`, `prod` is `product` and `unique` is `distinct`.
- `typical`, `joint` and `sites` are declarations, so the new link joins
  all three: `mean` averages the uptimes, `prod` multiplies them into the
  joint uptime of independent links, and `unique` lists each site once, in
  the order of first appearance, as pandas' `unique` does. See the
  [root contract](nucleoid.spec.md#numpy-and-pandas-method-aliases).

## Unknown constructor arguments as properties

**Unknown constructor arguments become live properties**

```nuc
class Product(name):
    this.name = name
$Product.total = $Product.price * $Product.quantity
item = Product(name="pen", price=2, quantity=3)
assert(item, {"id": "item", "name": "pen", "price": 2, "quantity": 3, "total": 6})
item.quantity = 5
assert(item.total, 10)
item.total
# return: 10
```

- [NUC 136](docs/nuc-0136.md) turns a constructor label that names no
  parameter into a property: the call acts as if the constructor declared
  the name and assigned `this.<name> = <name>` after its own statements.
  The class declares only what its constructor uses, and the class-level
  rule reads `price` and `quantity` like any other property.
- Positional calls, declared labels and the binding errors for repeated
  labels are unchanged. See the
  [root contract](nucleoid.spec.md#unknown-constructor-arguments-as-properties).

## Integer range literals

**Ranges keep a shift's hours in step with its bounds**

```nuc
open = 9
close = 13
hours = open..<close
assert(hours, [9, 10, 11, 12])
close = 15
assert([hours.length, hours.sum()], [6, 69])
hours
# return: [9,10,11,12,13,14]
```

- [NUC 148](docs/nuc-0148.md) adds two range operators: `START..<END` lists
  the integers from `START` up to, but not including, `END`, and
  `START..=END` lists them through `END`. A range is an ordinary list, so
  `hours.length` and `hours.sum()` read it as they read a list literal.
- `hours = open..<close` is a standing declaration, so the hours follow the
  shift's bounds when it is extended. Both bounds must be integers, a range
  holds at most 100,000 items, and `close..<open` is empty. See the
  [root contract](nucleoid.spec.md#integer-range-literals).

## Population instance removal

**Removing a car keeps a parking lot's free spaces live**

```nuc
class Car(plate, level):
    this.plate = plate
    this.level = level
capacity = 3
free = capacity - Car.length
upstairs = Car.filter(car -> car.level == 2).map(car -> car.plate)
van = Car("AB-12", 1)
cab = Car("CD-34", 2)
bus = Car("EF-56", 2)
assert([free, upstairs], [0, ["CD-34", "EF-56"]])
Car.remove(cab)
assert([free, upstairs], [1, ["EF-56"]])
Car.map(car -> car.plate)
# return: ["AB-12","EF-56"]
```

- [NUC 162](docs/nuc-0162.md) adds `Name.remove(instance)`, which removes
  an instance from its class's population in one statement: it deletes
  every property the instance holds and then the instance, as
  `delete cab.level`, `delete cab.plate` and `delete cab` do.
- The free spaces and the cars upstairs are standing declarations over the
  population, so they follow the departing car, while `delete cab` alone
  would still raise `TypeError("Cannot delete object 'cab'")` as long as
  the car holds its plate and level. See the
  [root contract](nucleoid.spec.md#population-instance-removal).

## Distances of reasoning selections

**Distances tell an alarm's direct causes from the readings behind them**

```nuc
temp = 31
humidity = 70
heat = temp > 30
damp = humidity > 60
alarm = heat && damp
layers = alarm |> why |> distances
assert(layers, [0, 1, 1, 2, 2])
wind = 4
alarm = heat && damp && wind < 10
layers
# return: [0,1,1,1,2,2]
```

- [NUC 164](docs/nuc-0164.md) adds the final reasoning stage `|> distances`,
  which gives each step of a selection its distance: the number of
  dependency edges between the step and where the walk that selected it
  began. `alarm |> why |> distances` puts the alarm at 0, the heat and the
  damp it reads directly at 1, and the readings behind them at 2.
- The distances stay live the way the explanation does: once the alarm also
  reads the wind, the wind joins the direct causes at 1, while the
  temperature and the humidity stay two steps away. See the
  [root contract](nucleoid.spec.md#distances-of-reasoning-selections).

## Population clearing

**Clearing a closed day's orders keeps a till's takings live**

```nuc
class Order(item, price):
    this.item = item
    this.price = price
open = Order.length
takings = Order.map(order -> order.price).reduce((total, price) -> total + price, 0)
Order("tea", 4)
Order("jam", 6)
assert([open, takings], [2, 10])
Order.clear()
assert([open, takings], [0, 0])
Order("rye", 5)
[open, takings]
# return: [1,5]
```

- [NUC 167](docs/nuc-0167.md) adds `Name.clear()`, which removes every
  instance in a class's population in one statement, each with every
  property it holds, as `Name.remove(instance)` removes one.
- The open orders and the takings are standing declarations over the
  population, so they follow the closed day down to zero and the first order
  of the next day. Without `clear`, the day closes with a loop,
  `for order in Order: Order.remove(order)`. See the
  [root contract](nucleoid.spec.md#population-clearing).

## Entries of reasoning selections

**Entries explain a delivery fee with the value of each part**

```nuc
base = 5
distance = 12
weight = 3
fee = base + distance * 2 + weight
parts = why fee |> stated |> entries
assert(parts, [["base", 5], ["distance", 12], ["weight", 3]])
weight = 8
assert(parts, [["base", 5], ["distance", 12], ["weight", 8]])
fee = base + distance * 2
parts
# return: [["base",5],["distance",12]]
```

- [NUC 169](docs/nuc-0169.md) adds the final reasoning stage `|> entries`,
  which gives each step of a selection as a `[node, holds]` pair: the
  step's name and the value it holds. `why fee |> stated |> entries` lists
  the facts the fee rests on, each with its value, which `|> nodes` and
  `|> holds` give only as two separate lists.
- The pairs stay live the way the explanation does: a heavier parcel
  changes the weight's value, and once the fee no longer reads the weight,
  its pair leaves the list. See the
  [root contract](nucleoid.spec.md#entries-of-reasoning-selections).

## Predicate population removal

**Removing cancelled bookings keeps a hotel's free rooms live**

```nuc
class Booking(guest, nights, cancelled):
    this.guest = guest
    this.nights = nights
    this.cancelled = cancelled
rooms = 3
free = rooms - Booking.length
stays = Booking.map(booking -> booking.nights).reduce((total, count) -> total + count, 0)
Booking("ana", 2, false)
Booking("bo", 3, true)
Booking("cy", 1, true)
assert([free, stays], [0, 6])
Booking.removeWhere(booking -> booking.cancelled)
assert([free, stays], [2, 2])
Booking("di", 4, false)
[free, stays]
# return: [1,6]
```

- [NUC 172](docs/nuc-0172.md) adds `Name.removeWhere(predicate)`, which
  removes every instance of a class's population that a predicate holds
  for, in one statement, each with every property it holds, as
  `Name.remove(instance)` removes one.
- The free rooms and the nights booked are standing declarations over the
  population, so they follow the cancelled bookings out and the next
  booking in. Without `removeWhere`, the cancellations leave in a loop,
  `for booking in Booking.filter(booking -> booking.cancelled): Booking.remove(booking)`.
  See the [root contract](nucleoid.spec.md#predicate-population-removal).

## Guarded for loops

**Guarded loops cool only the rooms above a limit**

```nuc
class Room
Room(temp=29)
Room(temp=21)
hot = Room.count(room -> room.temp > 25)
cooled = 0
def cool(limit): for room in Room if room.temp > limit: room.temp -= 2; cooled += 1
cool(25)
assert: [hot, cooled], [1, 1]
cool(20)
[hot, cooled]
# return: [0,3]
```

- [NUC 174](docs/nuc-0174.md) lets an explicit `for` header take a guard,
  as a comprehension's `for` clause does: the body runs only for the items
  for which the condition after `if` holds. The loop means exactly
  `for room in Room: if room.temp > limit: ...`.
- The guard is tested once for each room each time `cool` runs:
  `cool(25)` cools only the room at 29 degrees, which stays above 25 at 27,
  and `cool(20)` cools both rooms, so `cooled` counts three coolings and
  `hot` follows every change. See the
  [root contract](nucleoid.spec.md#guarded-for-loops).

## Instances from object entries

**A logged reading becomes an instance that converts its temperature**

```nuc
class Reading(f): this.c = (f - 32) * 5 / 9
$Reading.hot = $Reading.c > 30
log = [{room: "attic" f: 95 at: 9 by: "a1"}, {room: "cellar" f: 50 at: 9 by: "c1"}]
peak = Reading.from(log.find(r -> r.f > 90))
log[0].f = 104
[peak, log[0]]
# return: [{"at":9,"by":"a1","c":35,"hot":true,"id":"peak","room":"attic"},{"at":9,"by":"a1","f":104,"room":"attic"}]
```

- [NUC 218](docs/nuc-0218.md) adds `Name.from(source)` to declared classes:
  it creates one new instance from the entries of the object `source`,
  exactly as the constructor call with those entries as named arguments,
  here `Reading(room="attic", f=95, at=9, by="a1")`, would.
- The entry `f` names the constructor's parameter, so it binds it and the
  constructor derives `c`; `room`, `at` and `by` become properties, and the
  class-level rule adds `hot`. The assignment names the instance `peak`,
  which holds the values it was given, so a later reading of 104 in the log
  leaves it as it was. See the
  [root contract](nucleoid.spec.md#instances-from-object-entries).

## Population find-or-create

**A visit that corrects the birth year moves to the record of the patient born then**

```nuc
class Patient
class Visit
$Visit.patient = Patient.findOrCreate({name: $Visit.name born: $Visit.born}, {since: $Visit.day})
Visit(name="Ann Lee", born=1990, day=1)
v = Visit(name="Ann Lee", born=2001, day=2)
v.born = 1990
[v.patient == Visit[0].patient, v.patient.since, Patient.length]
# return: [true,1,2]
```

- [NUC 227](docs/nuc-0227.md) adds `Name.findOrCreate(match)` and
  `Name.findOrCreate(match, defaults)` to declared classes: the call returns
  the first instance whose properties equal every entry of `match`, and
  otherwise creates one from the entries of `match` and then `defaults`, as
  `Name.from` creates it.
- Each visit runs the class-level rule. The first visit creates Ann's
  record of 1990 with its day as `since`, and the second creates a record of
  2001. Correcting the second visit's birth year moves it to the first
  record, which keeps the `since` it was created with, and the record of
  2001 stays. See the
  [root contract](nucleoid.spec.md#population-find-or-create).

## Comma-free named arguments

**Named arguments describe each room without commas**

```nuc
class Room
den = Room(temp=18 target=20)
cold = Room.count(room -> room.temp < room.target)
assert: cold, 1
den.temp = 22
assert: cold, 0
Room(temp=15 target=19)
cold
# return: 1
```

- [NUC 175](docs/nuc-0175.md) lets a named argument follow another without
  a comma, as an explicit object property follows another:
  `Room(temp=18 target=20)` means exactly `Room(temp=18, target=20)`. Each
  name and its `=` already mark where the next argument begins.
- `cold` counts the rooms below their target and follows every change:
  warming the den to 22 degrees leaves no room cold, and the room that
  arrives at 15 degrees for a target of 19 makes one cold again. Positional
  arguments and method calls keep their commas. See the
  [root contract](nucleoid.spec.md#comma-free-named-arguments).

## Semicolon-separated argument rows

**Argument rows add one item per row**

```nuc
class Item
Item(qty=2, price=3; qty=1, price=5).map(item -> item.qty * item.price)
# return: [6,5]
```

- [NUC 229](docs/nuc-0229.md) lets one call take several rows of arguments
  separated by `;`, as a list literal takes rows since
  [NUC 199](docs/nuc-0199.md): `Item(qty=2, price=3; qty=1, price=5)` means
  exactly `[Item(qty=2, price=3), Item(qty=1, price=5)]`.
- Each row builds an item of its own, so one call states a whole table of
  facts, and the call gives the list of the items it built, which `map`
  reads. Functions and methods take rows too. See the
  [root contract](nucleoid.spec.md#semicolon-separated-argument-rows).

## Transitive property paths

**Transitive paths keep a site ready as its links change**

```nuc
class Page
about = Page(live=true)
home = Page(links=[about])
ready = all p in home.links+: p.live
assert: ready, true
about.links = [home]
assert: ready, false
home.live = true
ready
# return: true
```

- [NUC 179](docs/nuc-0179.md) adds the transitive property paths
  `OBJECT.NAME+` and `OBJECT.NAME*`. `home.links+` lists every page that
  following `links` one or more times from `home` reaches, nearest first and
  each page once, and `home.links*` lists `home` itself first. A list of
  links fans out to its pages, and a page already reached is not followed
  again, so the walk ends even where the links go round in a circle.
- `ready` holds when every page that the home page leads to is live, and it
  follows every link it read. The about page is live, so the site starts
  ready. Once the about page links back to the home page, the home page is
  reached as well, and the site waits until it goes live too. See the
  [root contract](nucleoid.spec.md#transitive-property-paths).

## Multi-property transitive paths

**Multi-property paths keep a release ready as its tasks and blockers change**

```nuc
class Task
review = Task(done=true)
code = Task()
release = Task(tasks=[code], blockedBy=review)
ready = all t in release.(tasks, blockedBy)+: t.done
assert: ready, false
code.done = true
assert: ready, true
spec = Task()
review.blockedBy = spec
ready
# return: false
```

- [NUC 226](docs/nuc-0226.md) adds the transitive paths over several
  properties `OBJECT.(NAME, NAME)+` and `OBJECT.(NAME, NAME)*`.
  `release.(tasks, blockedBy)+` lists every task that following `tasks` or
  `blockedBy`, one or more times, reaches from the release, nearest first
  and each task once. A list of tasks fans out to its tasks, and a task
  already reached is not followed again.
- `ready` holds when every task that the release waits on is done, and it
  follows every link it read. The code is not done yet, so the release
  waits; once it is, the release is ready, until the review it is blocked
  by gets blocked by a new spec that is not done. See the
  [root contract](nucleoid.spec.md#multi-property-transitive-paths).

## Multi-axis subscripts

**Multi-axis subscripts read the down words of a crossword**

```nuc
rows = ["bats", "aloe", "dent"]
down = [0, 1, 2, 3].map(c -> rows[:, c].join(""))
assert: down, ["bad", "ale", "ton", "set"]
rows = ["hats", "aloe", "dent"]
down
# return: ["had","ale","ton","set"]
```

- [NUC 180](docs/nuc-0180.md) adds multi-axis subscripts
  `VALUE[AXIS, AXIS, ...]`, the axis-per-comma subscripts of NumPy, Julia
  and MATLAB. Each axis is an index or a slice, applied from the outside
  in: `rows[1, 2]` reads `rows[1][2]`, and a slice axis keeps the items it
  takes and applies the remaining axes to each of them, so `rows[:, c]`
  reads column `c`, one letter from every row.
- `down` spells the crossword's down words, one for each column, and
  follows every change: once the first across word is "hats", the first
  down word is "had". Each column is chosen by the callback's own parameter
  `c`, which a nested callback such as `rows.map(r -> r[c])` cannot read.
  See the [root contract](nucleoid.spec.md#multi-axis-subscripts).

## Destructured list parameters

**Destructured list parameters score a league table**

```nuc
scores = [[2, 1], [0, 0], [3, 1]]
points = scores.sum([home, away] -> home > away ? 3 : home == away)
assert: points, 7
scores.push([1, 1])
points
# return: 8
```

- [NUC 182](docs/nuc-0182.md) adds list patterns as parameters. A
  parameter written `[home, away]` takes one argument and names its items
  by position: `home` reads the item at position 0 and `away` the item at
  position 1, as `score[0]` and `score[1]` would. A pattern stands alone
  before an arrow, as here, or among the other parameters of a lambda, a
  function or a method.
- `points` gives three points for each home win and one for each draw, as
  `sum` counts `home == away` as `1` or `0`, and follows every change: the
  draw that `push` adds raises it from 7 to 8. The names are locals of each
  call, as parameters are. See the
  [root contract](nucleoid.spec.md#destructured-list-parameters).

## Kotlin aggregate method aliases

**Kotlin aggregate names keep the revenue and the largest and smallest orders live**

```nuc
class Order(total): this.total = total
Order(30)
Order(45)
revenue = Order.sumOf(o -> o.total)
largest = Order.maxOf(o -> o.total)
smallest = Order.minOf(o -> o.total)
assert: [revenue, largest, smallest], [75, 45, 30]
Order(20)
[revenue, largest, smallest]
# return: [95,45,20]
```

- [NUC 183](docs/nuc-0183.md) adds Kotlin's `sumOf`, `maxOf` and `minOf` as
  method aliases of `sum`, `max` and `min` on lists and class populations:
  `Order.sumOf(o -> o.total)` is exactly `Order.sum(o -> o.total)`, with the
  same arguments, result, liveness and errors.
- `revenue`, `largest` and `smallest` follow every order: the order of 20
  raises the revenue to 95 and becomes the smallest. An empty list or class
  gives `0`, `-Infinity` and `Infinity`, as `sum`, `max` and `min` do. See
  the [root contract](nucleoid.spec.md#kotlin-aggregate-method-aliases).

## List and population chunks

**Chunks keep a cinema's seats in rows of three**

```nuc
seats = ["A1", "A2", "A3", "B1", "B2"]
rows = seats.chunk(3)
assert: rows, [["A1", "A2", "A3"], ["B1", "B2"]]
seats.push("B3", "C1")
rows
# return: [["A1","A2","A3"],["B1","B2","B3"],["C1"]]
```

- [NUC 184](docs/nuc-0184.md) adds `chunk(size)` to lists and class
  instance lists. `seats.chunk(3)` splits the seats, in order, into
  consecutive rows of three, as lodash's `chunk`, Kotlin's `chunked` and
  Python's `itertools.batched` split a sequence; the last row holds the
  seats that remain and may be shorter.
- `rows` is live: B3 completes the second row and C1 starts a third. On a
  class, `Seat.chunk(3)` splits its instances in the order they were
  created, and each row holds the instances themselves. A size that is not a
  positive whole number raises
  `TypeError("chunk expects a positive whole number")`. See the
  [root contract](nucleoid.spec.md#list-and-population-chunks).

## Swift boundary and predicate method aliases

**Swift method names keep a release gate live**

```nuc
branch = "release/2.4"
build = "app-2.4.zip"
checks = [{ok: true}, {ok: false}]
gate = [branch.hasPrefix("release/"), build.hasSuffix(".zip"), checks.allSatisfy(c -> c.ok)]
assert: gate, [true, true, false]
checks.pop()
gate
# return: [true,true,true]
```

- [NUC 186](docs/nuc-0186.md) adds Swift's `hasPrefix` and `hasSuffix` to
  strings, as names of `startsWith` and `endsWith`, and `allSatisfy` to
  lists and class populations, as a name of `every`:
  `checks.allSatisfy(c -> c.ok)` is exactly `checks.every(c -> c.ok)`, with
  the same arguments, result, liveness and errors.
- `gate` follows every change: once the failing check is popped, every
  check passes. An empty list or class satisfies `allSatisfy`, as it
  satisfies `every`. See the
  [root contract](nucleoid.spec.md#swift-boundary-and-predicate-method-aliases).

## Implicit targets in class-level conditionals

**Implicit targets state an order's perks once**

```nuc
class Order
if $Order.vip:
    .tier is gold
    .shipping is 0
    .gift = "mug"
    .points is 2
    .support = "phone"
o = Order()
assert: [o.tier, o.shipping], [undefined, undefined]
o.vip = true
[o.tier, o.shipping, o.gift, o.points, o.support]
# return: ["gold",0,"mug",2,"phone"]
```

- [NUC 188](docs/nuc-0188.md) lets a class-level conditional name its class
  once. In the suite of `if $Order.vip:`, an assignment that begins with a
  dot states a property of that class: `.tier is gold` is
  `$Order.tier is gold` and `.gift = "mug"` is `$Order.gift = "mug"`.
- The suite is the same live rule as its written-out spelling: `o` has no
  perks until it turns VIP, and then every line applies to it. `else` and
  nested suites keep the class; function and class bodies do not. See the
  [root contract](nucleoid.spec.md#implicit-targets-in-class-level-conditionals).

## None quantifiers

**None quantifiers keep recalled products off the shelf**

```nuc
class Product
eggs = Product(recalled=true, listed=true)
safe = none p in Product: p.recalled && p.listed
stocked = none p in Product: p.listed && p.empty
assert: [safe, stocked], [false, true]
milk = Product(listed=true, empty=true)
assert: stocked, false
eggs.listed = false
assert: safe, true
milk.listed = false
stocked
# return: true
```

- [NUC 189](docs/nuc-0189.md) adds the quantifier
  `none NAME in COLLECTION: CONDITION` beside `all`, `any` and the counts.
  It holds when the condition holds for no member: `safe` while no recalled
  product is listed, and `stocked` while no listed product is empty.
- Both claims stay live. The listed recalled eggs break `safe` and the
  empty milk breaks `stocked`; taking each off the shelf mends its claim.
  See the [root contract](nucleoid.spec.md#none-quantifiers).

## Uniqueness quantifiers

**Uniqueness quantifiers keep one shipping address on every order**

```nuc
class Order
class Address
a = Order()
b = Order()
Address(order=a)
home = Address(order=a)
$Order.ships = one d in Address: d.order == $Order
assert: [a.ships, b.ships], [false, false]
home.order = b
assert: [a.ships, b.ships], [true, true]
Address(order=b)
[a.ships, b.ships]
# return: [true,false]
```

- [NUC 245](docs/nuc-0245.md) adds the quantifier
  `one NAME in COLLECTION: CONDITION` beside `all`, `any`, `none` and the
  counts. It holds when exactly one member meets the condition, as
  `exactly 1` does: `ships` holds for an order with exactly one address.
- The class-level rule stays live for every order. Moving the home address
  to `b` leaves each order one address, and a second address for `b`
  breaks its claim. See the
  [root contract](nucleoid.spec.md#uniqueness-quantifiers).

## List transposition

**Transposition keeps the months of a sales table live**

```nuc
sales = [[3, 5, 2], [4, 1, 6], [2, 2, 2]]
months = sales.transpose()
assert: months, [[3, 4, 2], [5, 1, 2], [2, 6, 2]]
sales.push([1, 0, 4])
months.map(m -> m.sum())
# return: [10,8,14]
```

- [NUC 190](docs/nuc-0190.md) adds `transpose()` to lists of rows. Each row
  of `sales` is a product and each column a month, so `sales.transpose()`
  lists the months, each with every product's sales.
- `months` is live: a new product's row adds its sales to every month, and
  `m.sum()` then totals each month. The rows must be lists of one length, or
  `transpose` raises a `TypeError`. See the
  [root contract](nucleoid.spec.md#list-transposition).

## List and population windows

**Windows keep a three-day average of temperatures live**

```nuc
temps = [18, 24, 21, 27]
spans = temps.windows(3)
assert: spans, [[18, 24, 21], [24, 21, 27]]
temps.push(30)
spans.map(s -> s.average())
# return: [21,24,26]
```

- [NUC 192](docs/nuc-0192.md) adds `windows(size)` to lists and class
  instance lists. `temps.windows(3)` lists every run of three consecutive
  temperatures, so each window shares two days with the next.
- `spans` is live: the new reading adds a window, and `s.average()` turns
  every window into a three-day average. A list shorter than the size gives
  `[]`, and a size that is not a positive whole number raises a
  `TypeError`. See the
  [root contract](nucleoid.spec.md#list-and-population-windows).

## List copy method aliases

**Copies keep a game's move log live while a snapshot keeps the opening**

```nuc
moves = ["e4", "e5"]
log = moves.clone()
opening = moves.value.copy()
moves.push("Nf3")
assert: [log, opening], [["e4", "e5", "Nf3"], ["e4", "e5"]]
log.length
# return: 3
```

- [NUC 193](docs/nuc-0193.md) adds Python's `copy()`, Kotlin's `toList()`
  and Rust's `to_vec()` and `clone()` to lists and class instance lists, as
  names of the accepted `slice()` without arguments: a new list of the same
  items in the same order.
- `log` is a declaration, so its copy follows `moves` and takes in the new
  move. `opening` copies the `.value` snapshot, so it keeps the first two
  moves. See the
  [root contract](nucleoid.spec.md#list-copy-method-aliases).

## Ruby enumerable method aliases

**Ruby names keep a playlist's moods and its longest track live**

```nuc
class Track
Track(title="Intro", secs=95, tags=["live"])
Track(title="Ocean", secs=240, tags=["slow", "live"])
Track(title="Run", secs=180, tags=["fast"])
moods = Track.flat_map(t -> t.tags).uniq()
longest = Track.max_by(t -> t.secs).title
assert: [moods, longest], [["live", "slow", "fast"], "Ocean"]
Track(title="Epic", secs=420, tags=["slow", "epic"])
[moods, longest, Track.sort_by(t -> t.secs).map(t -> t.title)]
# return: [["live","slow","fast","epic"],"Epic",["Intro","Run","Ocean","Epic"]]
```

- [NUC 220](docs/nuc-0220.md) adds seven names of Ruby's `Enumerable` to
  lists and class instance lists, as names of the accepted queries:
  `flat_map` is `flatMap`, `max_by` is `maxBy`, `min_by` is `minBy`,
  `sort_by` is `sortBy`, `find_index` is `findIndex`, `uniq` is `distinct`
  and `detect` is `find`.
- `moods` and `longest` are declarations, so the new track joins both:
  `flat_map` gathers every track's tags before `uniq` drops the repeats,
  and `max_by` keeps the longest track. These are Ruby's names with the
  accepted meanings: `uniq(f)` gives the distinct values of `f`, as
  `distinct(f)` does, and `find_index` gives `-1` when nothing matches. See
  the [root contract](nucleoid.spec.md#ruby-enumerable-method-aliases).

## Character list method aliases

**Character lists keep a password's digits and distinct symbols live**

```nuc
password = "sun42sun"
symbols = password.chars()
digits = symbols.filter(c -> "0123456789".includes(c))
unique = password.ToCharArray().distinct().join("")
assert: [digits, unique, symbols.length], [["4", "2"], "sun42", 8]
password = "Moon2024!"
[digits, unique, symbols.length, symbols[0]]
# return: [["2","0","2","4"],"Mon204!",9,"M"]
```

- [NUC 225](docs/nuc-0225.md) adds Rust's and Ruby's `chars()`, Java's and
  Kotlin's `toCharArray()` and C#'s `ToCharArray()` to strings, as names of
  the accepted `split("")`: each gives a new list with one string for each
  character of the text, in order.
- `symbols`, `digits` and `unique` are declarations, so the new password
  derives them again: `filter` keeps its digits, `distinct` drops the
  repeated symbols, and `symbols.length` counts the characters as
  `password.length` does. Only a call without an argument maps, and only
  strings take the names. See the
  [root contract](nucleoid.spec.md#character-list-method-aliases).

## C# LINQ query method aliases

**LINQ names keep a shopping cart's total and its big items live**

```nuc
cart = [{name: "pen", price: 3}, {name: "lamp", price: 40}, {name: "mug", price: 12}]
total = cart.Sum(i => i.price)
big = cart.Where(i => i.price > 10).Select(i => i.name)
assert: [total, big], [55, ["lamp", "mug"]]
cart.push({name: "desk", price: 90})
[total, big, cart.Last(i => i.price < 20).name]
# return: [145,["lamp","mug","desk"],"mug"]
```

- [NUC 212](docs/nuc-0212.md) adds the names of C#'s LINQ query operators to
  lists and class instance lists, as names of the accepted queries:
  `Where` is `filter`, `Select` is `map`, `Sum` is `sum` and `Last` is
  `last`, among fourteen.
- `total` and `big` are declarations, so the new desk joins both: `Sum`
  totals the prices through its selector, and `Where` keeps the items over
  10 before `Select` takes their names. See the
  [root contract](nucleoid.spec.md#c-linq-query-method-aliases).

## C# List method aliases

**C# List names keep a playlist's short tracks live and find its last short one**

```nuc
tracks = [{title: "Intro", secs: 95}, {title: "Storm", secs: 310}, {title: "Calm", secs: 240}]
short = tracks.FindAll(t => t.secs < 300).ConvertAll(t => t.title)
assert: [short, tracks.Exists(t => t.secs > 300), tracks.FindIndex(t => t.secs > 200)], [["Intro", "Calm"], true, 1]
tracks.push({title: "Coda", secs: 120})
[short, tracks.FindLast(t => t.secs < 300).title]
# return: [["Intro","Calm","Coda"],"Coda"]
```

- [NUC 213](docs/nuc-0213.md) adds the query methods of C#'s `List<T>` to
  lists and class instance lists, as names of the accepted queries:
  `FindAll` is `filter`, `ConvertAll` is `map`, `Exists` is `some`,
  `FindIndex` is `findIndex` and `FindLast` is `findLast`, among ten.
- `short` is a declaration, so the pushed track joins it: `FindAll` keeps
  the tracks under five minutes before `ConvertAll` takes their titles, and
  `FindLast` finds the last of them. See the
  [root contract](nucleoid.spec.md#c-list-method-aliases).

## Kotlin list method aliases

**Kotlin list names keep a delivery route's next stop and its next legs live**

```nuc
route = [{stop: "depot", done: true}, {stop: "mill", done: false}, {stop: "farm", done: false}, {stop: "port", done: false}]
next = route.indexOfFirst(r -> !r.done)
legs = route.map(r -> r.stop).subList(next, next + 2).joinToString(" > ")
assert: [next, legs], [1, "mill > farm"]
route[1].done = true
[next, legs, route.indexOfLast(r -> r.done)]
# return: [2,"farm > port",1]
```

- [NUC 214](docs/nuc-0214.md) adds four methods of Kotlin's `List` to lists
  and class instance lists, as names of the accepted queries:
  `indexOfFirst` is `findIndex`, `indexOfLast` is `findLastIndex`,
  `joinToString` with one argument is `join` and `subList` with two is
  `slice`.
- `next` and `legs` are declarations, so finishing the mill moves both on:
  `indexOfFirst` finds the first stop not done, `subList` takes the two
  stops from there, and `joinToString` puts `" > "` between them. See the
  [root contract](nucleoid.spec.md#kotlin-list-method-aliases).

## String conversion method aliases

**Conversion names keep an order's quantity, total and basket text live**

```nuc
qty = 3
price = 4.5
shown = qty.toString()
total = (qty * price).ToString()
basket = [qty, price].to_string()
assert: [shown, total, basket], ["3", "13.5", "3,4.5"]
qty = 12
[shown, total, basket]
# return: ["12","54","12,4.5"]
```

- [NUC 219](docs/nuc-0219.md) adds `toString()`, as JavaScript, Java and
  Kotlin write it, `ToString()`, as C# writes it, and `to_string()`, as
  Rust writes it, to numbers, strings, booleans and lists, as names of the
  accepted `String(value)`: each gives the text that `String` and string
  concatenation give.
- `shown`, `total` and `basket` are declarations, so the new quantity
  converts again: a number reads `13.5` or `54`, without a fraction when it
  is whole, and a list reads as its items separated by commas. See the
  [root contract](nucleoid.spec.md#string-conversion-method-aliases).

## Indexed repeat loops

**An indexed repeat loop pairs every player with each one listed before**

```nuc
players = ["cy", "ana", "bo"]
class Match
repeat players.length as i: repeat i as j: Match(home=players[j], away=players[i])
Match.map(m -> m.home + "-" + m.away)
# return: ["cy-ana","cy-bo","ana-bo"]
```

- [NUC 195](docs/nuc-0195.md) adds `repeat COUNT as NAME:`, which runs its
  body `COUNT` times as `repeat COUNT:` does and first sets NAME to the
  number of each pass: `0` on the first pass and `COUNT - 1` on the last.
- The inner loop runs `i` times, so the player at position `i` meets every
  player listed before it, and each pair plays once. See the
  [root contract](nucleoid.spec.md#indexed-repeat-loops).

## Count descriptions

**Count descriptions tell how many players of every team are fit or hurt**

```nuc
class Player
class Team:
    def fit() => count p in Player: p.team == this && !p.hurt
    def hurt() => count p in Player: p.team == this && p.hurt
red = Team()
blue = Team()
Player(team=red, hurt=false)
bo = Player(team=red, hurt=true)
assert: [red.fit(), red.hurt(), blue.fit()], [1, 1, 0]
bo.hurt = false
Player(team=blue, hurt=true)
[red.fit(), red.hurt(), blue.hurt()]
# return: [2,0,1]
```

- [NUC 235](docs/nuc-0235.md) adds the count description
  `count NAME in COLLECTION: CONDITION`, the number of members of the
  collection that meet the condition, or `0` when no member does.
- `fit` and `hurt` count the players of their own team. The conditions read
  the method's `this` in place, which a callback cannot:
  `Player.count(p -> p.team == this && p.hurt)` there raises
  `ReferenceError("this is not defined")`. Once `bo` recovers, `red` has two
  fit players and none hurt, and a new hurt player counts for `blue`. See
  the [root contract](nucleoid.spec.md#count-descriptions).

## List and population repetition

**Repeat keeps a training plan live across its weeks**

```nuc
week = ["run", "rest"]
weeks = 3
plan = week.repeat(weeks)
assert: plan, ["run", "rest", "run", "rest", "run", "rest"]
weeks = 2
assert: plan, ["run", "rest", "run", "rest"]
week.push("swim")
plan
# return: ["run","rest","swim","run","rest","swim"]
```

- [NUC 197](docs/nuc-0197.md) adds `repeat(count)` to lists and class
  instance lists. `week.repeat(weeks)` lists the week's sessions `weeks`
  times over, in order.
- `plan` is live: fewer weeks shorten it and a new session joins every
  week. A count of `0` gives `[]`, and a fraction counts its whole part, as
  `"ab".repeat(2.5)` does. See the
  [root contract](nucleoid.spec.md#list-and-population-repetition).

## Definite descriptions

**Definite descriptions keep the scanned product live**

```nuc
class Product
tea = Product(code=7)
scan = 8
item = the p in Product: p.code == scan
assert: item, null
scan = 7
assert: item, tea
Product(code=7)
item
# return: null
```

- [NUC 198](docs/nuc-0198.md) adds the definite description
  `the NAME in COLLECTION: CONDITION`, the one member of the collection that
  meets the condition, or `null` when no member or more than one does.
- `item` is live: it is `null` while no product carries the scanned code,
  refers to `tea` once the scan matches it, and is `null` again when a
  second product carries the code. See the
  [root contract](nucleoid.spec.md#definite-descriptions).

## Counting quantifiers

**Counting quantifiers keep every match to two players**

```nuc
class Match
class Player
final = Match()
semi = Match()
Player(match=final)
Player(match=final)
Player(match=semi)
fair = all m in Match: exactly 2 p in Player: p.match == m
assert: fair, false
Player(match=semi)
assert: fair, true
Player(match=final)
fair
# return: false
```

- [NUC 176](docs/nuc-0176.md) adds the counting quantifiers
  `exactly COUNT NAME in COLLECTION: CONDITION`,
  `at least COUNT NAME in COLLECTION: CONDITION` and
  `at most COUNT NAME in COLLECTION: CONDITION` beside `all` and `any`.
  Each counts the members for which its condition holds and compares that
  number with the count.
- `fair` holds when every match has exactly two players. Its condition
  reads the binder `m` of the enclosing `all`, which a callback cannot
  read, so the nested count needs no helper rule on `Match`. The semifinal
  waits for its second player, and a third player in the final breaks the
  rule again. See the
  [root contract](nucleoid.spec.md#counting-quantifiers).

## Percentage quantifiers

**Percentage quantifiers stop one supplier from providing three quarters of the parts**

```nuc
class Supplier
class Part
acme = Supplier()
bolt = Supplier()
Part(supplier=acme)
Part(supplier=acme)
spare = Part(supplier=bolt)
if any s in Supplier: at least 75% p in Part: p.supplier == s: throw "concentrated"
try: spare.supplier = acme catch: assert: [error, spare.supplier], ["concentrated", bolt]
try: Part(supplier=acme) catch: assert: [error, Part.length], ["concentrated", 3]
Part(supplier=bolt)
Part(supplier=acme)
Part.length
# return: 5
```

- [NUC 217](docs/nuc-0217.md) adds the percentage quantifiers
  `exactly PERCENT% NAME in COLLECTION: CONDITION`,
  `at least PERCENT% NAME in COLLECTION: CONDITION` and
  `at most PERCENT% NAME in COLLECTION: CONDITION` beside the counting
  quantifiers. Each compares the share of the members for which its
  condition holds with a percentage from 0 to 100.
- The rule turns away every change that leaves one supplier with three
  quarters of the parts or more: moving the spare part to Acme would give
  it all three, and a third Acme part three of four, so both roll back.
  Once Bolt supplies a second part, a third Acme part makes three of five,
  60%, and stands. The condition reads the binder `s` of the enclosing
  `any`, which a callback cannot read. See the
  [root contract](nucleoid.spec.md#percentage-quantifiers).

## Semicolon-separated list rows

**Semicolon rows lay out a grid that follows its fill color**

```nuc
fill = 3
grid = [
    0, fill, 2;
    fill, 1, 0
]
assert: grid[1], [3, 1, 0]
fill = 7
grid
# return: [[0,7,2],[7,1,0]]
```

- [NUC 199](docs/nuc-0199.md) separates the rows of a list literal with
  semicolons, as MATLAB, Octave and Julia write a matrix: `[a, b; c, d]` is
  the list of rows `[[a, b], [c, d]]`, and each row is an ordinary list.
- `grid` holds two rows of three cells, one row per line, so `grid[1]` is
  its second row. The cells stay live: setting `fill` to `7` repaints both
  cells that read it. See the
  [root contract](nucleoid.spec.md#semicolon-separated-list-rows).

## First and last descriptions

**Last descriptions find the newest book on every shelf**

```nuc
class Book
class Shelf:
    def newest() => last b in Book: b.shelf == this
top = Shelf()
low = Shelf()
dune = Book(shelf=top)
emma = Book(shelf=top)
assert: [top.newest(), low.newest()], [emma, null]
emma.shelf = low
top.newest() == dune
# return: true
```

- [NUC 232](docs/nuc-0232.md) adds the first and last descriptions
  `first NAME in COLLECTION: CONDITION` and
  `last NAME in COLLECTION: CONDITION`, the first or the last member of the
  collection, in collection order, that meets the condition, or `null` when
  no member does.
- `newest` finds the book created last among those on its shelf. The
  condition reads the method's `this` in place, which a callback cannot:
  `Book.findLast(b -> b.shelf == this)` there raises
  `ReferenceError("this is not defined")`. Moving `emma` to the `low` shelf
  makes `dune` the newest book on `top` again. See the
  [root contract](nucleoid.spec.md#first-and-last-descriptions).

## Property picks

**Property picks keep a public view of every user**

```nuc
class User
User(name="Ann", role="admin", pin=1234)
team = User.map(u -> u.{name, role})
assert: team, [{name: "Ann", role: "admin"}]
User(name="Bo", role="dev", pin=5678)
team
# return: [{"name":"Ann","role":"admin"},{"name":"Bo","role":"dev"}]
```

- [NUC 201](docs/nuc-0201.md) adds property picks: `RECEIVER.{NAME, NAME}`
  builds a new object with one key per name, each holding what
  `RECEIVER.NAME` reads, so `u.{name, role}` is
  `{name: u.name, role: u.role}` with the receiver written once.
- `team` lists every user's name and role and leaves each `pin` out. It maps
  over the population, so the user created after it joins the list. See the
  [root contract](nucleoid.spec.md#property-picks).

## Plural descriptions

**Plural descriptions pair every project with its late tasks**

```nuc
class Project
class Task
draft = Task(due=5)
tests = Task(due=9)
site = Project(deadline=8, tasks=[draft, tests])
app = Project(deadline=4, tasks=[draft])
late = those p in Project, t in p.tasks: t.due > p.deadline
assert: late, [{p: site, t: tests}, {p: app, t: draft}]
tests.due = 7
app.tasks.push(tests)
assert: late, [{p: app, t: draft}, {p: app, t: tests}]
Project(deadline=6, tasks=[tests])
late.length
# return: 3
```

- [NUC 228](docs/nuc-0228.md) adds the plural description
  `those NAME in COLLECTION: CONDITION`, the new list of the collection's
  members that meet the condition, in collection order. With several
  binders, `those NAME in COLLECTION, NAME in COLLECTION: CONDITION` lists
  one record per tuple of members that meets the condition, with one
  property per binder.
- `late` pairs every project with each of its tasks that is due after the
  project's deadline. The second binder ranges over each project's own
  `tasks`, and the condition compares the task with its project. `late`
  stays live: moving a due date, adding a task to a project and creating a
  project each re-derive it. See the
  [root contract](nucleoid.spec.md#plural-descriptions).

## Most quantifiers

**Most quantifiers stop most sensors from running over their limits**

```nuc
class Sensor
Sensor(reading=7, limit=5)
Sensor(reading=3, limit=5)
dial = Sensor(reading=4, limit=6)
if most s in Sensor: s.reading > s.limit: throw "alarm"
try: dial.reading = 9 catch: assert: [error, dial.reading], ["alarm", 4]
Sensor(reading=5, limit=5)
dial.reading = 9
# return: 9
```

- [NUC 202](docs/nuc-0202.md) adds the quantifier
  `most NAME in COLLECTION: CONDITION` beside `all`, `any` and the counting
  quantifiers. It holds when the condition holds for more than half of the
  collection's members.
- The standing `if` raises the alarm whenever most sensors read above their
  own limits. Raising `dial` to `9` would put two of three sensors over, so
  the alarm rolls the change back and `dial` keeps `4`. Once a fourth sensor
  joins, two of four is not more than half, so the same change stands. See
  the [root contract](nucleoid.spec.md#most-quantifiers).

## List and population rotation

**RotateLeft keeps the order of play from the current player live**

```nuc
players = ["Ann", "Bo", "Cy"]
turn = 1
order = players.rotateLeft(turn)
assert: order, ["Bo", "Cy", "Ann"]
turn = 5
players.push("Di")
order
# return: ["Bo","Cy","Di","Ann"]
```

- [NUC 211](docs/nuc-0211.md) adds `rotateLeft(count)` and
  `rotateRight(count)` to lists and class instance lists.
  `players.rotateLeft(turn)` lists the players from the one `turn` places
  along, the ones before appended at the back; `rotateRight` turns the other
  way.
- `order` is live: the count is taken modulo the number of players, so after
  the fourth player joins, a turn of `5` starts one place along again. A
  negative count turns the other way, and an omitted count is `1`. See the
  [root contract](nucleoid.spec.md#list-and-population-rotation).

## Guarded quantifiers

**Guarded quantifiers stop a locked door from standing open**

```nuc
class Door
Door(locked=true, open=false)
back = Door(locked=false, open=true)
if any d in Door if d.locked: d.open: throw "breach"
try: back.locked = true catch: assert: [error, back.locked], ["breach", false]
back.open = false
back.locked = true
# return: true
```

- [NUC 206](docs/nuc-0206.md) lets `all`, `every` and `any` restrict their
  binder with a guard: `any NAME in COLLECTION if GUARD: CONDITION` holds
  when some member that passes the guard meets the condition, and
  `all NAME in COLLECTION if GUARD: CONDITION` when every member that
  passes it does.
- The standing `if` raises the alarm whenever a locked door stands open.
  The back door is open but unlocked, so the guard skips it. Locking it
  while it is open would let a locked door stand open, so the alarm rolls
  the change back and `back` stays unlocked. Once it is closed, locking it
  stands. See the [root contract](nucleoid.spec.md#guarded-quantifiers).

## List and population leading runs

**TakeWhile keeps the readings before the first fault live**

```nuc
readings = [12, 14, 99, 13]
good = readings.takeWhile(r -> r < 50)
assert: good, [12, 14]
readings.shift()
good
# return: [14]
```

- [NUC 209](docs/nuc-0209.md) adds `takeWhile(predicate)` and
  `dropWhile(predicate)` to lists and class instance lists.
  `readings.takeWhile(r -> r < 50)` lists the readings before the first one
  the predicate rejects, and `dropWhile` the rest, from that reading on.
- `good` is live: once the first reading is shifted out, the leading run is
  the one reading before the fault. Together the two queries give back the
  whole list, in order. See the
  [root contract](nucleoid.spec.md#list-and-population-leading-runs).

## Quantifier binder groups

**Binder groups stop a moving sensor in an armed zone**

```nuc
class Sensor
class Zone
Zone(low=0, high=10, armed=true)
Zone(low=20, high=30, armed=false)
gate = Sensor(at=12, moving=false)
Sensor(at=25, moving=true)
if any s in Sensor, z in Zone: s.moving and z.armed and z.low <= s.at and s.at <= z.high: throw "intruder"
gate.moving = true
try: gate.at = 5 catch: assert: [error, gate.at], ["intruder", 12]
gate.moving = false
gate.at = 5
gate.at
# return: 5
```

- [NUC 207](docs/nuc-0207.md) lets one `all`, `every` or `any` bind several
  names, each over its own collection:
  `any NAME in COLLECTION, NAME in COLLECTION: CONDITION` holds when some
  pair of members meets the condition, exactly as the nested
  `any NAME in COLLECTION: any NAME in COLLECTION: CONDITION` does.
- The standing `if` raises the alarm whenever a moving sensor stands inside
  an armed zone. The second sensor moves inside a zone that is not armed,
  and the gate stands still outside both, so nothing fires. Once the gate
  moves, placing it at `5`, inside the armed zone, rolls the change back and
  the gate stays at `12`. Standing still, it may stand there. See the
  [root contract](nucleoid.spec.md#quantifier-binder-groups).

## List and population running sums

**Cumsum keeps the balance after every payment live**

```nuc
moves = [50, -20]
balance = moves.cumsum()
assert: balance, [50, 30]
moves.push(-40)
balance.min() < 0
# return: true
```

- [NUC 208](docs/nuc-0208.md) adds `cumsum()` and `cumsum(selector)` to
  lists and class instance lists. `moves.cumsum()` lists the running totals
  of the moves: the balance after each one.
- `balance` is live: the new payment adds the balance `-10`, so the lowest
  balance drops below zero. The last total is always `moves.sum()`. See the
  [root contract](nucleoid.spec.md#list-and-population-running-sums).

## Throw expressions

**Throw expressions reject a parcel packing that has no fee**

```nuc
class Parcel
$Parcel.fee = {box: 2, bag: 0}[$Parcel.pack] ?? throw "no fee for " + $Parcel.pack
gift = Parcel(pack="bag")
try: gift.pack = "crate" catch: assert: [error, gift.fee], ["no fee for crate", 0]
gift.pack = "box"
gift.fee
# return: 2
```

- [NUC 200](docs/nuc-0200.md) lets `throw` stand inside an expression:
  after `??`, `||` and `or`, in the branches of a conditional and as the
  body of a lambda or an expression-bodied function. It raises exactly what
  the `throw` statement raises, and only when its branch is taken.
- The class-level rule looks up every parcel's fee. A bag's fee of `0`
  stands, since `??` replaces only null, while repacking the gift in a
  crate, which has no fee, throws, so the change rolls back and the gift
  keeps its bag and its fee. See the
  [root contract](nucleoid.spec.md#throw-expressions).

## Comma-separated assignment values

**Comma-separated assignment values keep a rounded map position live**

```nuc
lat = 59.91
lon = 10.75
fix = Math.round(lat), Math.round(lon)
assert: fix, [60, 11]
lat = 63.43
fix
# return: [63,11]
```

- [NUC 230](docs/nuc-0230.md) lets an assignment to one target give several
  values separated by commas: `fix = Math.round(lat), Math.round(lon)`
  assigns the list `[Math.round(lat), Math.round(lon)]`, exactly as the
  bracketed spelling does.
- `fix` is a standing declaration, so it follows the position: moving north
  to `63.43` rounds the latitude again and leaves the longitude at `11`.
  See the [root contract](nucleoid.spec.md#comma-separated-assignment-values).

## Comma-separated return values

**Comma-separated return values report whether a payment went through**

```nuc
wallet = {cash: 5}
if wallet.cash < 0: throw "not enough cash"
def attempt(change): try: return true, change() catch: return false, error
pay = lambda: wallet.cash -= 3
assert: attempt(pay), [true, 2]
attempt(pay)
# return: [false,"not enough cash"]
```

- [NUC 210](docs/nuc-0210.md) lets a return statement give back several
  values separated by commas: `return true, change()` returns the list
  `[true, change()]`, exactly as the bracketed spelling does.
- `attempt` runs a change and reports how it went, as Lua's `pcall` does:
  `true` and the change's result, or `false` and the error. The first payment
  leaves `2`; the second would leave `-1`, so the standing `if` throws, the
  payment rolls back and `attempt` returns the error instead. See the
  [root contract](nucleoid.spec.md#comma-separated-return-values).

## All-distinct quantifiers

**All-distinct quantifiers give every passenger a seat of their own**

```nuc
class Passenger
Passenger(row=12, seat="A")
bo = Passenger(row=12, seat="A")
Passenger(row=14, seat="C")
seated = all distinct p in Passenger: `${p.row}${p.seat}`
assert: seated, false
bo.seat = "C"
assert: seated, true
Passenger(row=14, seat="C")
seated
# return: false
```

- [NUC 204](docs/nuc-0204.md) adds `all distinct NAME in COLLECTION: KEY`,
  which holds when no two members of the collection give equal keys. Each
  passenger's key here is the seat label built from the row and the
  letter, so two passengers in `12A` break it.
- `seated` is live: moving `bo` to `12C` leaves every label unique, and a
  fourth passenger in `14C` breaks it again. The key is stated once, where
  the accepted spelling compares `Passenger.distinct(...).length` with
  `Passenger.length`. See the
  [root contract](nucleoid.spec.md#all-distinct-quantifiers).

## F-strings and string templates

**F-strings and string templates keep a shop's price tags live**

```nuc
class Item(name, price):
    this.name = name
    this.price = price
currency = "EUR"
$Item.tag = f"{$Item.name}: {$Item.price} {currency}"
$Item.label = "${$Item.name} costs $currency ${$Item.price}"
mug = Item("Mug", 8)
assert: mug.tag, "Mug: 8 EUR"
mug.price = 9
currency = "USD"
assert: mug.label, "Mug costs USD 9"
mug.tag
# return: "Mug: 9 USD"
```

- [NUC 177](docs/nuc-0177.md) adds Python's f-strings, where `f` before a
  quote interpolates each `{expression}`, and Kotlin's string templates,
  where a quoted string interpolates `${expression}` and `$name`. Template
  literals keep their behavior.
- Both class-level rules follow every change: a new price and a new
  currency reach the tag and the label of every item. A list or an object
  interpolated in the new forms renders as JSON, as
  [its section](#interpolated-lists-and-objects-as-json) shows,
  and `\$` writes a dollar sign. See the
  [root contract](nucleoid.spec.md#f-strings-and-string-templates).

## All-equal quantifiers

**All-equal quantifiers tell when every die shows the same face**

```nuc
dice = [5, 5, 5, 2]
matched = all equal d in dice: d
assert: matched, false
dice.pop()
assert: matched, true
dice.push(1)
matched
# return: false
```

- [NUC 250](docs/nuc-0250.md) adds `all equal NAME in COLLECTION: KEY`,
  which holds when every member of the collection gives the same key as
  the first. Each die's key here is its face, so the `2` breaks it.
- `matched` is live: popping the `2` leaves three fives, and pushing a
  `1` breaks it again. The key is stated once, where the accepted
  spelling counts the distinct faces with `dice.distinct().length <= 1`.
  See the [root contract](nucleoid.spec.md#all-equal-quantifiers).

## Consecutive quantifiers

**Consecutive quantifiers tell when no two neighboring tiles share a color**

```nuc
tiles = ["red", "blue", "red", "green"]
alternating = every consecutive a, b in tiles: a != b
assert: alternating, true
tiles.push("green")
assert: alternating, false
tiles.pop()
tiles.push("blue")
alternating
# return: true
```

- [NUC 251](docs/nuc-0251.md) adds
  `all consecutive NAME, NAME in COLLECTION: CONDITION`, which holds when
  the condition holds for every two neighboring members, and its
  `every consecutive` and `any consecutive` spellings. Here no two
  neighboring tiles share a color until a second `"green"` follows the
  first.
- `alternating` is live: popping the second `"green"` and pushing
  `"blue"` restores it. The names `a` and `b` state the neighbors once,
  where the accepted spellings index a window, as in
  `all w in tiles.windows(2): w[0] != w[1]`. More names bind longer runs,
  and the condition reads enclosing binders and parameters. See the
  [root contract](nucleoid.spec.md#consecutive-quantifiers).

## One-sided string trimming

**One-sided trimming keeps a verse's indent or its Markdown line break**

```nuc
line = "    Roses are red,  "
flush = line.trimStart()
indented = line.trimEnd()
assert: flush, "Roses are red,  "
assert: indented, "    Roses are red,"
line = "  Violets are blue."
assert: [flush, indented], ["Violets are blue.", "  Violets are blue."]
```

- [NUC 253](docs/nuc-0253.md) adds JavaScript's and Kotlin's `trimStart()`
  and `trimEnd()` to strings. `trimStart()` removes the whitespace at the
  start and keeps the two spaces that end a Markdown line break;
  `trimEnd()` removes the whitespace at the end and keeps the indent.
- Both remove exactly what `trim()` removes, at one side only, and keep
  every character between, where the accepted spellings guard the kept
  side with a sentinel, as in `(line + "x").trim()[:-1]`. `flush` and
  `indented` are live: writing the next verse to `line` updates both. See
  the [root contract](nucleoid.spec.md#reactive-one-sided-string-trimming).

## Interpolated lists and objects as JSON

**JSON interpolations show a board's grid in its summary**

```nuc
class Board
$Board.summary = f"Scores after {$Board.scores.length} games: {$Board.scores}"
board = Board(scores=[])
board.scores.push([12, 9], [21, 14])
assert: board.summary, "Scores after 2 games: [[12,9],[21,14]]"
board.scores.push([10, 11])
board.summary
# return: "Scores after 3 games: [[12,9],[21,14],[10,11]]"
```

- [NUC 178](docs/nuc-0178.md) renders a list, an object or an instance
  interpolated in an f-string or a string template as compact JSON, as
  JavaScript's `JSON.stringify` writes it, so each pair of scores keeps its
  brackets. A template literal renders the first two games as `12,9,21,14`.
- The summary follows the scores in place: pushing another game updates both
  the count and the list. See the
  [root contract](nucleoid.spec.md#interpolated-lists-and-objects-as-json).

## Mustache string interpolation

**Quoted strings interpolate mustache braces**

```nuc
class Sheet(cells):
    this.cells = cells
$Sheet.message = 'Sheet {{$Sheet.cells}} has {{$Sheet.cells.length}} rows'
sheet = Sheet([[1, 2], [3, 4]])
assert: sheet.message, "Sheet [[1,2],[3,4]] has 2 rows"
sheet.cells.push([5, 6])
sheet.message
# return: "Sheet [[1,2],[3,4],[5,6]] has 3 rows"
```

- [NUC 187](docs/nuc-0187.md) reads `{{expression}}` in a quoted string
  as an f-string reads `{expression}`, the double braces of Mustache,
  Handlebars and Jinja, so the message needs no prefix and the cells render
  as JSON.
- Single braces and double braces that hold no single expression stay
  text, as in `'{"rows":2}'` and `'{{a b}}'`, and a quoted string without a
  mustache interpolation reads as it did, a `${...}` template included. See
  the [root contract](nucleoid.spec.md#mustache-string-interpolation).

## Padding method aliases

**Padding aliases keep a help desk's ticket board aligned**

```nuc
ticket = "7"
title = "Printer"
row = ticket.rjust(4, "0") + " " + title.ljust(10, ".") + "|"
assert(row, "0007 Printer...|")
ticket = "128"
title = "Badge reader"
assert(row, "0128 Badge reader|")
row
# return: "0128 Badge reader|"
```

- [NUC 157](docs/nuc-0157.md) adds the padding names of Python and Ruby,
  `rjust` and `ljust`, and of C#, `PadLeft` and `PadRight`, as aliases of
  `padStart` and `padEnd`: `ticket.rjust(4, "0")` is
  `ticket.padStart(4, "0")` and `title.ljust(10, ".")` is
  `title.padEnd(10, ".")`, so the row gives exactly what its accepted
  spelling gives.
- `row` stays live, so a new ticket and title realign it, and a title that
  already holds ten characters, such as `"Badge reader"`, is not padded.
  See the [root contract](nucleoid.spec.md#padding-method-aliases).

## Reactive hypotenuse

**Math.hypot keeps a drone's distance to its landing pad live**

```nuc
drone = {x: 7, y: 10}
pad = {x: 1, y: 2}
distance = Math.hypot(drone.x - pad.x, drone.y - pad.y)
assert(distance, 10)
drone.x = 16
assert(distance, 17)
drone.y = 22
assert(distance, 25)
distance
# return: 25
```

- [NUC 159](docs/nuc-0159.md) adds `Math.hypot(value, ...)`, the square
  root of the sum of the squares of its arguments: the straight-line
  distance between two points from the differences of their coordinates,
  or the length of a vector from its components, as JavaScript's
  `Math.hypot` and Python's `math.hypot` compute it.
- `distance` is a standing declaration, so it follows every move of the
  drone. Each distance here is whole, as `Math.hypot` gives it exactly
  for every integer Pythagorean triple, and it is what
  `((drone.x - pad.x) ** 2 + (drone.y - pad.y) ** 2) ** 0.5` gives,
  without squaring each difference by hand or overflowing for large
  coordinates. See the
  [root contract](nucleoid.spec.md#reactive-hypotenuse).

## Symmetric difference reasoning selections

**Xor tells two alarms apart**

```nuc
smoke = 4
heat = 60
humidity = 70
haze = smoke * 2
fire = haze > 5 && heat > 50
fog = haze > 5 && humidity > 60
apart = why fire |> xor(why fog) |> stated
assert(apart.map(step -> step.node), ["heat", "humidity"])
fire = haze > 5 && heat > 50 && humidity < 90
assert(apart.map(step -> step.node), ["heat"])
```

- [NUC 139](docs/nuc-0139.md) adds the reasoning stage `|> xor(OTHER)`, the
  symmetric difference of two selections. `why fire |> xor(why fog)` keeps
  the steps of the fire alarm's explanation whose node the fog alarm's does
  not hold, then the steps of the fog alarm's explanation whose node the
  fire alarm's does not hold. The haze and the smoke behind both alarms are
  left out, so what remains tells the two alarms apart.
- The result is still a selection, so `|> stated` narrows it to the facts,
  the heat and the humidity, and it stays live: once the fire rule also
  checks the humidity, the humidity stands behind both alarms and only the
  heat sets the fire alarm apart. See the
  [root contract](nucleoid.spec.md#symmetric-difference-reasoning-selections).

## Negated membership with !in

**Kotlin's !in keeps an access rule live**

```nuc
blocked = ["mallory"]
class User(name):
    this.name = name
$User.allowed = $User.name !in blocked
alice = User("alice")
mallory = User("mallory")
assert([alice.allowed, mallory.allowed], [true, false])
blocked.push("alice")
assert(alice.allowed, false)
alice.allowed
# return: false
```

- [NUC 135](docs/nuc-0135.md) adds Kotlin's `item !in collection`, the same
  test as `item not in collection`: each user's `allowed` follows the
  `blocked` list, as it does with `not in`.
- `!` and `in` are written together, as Kotlin writes them; `! in` keeps its
  syntax error. Rules render the test as `not in`. See the
  [root contract](nucleoid.spec.md#negated-membership-with-in).

## Rust library embedding

- A library caller can copy a populated `nucleoid::Runtime` with
  `let mut branch = runtime.clone();` and continue either runtime with `run`.
  Rust's standard `clone_from` also supports replacing an existing destination.
- Each copy retains the model, live dependencies, histories, functions,
  class rules, objects and private execution bookkeeping. Cloning runs no
  program or rule and preserves assertion failures and their executed count.
- Mutable state is independent: changing, deleting, clearing or draining
  diagnostics in one runtime does not change the other. Immutable function
  syntax may be shared, and existing object IDs remain local to each copy.
- This is a Rust library API, not new Nucleoid syntax. See
  [NUC 166](docs/nuc-0166.md) and the
  [normative contract](nucleoid.spec.md#runtime-cloning) for the complete copy
  semantics and unchanged runtime limits, including run-time value nesting.

## Colon-free number-led object values

**Number led object values omit redundant colons**

```nuc
record = {width 3 height 4 scale 2}
assert(record.width, 3)
assert(record.height, 4)
assert(record.width * record.height * record.scale, 24)
1
# return: 1
```

- [NUC 168](docs/nuc-0168.md) permits a colon omission only when an
  existing key is immediately followed by a number token. The entire
  ordinary value expression still parses first; explicit colons and commas
  remain valid, and canonical output still contains colons.
- Every original whole-input retry wins before the new fallback, including
  accepted parses that fail at runtime. Names, booleans, strings, unary signs
  and separators after a key do not qualify. Shorthand, block syntax,
  dependencies and object behavior are unchanged.
- See the [root contract](nucleoid.spec.md#colon-free-number-led-object-values)
  and [reference](docs/README.md#colon-free-number-led-values-nuc-168).

## Isolated reasoning selections

**Isolated selections find independent facts.**

```nuc
base = 2
result = base + 1
free = 5
lonely = model |> isolated
assert(lonely.map(s -> s.node), ["free"])
one = base |> isolated
assert(one.map(s -> s.node), ["base"])
empty = model |> except(model) |> isolated
assert(empty, [])
1
# return: 1
```

- [NUC 170](docs/nuc-0170.md) filters a selection to the intersection of its
  original origins and outcomes. A one-step selection can keep a node whose
  dependents are outside that selection; the empty selection stays empty.
- Paths through omitted nodes count, cycles exclude their own steps, and
  reasoning observers cut paths off. Records, distances, walk direction
  and live observations are retained. The word stays an ordinary identifier
  outside the contextual stage; every accepted whole-input parse wins first.
- See the [root contract](nucleoid.spec.md#isolated-steps-of-reasoning-selections)
  and [reference](docs/README.md#isolated-steps-of-reasoning-selections-nuc-170).

## Reusing compiled programs from Rust

- `nucleoid::CompiledProgram::new(source: &str)` validates and owns a
  program once. The original source string can then be changed or dropped.
- `runtime.run_compiled(&program)` executes it without reparsing, returning
  the same `Result<Value>` as `runtime.run(original_source)`. Reuse one
  immutable program with current state in the same runtime or across
  independent runtimes.
- Every invocation keeps `run`'s fresh scope, atomic transaction, dependency
  propagation, histories, exact diagnostics and assertion accounting.
  There is no new Nucleoid spelling, built-in, flag or mutable AST API.
- See [NUC 171](docs/nuc-0171.md), the
  [library reference](docs/README.md#reusable-compiled-programs-rust-library)
  and the [normative contract](nucleoid.spec.md#reusable-compiled-programs).

## Atomic compiled batches from Rust

- `runtime.run_compiled_batch(&programs)` borrows a slice of immutable
  `CompiledProgram`s and returns `Result<Vec<Value>>` in input order without
  reparsing. Each program keeps its fresh scope, original source positions,
  propagation and deferred suites; a return ends that program only.
- One transaction commits only when every program succeeds. An execution
  error stops before later programs and rolls back all batch state and graph
  writes. Reached assertion counts and diagnostics remain; failed assertions
  are not execution errors.
- Empty input is a no-op returning an empty vector. Checked result allocation
  happens before runtime mutation and reports
  `TypeError("Cannot allocate compiled batch results")` without a source position.
- Existing APIs, syntax and ordinary result-value ownership remain unchanged.
  See NUC 173 in `docs\nuc-0173.md`, the Rust-library batch reference in
  `docs\README.md`, and the normative "Atomic compiled program batches"
  section in `nucleoid.spec.md`.

## Undoable compiled batches from Rust

Load a price, declare a total and query it as one undoable action. The
`return` ends only the second program. Undo restores the old price and
removes the rule; redo brings both changes back without rerunning the batch.

```rust
use nucleoid::{CompiledProgram, Result, Runtime, Value};

fn main() -> Result<()> {
    let mut runtime = Runtime::new();
    runtime.run("price = 8")?;
    let programs = [
        CompiledProgram::from_json(r#"{"price": 12}"#)?,
        CompiledProgram::new("total = price * 3\nreturn total")?,
        CompiledProgram::new("total > 30")?,
    ];
    let (values, mut undo) = runtime.run_compiled_batch_undoable(&programs)?;
    assert_eq!(
        values,
        [Value::number(12), Value::number(36), Value::Bool(true)]
    );

    let mut redo = undo.rollback_undoable(&mut runtime.state, &mut runtime.graph);
    assert_eq!(runtime.state.variable("price"), Some(&Value::number(8)));
    assert!(!runtime.state.has_variable("total"));
    redo.rollback(&mut runtime.state, &mut runtime.graph);
    assert_eq!(runtime.run("total")?, Value::number(36));
    Ok(())
}
```

- [NUC 264](docs/nuc-0264.md) keeps the ordered results, program boundaries
  and shared step budget of `run_compiled_batch`. An error still rolls back
  the entire batch, returning neither partial results nor a log.
- Undo the latest changes first. For undo without redo, call `undo.rollback`
  with the same two arguments. See the [library reference](docs/README.md#undoable-compiled-program-batches-rust-library)
  and [normative contract](nucleoid.spec.md#undoable-compiled-program-batches).

## Indexed compiled batch errors from Rust

The first program installs a price rule. The second triggers it, so the
index is `1` and the position points to the JSON key. Both writes roll back.

```rust
use nucleoid::{CompiledProgram, Position, Result, Runtime, Value};

fn main() -> Result<()> {
    let mut runtime = Runtime::new();
    runtime.run("price = 2")?;
    let programs = [
        CompiledProgram::new("price = 4\nif price > 5: throw price")?,
        CompiledProgram::from_json(r#"{"price": 6}"#)?,
    ];
    let failure = runtime
        .run_compiled_batch_indexed(&programs)
        .expect_err("the rule rejects a price of 6");
    assert_eq!(failure.program_index(), Some(1));
    assert_eq!(failure.error().position(), Some(Position::new(1, 2)));
    assert_eq!(failure.into_error().thrown_value(), Some(&Value::number(6)));
    assert_eq!(runtime.run("price")?, Value::number(2));
    Ok(())
}
```

- [NUC 277](docs/nuc-0277.md) reports the index from the original batch,
  without replaying it. Only a failure to reserve results before execution
  has no index. Success returns the same ordered values as `run_compiled_batch`.
- See the [library reference](docs/README.md#indexed-compiled-batch-errors-rust-library)
  and [normative contract](nucleoid.spec.md#indexed-compiled-batch-errors).

## Execution step usage from Rust

Updating `units` spends one step on the assignment and one recomputing
`total`. Both updates use the full budget. The second run needs a third
step to read `total`, so the runtime refuses it and rolls back the update.

```rust
use std::num::NonZeroU64;

use nucleoid::{Result, Runtime, Value};

fn main() -> Result<()> {
    let mut runtime = Runtime::new();
    runtime.run("units = 3\ntotal = units * 4")?;
    runtime.set_step_limit(NonZeroU64::new(2));

    runtime.run("units = 5")?;
    let fit = runtime.step_usage();
    assert!(fit.is_some_and(|s| s.spent() == 2 && s.remaining() == 0 && !s.exceeded()));

    assert!(runtime.run("units = 7\ntotal").is_err());
    runtime.set_step_limit(None);
    let stopped = runtime.step_usage();
    assert!(stopped.is_some_and(|s| s.limit().get() == 2 && s.spent() == 2 && s.exceeded()));

    assert_eq!(runtime.run("total")?, Value::number(20));
    assert_eq!(runtime.step_usage(), None);
    Ok(())
}
```

- [NUC 265](docs/nuc-0265.md) reports the limit that applied to the run,
  even if the host has since changed it. The final, unlimited query
  replaces that report with `None`.
- Compiled and undoable runs report the same way. A nonempty batch has
  one report, not one per program. See the
  [library reference](docs/README.md#execution-step-usage-rust-library)
  and [normative contract](nucleoid.spec.md#execution-step-usage).

## Borrowed Unicode string slices from Rust

Select the two middle characters of a label, then borrow the last
character of that selection. Neither operation copies the text.

```rust
use nucleoid::builtins;

fn main() {
    let label = String::from("Aé🪁Z");
    let middle = builtins::string_slice(&label, 1.0, Some(3.0));
    assert_eq!(middle, "é🪁");
    assert_eq!(builtins::string_slice(middle, -1.0, None), "🪁");

    let caret = builtins::string_slice(&label, 1.0, Some(0.0));
    assert!(caret.is_empty());
    assert_eq!(caret.as_ptr(), middle.as_ptr());
}
```

- [NUC 276](docs/nuc-0276.md) counts Unicode scalar values, not bytes.
  A reversed range leaves the caret at the start of the selection.
  See the [library reference](docs/README.md#borrowed-unicode-string-slices-rust-library)
  and [normative contract](nucleoid.spec.md#borrowed-unicode-string-slices).

## Borrowed string splits from Rust

Read the fields of a row in place, then the characters of its first
field. Neither step copies the text.

```rust
use nucleoid::builtins;

fn main() {
    let row = String::from("Aé,,🪁");
    let mut fields = builtins::string_split(&row, ",");
    assert_eq!(fields.next(), Some("Aé"));
    assert_eq!(fields.next(), Some(""));
    let kite = fields.next();
    assert_eq!(kite.map(str::as_ptr), Some(row[5..].as_ptr()));
    assert_eq!(fields.next(), None);

    let letters: Vec<&str> = builtins::string_split(&row[..3], "").collect();
    assert_eq!(letters, ["A", "é"]);
    assert_eq!(builtins::string_split("", ",").count(), 1);
    assert_eq!(builtins::string_split("", "").count(), 0);
}
```

- [NUC 288](docs/nuc-0288.md) selects the parts that Nucleoid's `split`
  method selects. An empty separator yields Unicode scalar values, without
  the empty parts that Rust's `str::split("")` adds at both ends. Empty
  parts between separators stay.
  See the [library reference](docs/README.md#borrowed-string-splits-rust-library)
  and [normative contract](nucleoid.spec.md#borrowed-string-splits).
