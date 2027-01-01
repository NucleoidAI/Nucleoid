# Nucleoid Examples

Worked examples of the language, each one a complete program that runs as written.

The sections follow [README.md](README.md) one for one, so an example can
be read next to the behaviour it demonstrates. Every example is taken from
`nucleoid.spec.md`, which is normative; where this document and the
specification disagree, the specification wins. See [NUC 0](nuc-0000.md) for the
index of NUC documents.

The examples are executable. `cargo test --test docs` runs every block on
this page and checks the assertions in it, so an example that stops being true
fails the build.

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

[Syntax Summary](README.md#14-syntax-summary) is a table of forms rather than
a behaviour, so it has no example of its own.

---

## 1. Statements and State

**A statement runs against the state, and an expression statement returns its value**

- A statement is run against the state and changes it.
- An expression statement is evaluated against what the state already holds.

```nuc
i = 1

assert(i == 1, true)

j = 1

assert(j + 2, 3)
```

**Statements apply in the order received, and the last one to assign a target holds**

- All five conditionals are standing rules and all are kept.
- When `any` becomes 4 the first, second and fourth match; the last of them holds.

```nuc
any = 0

if any > 1:
    result = 1

if any > 2:
    result = 2

if any > 3:
    result = 3

if any > 2:
    result = 4

if any > 1:
    result = 5

any = 4

assert(result, 5)
```

Full detail: [README.md §1](README.md#1-statements-and-state), [NUC 2](nuc-0002.md).

---

## 2. Variables

**An assignment states a relationship, and stating it again replaces it**

- `c` is the sum of `a` and `b`, and stays the sum as they change.
- Assigning `c` again discards the dependency on `a` and records the one on `b`.

```nuc
a = 1
b = 2
c = a + b

assert(c, 3)

a = 2

assert(c, 4)

c = b + 3

assert(c, 5)

b = 4

assert(c, 7)
```

**Upstream dependencies settle first even when their declaration is newer**

- `total` reads both the head and the tail of the chain.
- Replacing `middle` does not let `total` combine a new head with an old tail.

```nuc
source = 1
middle = source + 1
last = middle + 1
total = source + last

middle = source + 2
source = 2

assert(middle, 4)
assert(last, 5)
assert(total, 7)
```

**A variable that reads itself reads only its value**

- The occurrence on the right is the current value, not a dependency.
- This is why it is not a cycle.

```nuc
radius = 10
radius += 10

assert(radius, 20)
```

**Compound assignments keep their reactive relationships**

- `amount += step` states the same relationship as `amount = amount + step`.
- Changing `step` re-evaluates that relationship against `amount`'s current value.
- Other arithmetic operators use the same lowering; `.value` on the right still takes a snapshot.
- These compact forms are specified by accepted [NUC 13](nuc-0013.md).

```nuc
amount = 10
step = 2
amount += step
assert(amount, 12)
step = 3
assert(amount, 15)
```

**The value property reads a variable without depending on it**

- `width` is fixed against `goldenRatio` and still follows `altitude`.
- It is how a relationship is broken deliberately rather than by accident.

```nuc
goldenRatio = 1.618
altitude = 10
width = goldenRatio.value * altitude

assert(width, 16.18)

goldenRatio = 1.62

assert(width, 16.18)

altitude = 100

assert(width, 161.8)
```

**Deleting a variable clears what depended on it**

- `delete` reports whether anything was removed.
- The statements that read the name are gone, and using it again is a reference error.

```nuc
t = 1
q = t + 1

assert(q, 2)
assert(delete q, true)

t = 2

try:
    q
catch error:
    assert(error, ReferenceError("q is not defined"))
```

Full detail: [README.md §2](README.md#2-variables), [NUC 2](nuc-0002.md).

---

## 3. Expressions

**A string may be written three ways, and a template interpolates what it reads**

- Single quotes, double quotes and backticks all give a string.
- `${...}` interpolates, and what it reads is a dependency like any other.

```nuc
a = 123

assert('New String', "New String")
assert("New String", "New String")
assert(`New String`, "New String")

assert(`New ${a} String`, "New 123 String")
```

**Logical operators have a word spelling and a symbol spelling**

- `and`, `or` and `not` are the same operators as `&&`, `||` and `!`.

```nuc
condition = false

assert(condition or true, true)
assert(condition || true, true)

assert(not condition and true, true)
assert(!condition && true, true)
```

**A list indexes with brackets**

```nuc
states = ["NY", "GA", "CT", "MI"]

assert(states[2], "CT")
```

**Length is a dependency like any other**

- `i1` follows the length of `str1`, and so does the condition below it.

```nuc
str1 = "ABC"
i1 = str1.length + 1

assert(i1, 4)

str1 = "ABCD"

assert(i1, 5)

if str1.length > 5:
    i2 = i1

str1 = "ABCDEF"

assert(i2, 7)
```

**Reusable readings keep named fields concise**

- This isolated [Draft NUC 17](nuc-0017.md) candidate returns an object whose
  ordinary identifier fields reuse their names.
- The function still reads its parameters; changing the argument updates the
  existing reactive call relationship.
- Named arrows may return `{ reading, unit }` directly; anonymous arrows
  returning an object still need `reading => ({ reading })`.

```nuc
reading = 7
unit = "C"

def pack reading unit =>
    { reading, unit }

report = pack(reading, unit)

assert(report.reading, 7)
assert(report.unit, "C")

reading = 9

assert(report.reading, 9)
```

Full detail: [README.md §3](README.md#3-expressions), [NUC 10](nuc-0010.md).

---

## 4. Types and Instances

The isolated [NUC 47 revision](nuc-0047.md) supports positional, named and
positional-then-named construction with ordinary headers and no star.
See its [paired reference example](README.md#default-named-constructors).
The positional programs below remain unchanged; explicit grouped assignments
are the escape for caller-write arguments rather than bare constructor labels.

**Empty types need no placeholder body**

- The header declares the same empty type as an indented pass-only body.
- Instance registration and class-level rules keep their existing behavior.

```nuc
class Entity
entity1 = Entity()
$Entity.enabled = true
assert(typeof Entity, List)
assert(entity1.enabled, true)
assert(Entity.length, 1)
```

**A type declares its constructor, and instances register themselves**

- `Shape` is the list of instances; `$Shape` is the type.
- The variable name becomes the instance `id`, so the instance is addressable by it.

```nuc
class Shape(type: str):
    this.type = type

shape1 = Shape("Square")

assert(shape1, { "id": "shape1", "type": "Square" })
assert(Shape["shape1"], { "id": "shape1", "type": "Square" })
assert(Shape.length, 1)
```

**`this` and `self` refer to the same instance**

- Either keyword can be used in constructors, methods, and class-level rules.

```nuc
class Counter(count: int):
    self.count = count

    def same_receiver() => this == self

    def set_this(count: int):
        this.count = count
        return self.count

    def set_self(count: int):
        self.count = count
        return this.count

$Counter.doubled = this.count + self.count

counter = Counter(2)

assert(counter.same_receiver(), true)
assert(counter.doubled, 4)
assert(counter.set_self(3), 3)
assert(counter.doubled, 6)
assert(counter.set_this(5), 5)
assert(counter.doubled, 10)
```

**A subtype calls its supertype's constructor**

- The supertype is named after the colon, and `super(...)` invokes it.

```nuc
class Person(name: str):
    this.name = name

class Student: Person
    def init name school:
        super(name)
        this.name = name
        this.school = school

student1 = Student("Emma", "Riverside High")

assert(student1, { "id": "student1", "name": "Emma", "school": "Riverside High" })
```

**Bare super preserves inherited reactive properties**

- `super` runs the zero-argument parent constructor on the existing child.
- Inherited class-level properties still update when their source changes.

```nuc
seed = 4

class Parent:
    def init():
        this.ready = true

$Parent.amount = seed

class Child: Parent
    def init():
        super

child = Child()

assert(child.ready, true)
assert(child.amount, 4)

seed = 6

assert(child.amount, 6)
```

**Re-declaring a type keeps its instances and its rules**

- The instances made before the new declaration are still there, and the rule still holds for them.
- An attribute the earlier instances never had is `null` on them.

```nuc
class Message

$Message.read = false

message1 = Message()

class Message(payload: str):
    this.payload = payload

assert(message1.read, false)
assert(message1.payload, null)

message2 = Message("MESSAGE")

assert(message2.read, false)
assert(message2.payload, "MESSAGE")
```

Full detail: [README.md §4](README.md#4-types-and-instances), [NUC 3](nuc-0003.md); candidate bare calls: [NUC 16](nuc-0016.md).

---

## 5. Properties

**A property may be assigned from one that does not exist yet**

- Reading something undefined yields `null` and re-evaluates when it arrives.

```nuc
class Order

order1 = Order()
order1.upc = "04061" + order1.barcode

assert(order1.upc, null)

order1.barcode = "94067"

assert(order1.upc, "0406194067")
```

**A property reads through a reference, and the dependency follows it**

- `server1.summary` reads `ip1` through `server1.ip`, so a change to `ip1` reaches it.

```nuc
class Server

class IP

server1 = Server()
server1.name = "HOST1"

ip1 = IP()
ip1.address = "10.0.0.1"

server1.ip = ip1
server1.summary = server1.name + "@" + server1.ip.address

assert(server1.summary, "HOST1@10.0.0.1")

ip1.address = "10.0.0.2"

assert(server1.summary, "HOST1@10.0.0.2")
```

**Deleting a property makes its dependents null**

- The properties the deleted one did not feed are left untouched.

```nuc
class Agent

agent = Agent()
agent.time = 52926163455
agent.location = "CITY"
agent.report = agent.time + "@" + agent.location

assert(agent.report, "52926163455@CITY")

delete agent.time

assert(agent.report, null)
assert(agent.location, "CITY")
```

Full detail: [README.md §5](README.md#5-properties), [NUC 4](nuc-0004.md).

---

## 6. Class-Level Rules

**A rule on a type holds for every instance of it**

- The rule reaches instances that already exist, not only later ones.
- Stating the rule again replaces it, and the instances are brought up to date.

```nuc
class Employee

employee1 = Employee()
employee1.id = 1

$Employee.username = "E" + $Employee.id

assert(employee1.username, "E1")

$Employee.username = "F" + $Employee.id

assert(employee1.username, "F1")

employee1.id = 2

assert(employee1.username, "F2")
```

**A conditional rule leaves the instances it does not match untouched**

- Each instance is evaluated on its own.
- A bare property as the condition is tested for presence, so a device without a profile does not match.

```nuc
class Device(profile: str):
    this.profile = profile

if $Device.profile:
    $Device.active = true

device1 = Device()
device2 = Device("PROFILE-1")

assert(device1.active, null)
assert(device2.active, true)
```

**A branch chain over a type follows its branches as well as its condition**

- `status` depends on the capacity that chooses the branch and on the value the branch assigns.

```nuc
class Storage

normal = "NORMAL"; low = "LOW"; empty = "EMPTY"

if $Storage.capacity > 25:
    $Storage.status = normal
else if $Storage.capacity > 0:
    $Storage.status = low
else
    $Storage.status = empty

storage1 = Storage()
storage1.capacity = 23

assert(storage1.status, "LOW")

low = "L"

assert(storage1.status, "L")
```

**A rule may read across types and is checked as it is declared**

- The rule aggregates the `Registration` list for each `User`.
- Both registrations already point at `user1`, so declaring it throws.

```nuc
class User

class Registration

user1 = User()

registration1 = Registration()
registration1.user = user1

registration2 = Registration()
registration2.user = user1

try:
    if Registration.filter(r => r.user == $User).length > 1:
        throw "USER_ALREADY_REGISTERED"
catch error:
    assert(error, "USER_ALREADY_REGISTERED")
```

Full detail: [README.md §6](README.md#6-class-level-rules), [NUC 5](nuc-0005.md).

---

## 7. Blocks and Scope

**A block's locals do not survive it, but the dependencies carried through them do**

- `value` is local to the block and gone after it.
- `j` was stated in terms of `value`, so it still follows `h`.

```nuc
h = 1

{
    value = h * 2
    j = value * 2
}

assert(j, 4)

h = 2

assert(j, 8)
```

**A local shadows an outer name, and the lowest binding wins**

- The `pi` inside the block is a different name from the one outside it.

```nuc
pi = 3.14
number = pi

{
    pi = 3.141
    number = pi
}

assert(number, 3.141)
```

**A block may guard its work and return a local**

- The query finds nothing, so the guard throws and the block is rolled back.

```nuc
class Device(code: str):
    this.code = code

device1 = Device("A0")
device2 = Device("B1")

try:
    {
        device = Device.find(d => d.code == "A1")
        if not device:
            throw "INVALID_DEVICE"
        return device
    }
catch error:
    assert(error, "INVALID_DEVICE")
```

Full detail: [README.md §7](README.md#7-blocks-and-scope), [NUC 6](nuc-0006.md).

---

## 8. Control Flow

**A conditional is a standing rule, not a branch taken once**

- The condition is false at first, which leaves `shape` alone rather than clearing it.
- The rule is re-evaluated when the colour it reads changes.

```nuc
class Toy

toy1 = Toy()
toy1.color = "BLUE"

if toy1.color == "RED":
    toy1.shape = "CIRCLE"

assert(toy1.shape, null)

toy1.color = "RED"

assert(toy1.shape, "CIRCLE")
```

**Re-declaring a conditional replaces it**

- The second conditional takes the place of the first, so `r` follows `s` from then on.

```nuc
p = 0.01
s = 0.02

if p < 1:
    r = p * 10

if p < 1:
    r = s * 10

assert(r, 0.2)

s = 0.03

assert(r, 0.3)
```

**Re-evaluating a conditional preserves its declaration priority**

- Updating `enabled` runs only the first rule, but does not make it the newest.
- When `trigger` changes, the second matching rule still wins.

```nuc
trigger = 0
enabled = false
result = 0

if enabled and trigger > 0:
    result = 1

if trigger > 0:
    result = 2

enabled = true
trigger = 1

assert(result, 2)
```

**A rule runs again when another input changes later in the same cascade**

- Neither conditional is discarded after its first turn.
- Derived values settle with the final inputs.

```nuc
first = 0
second = 0
total = first + second

if first > 0 and first < 4:
    second = first + 1

if second > 0 and second < 4:
    first = second + 1

first = 1

assert(first, 3)
assert(second, 4)
assert(total, 7)
```

**A conditional inside a loop is not a standing rule**

- The first loop sees `limit` at zero and leaves the instance untouched.
- Changing `limit` does not run that body again; another explicit loop does.

```nuc
class Item

item = Item()
item.amount = 0
limit = 0

for current of Item:
    if limit > 0:
        current.amount = limit

limit = 2

assert(item.amount, 0)

for current of Item:
    if limit > 0:
        current.amount = limit

assert(item.amount, 2)

limit = 3

assert(item.amount, 2)
```

**A for of statement runs its body once, over what is there at the time**

- The loop is carried out immediately; it does not re-run when `Question` grows.
- What it creates is declarative all the same, so the rule on `Summary` still reaches the instances it made.

```nuc
class Question

question1 = Question()

question2 = Question()
question2.archived = true

question3 = Question()

class Summary(question):
    this.question = question

$Summary.type = "DAILY"

for question of Question:
    if not question.archived:
        Summary(question)

assert(Summary.length, 2)
assert(Summary[0].question.id, "question1")
assert(Summary[1].question.id, "question3")

$Summary.type = "WEEKLY"

assert(Summary[0].type, "WEEKLY")
assert(Summary[1].type, "WEEKLY")
```

Full detail: [README.md §8](README.md#8-control-flow), [NUC 7](nuc-0007.md).

---

## 9. Functions

**A function call in an assignment depends on the function and its arguments**

```nuc
def generate number => number * 10

random = 10
number = generate(random)

assert(number, 100)

random = 20

assert(number, 200)
```

**Single parameter named arrows preserve live inputs**

```nuc
fee = 2

def total amount => amount + fee

invoice = total(5)

assert(invoice, 7)

fee = 3

assert(invoice, 8)
```

[NUC 18](nuc-0018.md) specifies parameter-parenthesis omission for a named
arrow definition or method with exactly one untyped ordinary identifier
parameter. `def total(amount) => amount + fee` remains valid; the optional
untyped multiple-parameter arrow spelling is demonstrated in
[bare multiple-parameter named arrows](#bare-multiple-parameter-named-arrows).
Calls retain their parentheses; typed/mixed multiple-parameter arrows have the
separate NUC29 spelling below. The expression still follows
[NUC 12](nuc-0012.md). [NUC 19](nuc-0019.md)
specifies the corresponding narrow indented-colon form, demonstrated in
[single-parameter indented block definitions](#single-parameter-indented-block-definitions).

**Named callbacks and aliases follow redefinition; value freezes the definition**

```nuc
def scale number => number * 2

callback = scale
snapshot = scale.value
result = callback(3)
frozen = snapshot(3)
mapped = [1, 2].map(scale)

def scale number => number * 3

assert(result, 9)
assert(frozen, 6)
assert(mapped, [3, 6])

scale = number => number * 4

assert(result, 12)
assert(frozen, 6)
assert(mapped, [4, 8])

def scale number => number * 5

assert(result, 15)
assert(frozen, 6)
assert(mapped, [5, 10])
```

**Callable properties follow replacement and deletion through either spelling**

```nuc
class Handler

handler = Handler()
handler.operation = number => number + 1
dotted = handler.operation(2)
indexed = handler["operation"](2)

handler.operation = null

assert(dotted, null)
assert(indexed, null)

handler.operation = number => number + 2

assert(dotted, 4)
assert(indexed, 4)

delete handler.operation

assert(dotted, null)
assert(indexed, null)

handler.operation = number => number + 3

assert(dotted, 5)
assert(indexed, 5)
```

**A null or non-callable parameter shadows an outer function**

```nuc
def operation number => 99

def apply operation number => operation(number)

callback = null
result = apply(callback, 3)

assert(result, null)

callback = number => number * 2

assert(result, 6)

failure = null

try:
    apply(7, 3)
catch error:
    failure = error

assert(failure, TypeError("operation is not a function"))
assert(operation(3), 99)
```

**A lambda has three equivalent forms**

```nuc
list = [1, 2, 3]

assert(list.find(function(element) { return element == 3 }), 3)
assert(list.find(element => { return element == 2 }), 2)
assert(list.find(element => element == 1), 1)
```

**A query over a class list depends on the population and on what it reads**

- The chain is re-run when either threshold changes, not when it is written.

```nuc
class Result(score: int):
    this.score = score

Result(10); Result(15); Result(20)

upperThreshold = 18
lowerThreshold = 12

list = Result.filter(r => r.score > lowerThreshold).filter(r => r.score < upperThreshold)

assert(list.length, 1)
assert(list[0].score, 15)

lowerThreshold = 7

assert(list.length, 2)
assert(list[0].score, 10)
assert(list[1].score, 15)

upperThreshold = 14

assert(list.length, 1)
assert(list[0].score, 10)
```

Full detail: [README.md §9](README.md#9-functions), [NUC 8](nuc-0008.md).

---

## 10. Transactions

**A statement and everything it triggers are one transaction**

- The rule throws while `a = 6` is propagating, so the assignment is rolled back.
- Afterwards the state is exactly what it was.

```nuc
a = 5

if a > 5:
    throw 'INVALID_VALUE'

try:
    a = 6
catch error:
    assert(error, "INVALID_VALUE")

assert(a, 5)
```

**A caught failure cancels only the propagation it queued**

- The observer of `source` must not run for the aborted update.
- The unrelated dependent of `trigger` was already queued and still runs.

```nuc
trigger = 0
source = 1
observations = 0

if source > 0:
    observations += 1

if trigger > 0:
    try:
        source = 2
        throw "ABORT"
    catch error:
        if error != "ABORT":
            throw error

remaining = trigger + 10
trigger = 1

assert(source, 1)
assert(observations, 1)
assert(remaining, 11)
```

**A deletion permits temporary undefined reads only during its cascade**

- Dependents settle to `null` while the removed name propagates.
- The direct read after the cascade is a reference error, not another undefined read.

```nuc
trigger = 0
source = 1
dependent = source + 1

if trigger > 0:
    delete source

def read_after_update():
    trigger = 1
    try:
        source
    catch error:
        return error
    return "NO_ERROR"

assert(read_after_update(), ReferenceError("source is not defined"))
assert(dependent, null)
```

**An instance rejected at creation is not registered and its name is not bound**

- The rule throws while the instance is being made, so nothing is left behind.

```nuc
class User(first: str, last: str):
    this.first = first
    this.last = last

if $User.first.length < 3:
    throw 'INVALID_USER'

try:
    user1 = User('F', 'L')
catch error:
    assert(error, "INVALID_USER")

assert(User.length, 0)

try:
    user1
catch error:
    assert(error, ReferenceError("user1 is not defined"))
```

**A thrown value may be a number or a string**

- What `catch` binds is the value that was thrown.

```nuc
length = 0.1

try:
    if length < 1:
        throw length
catch error:
    assert(error, 0.1)

try:
    if length < 1.1:
        throw 'length'
catch error:
    assert(error, "length")
```

Full detail: [README.md §10](README.md#10-transactions), [NUC 9](nuc-0009.md).

---

## 11. Built-in Objects

**A list function re-evaluates when the list it reads is mutated**

- `count` is stated once and answers for every later `push` and `pop`.

```nuc
list = []
count = list.filter(n => n % 2)

list.push(1)

assert(count.length, 1)

list.push(2)

assert(count.length, 1)

list.push(3)

assert(count.length, 2)

list.pop()

assert(count.length, 1)
```

**Built-in calls take part in the graph like any other expression**

- `String.fromCharCode` and `Math.floor` are read by a rule, which then holds for the instance that already exists.

```nuc
class Product

product1 = Product()

class Quality

product1.quality = Quality()
product1.quality.score = 15

assert(product1.quality.class, null)

$Quality.class = String.fromCharCode(65 + Math.floor($Quality.score / 10))

assert(product1.quality.class, "B")
```

**A regular expression may guard a type**

- The guard is a standing rule, so it is the assignment that fails, not a later check.

```nuc
class User

if not /.{4,8}/.test($User.password):
    throw 'INVALID_PASSWORD'

user1 = User()

assert(user1.password, null)

try:
    user1.password = 'PAS'
catch error:
    assert(error, "INVALID_PASSWORD")
```

Full detail: [README.md §11](README.md#11-built-in-objects), [NUC 10](nuc-0010.md).

- The [NUC 146 candidate](nuc-0146.md) adds native static `Math.cube(value)`.
  Convert the first value intrinsically, square it, then multiply by that
  same converted value with separate ordinary multiplications, preserving
  their rounding and signs rather than promising equivalence to `** 3`.
  All argument expressions still evaluate once left to right, including
  ignored extras and reads following Undefined. The existing top-level gate,
  live-null deferral, shadowing and rollback remain; no alias or syntax is
  added. The complete [reactive argument-dependency example](README.md#reactive-cubing-argument-dependencies)
  and [root contract](../nucleoid.spec.md#reactive-cubing) cover recovery.

---

## 12. Reasoning Operations

**A live explanation follows rewritten ancestry even when its value stays the same**

- Adding `d` to the relationship changes the explanation before it changes `c`.
- Later changes to `d` update the explanation's values too.

```nuc
a = 1
b = a + 2
c = b * 2
trace = why c
d = 0

b = a + d + 2

assert(trace.length, 4)
assert(trace[0].holds, 6)
assert(trace[1].from, ["a", "d"])

d = 5

assert(trace[0].holds, 16)
```

**An empty impact selection follows new relationships and their removal**

- The source does not have to change for its impact to change.

```nuc
a = 1
exposure = affects a

assert(exposure, [])

b = a + 1
c = b * 2

assert(exposure.map(step => step.node), ["b", "c"])

b = 0

assert(exposure, [])

b = a + 1

assert(exposure.map(step => step.node), ["b", "c"])
```

**An empty model selection follows declarations and deletions but excludes observers**

```nuc
inventory = model |> why

assert(inventory, [])

a = 1
b = a + 1

assert(inventory.map(step => step.node), ["a", "b"])

delete b

assert(inventory.map(step => step.node), ["a"])

b = a + 2
trace = why b

assert(inventory.map(step => step.node), ["a", "b"])
assert(inventory[1].holds, 3)

trace = a + 0

assert(inventory.map(step => step.node), ["a", "b", "trace"])
assert((affects a).map(step => step.node), ["b", "trace"])

trace = why b

assert(inventory.map(step => step.node), ["a", "b"])
assert((affects a).map(step => step.node), ["b"])
```

**An explanation stays subscribed while its property is absent**

```nuc
class Item

item = Item()
trace = why item.amount

assert(trace, [])

item.amount = 3

assert(trace[0].holds, 3)
assert(trace[0].node, "item.amount")

delete item.amount

assert(trace, [])

item.amount = 4

assert(trace[0].holds, 4)
```

**An impact walk stops at reasoning observers**

- A value computed from an explanation is not an indirect model consequence of the explained source.

```nuc
a = 1
b = a + 1
trace = why b
size = trace.length
exposure = affects a

assert(exposure.map(step => step.node), ["b"])

secondTrace = why b
secondSize = secondTrace.length

assert(exposure.map(step => step.node), ["b"])
```

**The value property freezes a selection against structural changes**

```nuc
a = 1
exposure = affects a
frozen = exposure.value

b = a + 1

assert(exposure.map(step => step.node), ["b"])
assert(frozen, [])

a = 2

assert(exposure[0].holds, 3)
assert(frozen, [])
```

**A rejected rewrite restores the explanation and its original subscriptions**

```nuc
a = 1
alternative = 1
b = a + 1
trace = why b
exposure = affects a

try:
    b = alternative + 1
    throw "REJECTED_REWRITE"
catch error:
    assert(error, "REJECTED_REWRITE")

assert(trace[0].from, ["a"])
assert(exposure.map(step => step.node), ["b"])

alternative = 4

assert(trace[0].holds, 2)

a = 3

assert(trace[0].holds, 4)

b = alternative + 1

assert(trace[0].from, ["alternative"])
assert(exposure, [])
```

Full detail: [README.md §12](README.md#12-reasoning-operations), [NUC 11](nuc-0011.md).

---

## 13. Error Reference

**Reading something that was never defined is a reference error**

- The message names what was missing, and is part of the observable behaviour.

```nuc
try:
    t = e + 1
catch error:
    assert(error, ReferenceError("e is not defined"))
```

**An assignment that would close a cycle is refused**

- `number2` already reads `number1`, so `number1` may not be stated in terms of `number2`.

```nuc
number1 = 10
number2 = number1 * 10

assert(number2, 100)

try:
    number1 = number2 * 10
catch error:
    assert(error, TypeError("Circular Dependency"))
```

**value may not be used as a property name**

- The name is reserved for reading a value without depending on it.

```nuc
class Schedule

class Place

value = Schedule()

assert(value, { "id": "value" })

try:
    value.value = Place()
catch error:
    assert(error, TypeError("Cannot use 'value' as a property"))
```

**A class-level rule may not be declared in a non-class block**

```nuc
class Person

person1 = Person()
person1.weight = 90
person1.height = 1.8

try:
    {
        weight = person1.weight
        height = person1.height
        $Person.bmi = weight / (height * height)
    }
catch error:
    assert(error, SyntaxError("Cannot define class declaration in non-class block"))
```

Full detail: [README.md §13](README.md#13-error-reference), [NUC 9](nuc-0009.md).

---

## Single-parameter indented block definitions

**Single parameter block definitions preserve live inputs**

```nuc
fee = 2

def total amount:
    if amount > 0:
        return amount + fee
    return fee

invoice = total(5)

assert(invoice, 7)
assert(total(0), 2)

fee = 3

assert(invoice, 8)
assert(total(0), 3)
```

[NUC 19](nuc-0019.md) specifies this optional spelling for one untyped ordinary
identifier and a real indented colon suite. The same body under
`def total(amount):` remains valid, including both return paths and live
external inputs. Calls and all other accepted signatures retain their syntax
and behavior; inline and brace suites do not gain the bare parameter spelling.

---

## Typed single-parameter named arrows

**Typed single parameter named arrows preserve live inputs**

```nuc
fee = 2

def add_fee amount: int => amount + fee

result = add_fee(5)

assert(result, 7)

fee = 4

assert(result, 9)

def add_fee amount: int => amount * fee

assert(result, 20)
```

[NUC 20](nuc-0020.md) specifies this optional spelling, keeping the existing
`def add_fee(amount: int) => ...` form valid and equivalent. Only immediate
`Identifier`, `Colon`, `Identifier`, `Arrow` tokens after the required name gain
the optional spelling; the annotation is unchanged metadata. Typed bare inline/braced blocks,
other parameter/type forms and logical header breaks remain unsupported.
NUC18/19 spellings, expression bodies, calls and runtime behavior are unchanged.

---

## Reactive numeric clamping

**Numeric clamping bounds live inventory levels**

```nuc
stock = 12
minimum = 0
capacity = 10

usable = Math.clamp(stock, minimum, capacity)

assert(usable, 10)

stock = -3

assert(usable, 0)

minimum = 2

assert(usable, 2)

stock = 7

assert(usable, 7)

capacity = 5

assert(usable, 5)
```

[NUC 21](nuc-0021.md) specifies this static runtime capability; its proposal
header records its status. The result follows ordered min/max coercion,
including numeric `NaN`, equal/reversed bounds, infinities and signed zeros.
Omitted inputs supply numeric `NaN`; extra argument expressions are still
evaluated left to right and included in the existing undefined gate.
See [README.md §11](README.md#11-built-in-objects) for the reference example
and static/member-read limits.

---

## Reactive numeric interpolation

**Numeric interpolation keeps an animated position live**

```nuc
origin = 0
destination = 100
progress = 0.25

coordinate = Math.lerp(origin, destination, progress)

assert(coordinate, 25)

progress = 0.5

assert(coordinate, 50)

destination = 80

assert(coordinate, 40)

origin = 20

assert(coordinate, 50)

progress = 1.5

assert(coordinate, 110)
```

[NUC 22](nuc-0022.md) specifies this static runtime capability; its header
records its status. Intrinsic numeric conversion precedes ordinary subtraction,
multiplication and addition in that order. Weights are not clamped, so this
position extrapolates past the destination. Equal/reversed endpoints, infinities,
overflow, cancellation, numeric `NaN` and signed zeros follow the ordered formula,
not endpoint shortcuts or a fused alternative. Every supplied expression,
including extras, runs once left to right and keeps the existing undefined gate
and live-null/deferred context. See [README.md §11](README.md#11-built-in-objects)
for the reference example, arity and static/member-read limits.

---

## Reactive unit-interval saturation

**Unit-interval saturation bounds live animation opacity**

```nuc
# Unit-interval saturation bounds live animation opacity

class Fade(level):
    this.level = level

$Fade.opacity = Math.saturate($Fade.level)

fade = Fade(0.4)

assert(fade.opacity, 0.4)

fade.level = 2

assert(fade.opacity, 1)

fade.level = -1

assert(fade.opacity, 0)
```

- [NUC 23](nuc-0023.md) specifies static unit-interval saturation.
- The normative [saturation section](../nucleoid.spec.md#reactive-unit-interval-saturation)
  defines ordered `Math.clamp(value, 0, 1)` through the accepted extremum folds.
- Intrinsic conversion, numeric `NaN`, infinities and signed zeros follow that
  composition, not input validation, conversion skips or endpoint shortcuts.
- Every expression, including ignored extras, runs once left to right with
  existing dependencies, undefined/live-null gates and transaction recovery.
- Class-rule property syntax and ordinary lookup are unchanged.
- See [README.md §11](README.md#11-built-in-objects) for the exact executable
  reference example.

---

## Bare typed single-parameter indented block definitions

**Typed block definitions preserve both live return paths**

```nuc
# Typed block definitions preserve both live return paths

fee = 2

def total amount: int:
    if amount > 0:
        return amount + fee
    return fee

invoice = total(5)

assert(invoice, 7)
assert(total(0), 2)

fee = 3

assert(invoice, 8)
assert(total(0), 3)
```

- [NUC 24](nuc-0024.md) describes the optional single typed parameter spelling.
- `def total(amount: int):` with the same suite remains valid and equivalent;
  both return paths are used, and external inputs remain live.
- Require immediate parameter/colon/annotation/colon tokens followed by normal
  body newline layout and a real indent. Blank/comment lines are allowed;
  header-line logical breaks/semicolons, inline/braced bare suites and other
  parameter/type forms are not added.
- Annotations remain identifier metadata, not type constraints or dependencies.
- Calls, NUC18/19/20 forms, all explicit signatures, no implicit block return,
  receivers/init/super, scope limitations, snapshots, rollback and resource
  bounds retain their existing behavior.
- See [README.md §9](README.md#9-functions) for the exact executable reference
  example and the normative
  [typed-block section](../nucleoid.spec.md#bare-typed-single-parameter-indented-block-definitions).

---

## Logical compound assignments

**Logical compound assignments keep their reactive relationships**

```nuc
available = false
fallback = false
available ||= fallback
assert(available, false)
fallback = true
assert(available, true)
allowed = true
allowed &&= available
assert(allowed, true)
available = false
assert(allowed, false)
```

- [Accepted NUC 26](nuc-0026.md) adds optional spellings of the existing expanded
  logical assignments; every paired case passed independent evaluation.
- `available ||= fallback` means `available = available || (fallback)`,
  and `allowed &&= available` means `allowed = allowed && (available)`.
- A standing relationship is always installed, even when its logical evaluation
  skips the right operand. Later dependency updates use the target's current
  value, with no new conditional-write or imperative-update mode.
- Old `=`, `&&`, `||`, `and`, `or`, and arithmetic compounds remain valid.
- The executable reference counterpart is
  `Nucleoid preserves logical compound assignment relationships` in
  `tests/reference.md`; see [README.md §2](README.md#2-variables).

---

## Bare multiple-parameter named arrows

**Multiple parameter named arrows keep live inputs**

```nuc
bias = 1
def total left right => left + right + bias
result = total(2, 3)
assert(result, 6)
bias = 4
assert(result, 9)
```

Under [accepted NUC 27](nuc-0027.md),
`def total(left, right) => left + right + bias` remains valid and exactly
equivalent. Only the complete comma-separated list of at least two untyped
ordinary identifiers immediately followed by `=>` on the same logical line
qualifies. No logical newline, semicolon or comment-induced break is skipped.
Bare inline/braced blocks, defaults, destructuring, rest
parameters, trailing bare commas and return annotations are not added.
Typed/mixed arrow lists have the separate NUC29 spelling below.
Calls and anonymous arrows are unchanged; parenthesized, single-parameter
typed-arrow and typed/untyped single-parameter block alternatives remain valid.

---

## Bare multiple-parameter indented blocks

**Multiple parameter blocks keep live inputs**

```nuc
bias = 1
def total left right =>
    left + right + bias
result = total(2, 3)
assert(result, 6)
bias = 4
assert(result, 9)
```

- [NUC 28](nuc-0028.md) spells the same block as
  `def total(left, right):` with exactly the same body; methods and `init` share
  the same parser. Two or more untyped ordinary identifiers form the complete
  comma-separated header immediately followed by its suite colon.
- Skip no logical newline, semicolon or comment-induced break inside the header.
  The colon must immediately lead to `Newline` or `Indent`, and the first
  non-newline/non-semicolon token from that body break must be a real `Indent`.
  Blank/comment lines and normal suite layout remain valid; `:;` does not qualify.
- NUC30 separately adds typed/mixed multiple indented block headers below;
  NUC28's untyped forms remain unchanged. Inline/braced bare suites, trailing bare
  commas, defaults, destructuring, rest and return annotations remain unsupported.
  Ordinary indented bodies may contain existing branches and inner blocks.
- All parenthesized forms, NUC27 arrows and single typed/untyped guards remain
  valid. Binding, explicit/bare/no returns, noncapturing scope, receivers,
  snapshots, redefinition, graphs and rollback retain the existing block behavior.

---

## Bare typed multiple-parameter named arrows

**Typed multiple parameter named arrows keep live inputs**

```nuc
bias = 1
def total left: int, right => left + right + bias
result = total(2, 3)
assert(result, 6)
bias = 4
assert(result, 9)
```

- [NUC 29](nuc-0029.md) adds an optional spelling of
  `def total(left: int, right) => left + right + bias`, without replacing any
  accepted form.
- Two or more ordinary identifier parameters may mix the existing ordinary
  identifier annotations in any position; at least one annotation distinguishes
  the new forms from NUC27's entirely untyped lists. Metadata and argument
  binding are unchanged, with no runtime type enforcement.
- Require the complete immediate comma-separated sequence followed by `=>`;
  skip no logical newline, semicolon, indentation or comment-induced break.
  NUC29 itself adds no blocks; NUC30's separate typed/mixed indented spelling
  follows below. Bare inline/braced suites, trailing bare commas, new
  parameter/type syntax and call-site omission are not added.
- The named return block, body expressions, methods/init/receivers, external
  dependencies, aliases, snapshots, redefinition and transactions retain their
  parenthesized behavior. NUC28 untyped blocks and every single guard remain
  unchanged; blocks gain no implicit return.
- Full grammar, exact errors and positions are in the authoritative
  [typed multiple-parameter arrow section](../nucleoid.spec.md#bare-typed-multiple-parameter-named-arrows).

---

## Bare typed multiple-parameter indented blocks

**Typed multiple parameter blocks keep live inputs**

```nuc
bias = 1
def total left: int, right =>
    left + right + bias
result = total(2, 3)
assert(result, 6)
bias = 4
assert(result, 9)
```

- [NUC 30](nuc-0030.md) describes the optional spelling of
  `def total(left: int, right):` with exactly the same indented body, including
  methods and `init`.
- The complete immediate list has at least two ordinary identifiers and may
  annotate any position with the existing `Colon Identifier` metadata. At least
  one annotation distinguishes the new forms; all-untyped lists remain NUC28.
  Annotations do not introduce lookups, dependencies or runtime type checks.
- Skip no logical header breaks. Immediately after the suite colon require
  `Newline` or `Indent`, then a real `Indent` after only normal newline/semicolon
  layout; `:;` never qualifies. Blank/comment lines remain suite layout.
- A final untyped parameter's following colon is the suite delimiter. A final
  typed parameter has its annotation colon/name and a separate suite colon.
  The unchanged suite parser owns that final colon and the entire body.
- Keep every accepted parenthesized/single/multiple form, NUC24 typed blocks
  and NUC29 arrows. Inline/braced bare suites, trailing commas, richer
  parameter/type syntax, return annotations and call-site changes are not added.
- Multiple statements, branches, nesting, explicit/bare/no returns, local
  shadowing, noncapturing scope, receivers/init/super, aliases/snapshots, reactive
  inputs, graph dependencies and rollback retain the parenthesized behavior.
- Full grammar and exact diagnostics are in the authoritative
  [typed multiple-parameter block section](../nucleoid.spec.md#bare-typed-multiple-parameter-indented-block-definitions).

---

## Implicit iterator indented loops

**Implicit iterator loops keep one shot updates**

```nuc
class Reading
first = Reading()
first.amount = 2
second = Reading()
second.amount = 5
scale = 2
for Reading:
    it.scaled = it.amount * scale
assert(first.scaled, 4)
scale = 3
assert(first.scaled, 4)
for Reading:
    it.scaled = it.amount * scale
assert(first.scaled, 6)
assert(second.scaled, 15)
```

- Accepted [NUC 31](nuc-0031.md) specifies `for Reading:` as exactly
  `for it of Reading:` with that same genuinely indented body. Existing
  explicit `of`/`in` loops and their arbitrary expressions remain valid.
- The source is exactly one ordinary identifier and is evaluated before local
  `it` is bound. Each loop walks its current snapshot once; later changes to
  `scale` or the class population do not re-run a previous body.
- Lists likewise visit only registered typed instances, preserving order and
  duplicates while skipping primitives, null elements and plain objects.
  Noniterable sources retain their existing errors, without auto-invocation.
- The [NUC 51 candidate](nuc-0051.md) also accepts String snapshots without
  changing List filtering; see [string iteration](#string-iteration).
- The [NUC 127 draft](nuc-0127.md) also permits `for Reading` before the
  same genuine indented suite. Contextual Rust identifiers such as `while`,
  `enum` and `model` qualify too; no keyword or token is added.
- Require the identifier and optional colon followed by newline/indent and a real indent
  after only normal newline/semicolon layout; a header-line `;` or `:;` never qualifies. No
  inline/braced/missing-indent, parenthesized or expression-source shorthand
  is added.
- Nested `it` shadowing/restoration, receivers, return propagation, body
  control flow, graph dependencies, rollback and resource limits are unchanged.
- Explicit single-name and two-name entry loops retain their required colon.
- Full grammar and exact diagnostics are in the authoritative
  [implicit iterator loop section](../nucleoid.spec.md#implicit-iterator-indented-loops).

---

**Indented named arrows keep live inputs**

- The optional NUC32 layout returns exactly one expression through the existing
  named return block; the same colon suite with explicit `return` remains valid.
- External inputs remain live; parameter annotations are unchanged metadata.

```nuc
bias = 1
def total left: int, right =>
    left + right + bias
result = total(2, 3)
assert(result, 6)
bias = 4
assert(result, 9)
```

---

**Smooth cubic transitions preserve clamped endpoints**

```nuc
lower = 0
upper = 8
value = -2
unit = Math.saturate((value - lower) / (upper - lower))
eased = Math.smoothstep(lower, upper, value)
assert(unit, 0)
assert(eased, 0)
value = 2
assert(unit, 0.25)
assert(eased, 0.15625)
value = 6
assert(unit, 0.75)
assert(eased, 0.84375)
value = 10
assert(unit, 1)
assert(eased, 1)
```

- [Accepted NUC 33](nuc-0033.md) defines lower/upper/value argument order,
  independent live normalization controls and the exact ordered cubic.
- Equal or reversed bounds and nonfinite values follow accepted normalization
  and maximum-then-minimum composition, without range validation or shortcuts.

**Indented else suites preserve conditional chains**

```nuc
class Stock
item = Stock()
item.quantity = 0
limit = 5
if item.quantity > limit:
    item.status = "HIGH"
else if item.quantity > 0:
    item.status = "LOW"
else
    item.status = "EMPTY"
assert(item.status, "EMPTY")
item.quantity = 2
assert(item.status, "LOW")
item.quantity = 8
assert(item.status, "HIGH")
limit = 10
assert(item.status, "LOW")
item.quantity = 0
assert(item.status, "EMPTY")
```

- Accepted [NUC 34](nuc-0034.md) makes only a final real-indented `else` colon
  optional; the same source with `else:` remains equivalent.
- This legacy control deliberately retains every condition colon.
  [NUC 49](nuc-0049.md) also permits their omission before genuine indentation,
  with unchanged branch order.

**Smooth quintic transitions preserve clamped endpoints**

```nuc
lower = 0
upper = 8
value = -2
unit = Math.saturate((value - lower) / (upper - lower))
eased = Math.smootherstep(lower, upper, value)
assert(unit, 0)
assert(eased, 0)
value = 2
assert(unit, 0.25)
assert(eased, 0.103515625)
value = 6
assert(unit, 0.75)
assert(eased, 0.896484375)
value = 10
assert(unit, 1)
assert(eased, 1)
```

- Accepted [NUC 35](nuc-0035.md) specifies lower/upper/value normalization and
  the ordered quintic, retaining every independent unit-control assertion.
- The clamped normalization supplies the displayed endpoint results; rounded
  interior polynomial values are not promised to stay in `[0, 1]`.
- Equal/reversed bounds, nonfinite values, coercion and deferred reads follow
  the existing arithmetic composition without validation or shortcuts.

**Floor fractional parts preserve negative and rounded endpoints**

```nuc
value = -2.75
whole = Math.floor(value)
fraction = Math.fract(value)
assert(whole, -3)
assert(fraction, 0.25)
value = 0.5
assert(whole, 0)
assert(fraction, 0.5)
value = 2
assert(whole, 2)
assert(fraction, 0)
value = -0.00000000000000000001
assert(whole, -1)
assert(fraction, 1)
```

- Accepted [NUC 36](nuc-0036.md) adds only static `Math.fract(value)`;
  the existing `value - Math.floor(value)` remains valid and equivalent.
- Convert intrinsically, then compute floor and subtraction in that order.
  The tiny negative endpoint rounds to exactly one without clamping; no strict
  `[0, 1)` guarantee is made. Independent floor controls remain unchanged.
- Nonfinite values, coercion, omitted inputs, ignored-extra reads/effects,
  deferred properties, transactions and recovery retain the existing machinery.

**Comma-free named arrows keep live inputs**

```nuc
bias = 1
def total left right => left + right + bias
result = total(2, 3)
assert(result, 6)
bias = 4
assert(result, 9)
```

- [NUC 37](nuc-0037.md) adds an additional untyped named-arrow
  header guard; the same program with `def total left, right =>` remains
  equivalent. Calls, anonymous arrows, body layout and live dependencies
  retain their existing grammar and behavior.

## Reactive inverse interpolation

**Inverse interpolation handles descending live ranges**

```nuc
start = 10
end = 2
sample = 8
weight = Math.inverseLerp(start, end, sample)
assert(weight, 0.25)
sample = 4
assert(weight, 0.75)
sample = 14
assert(weight, -0.5)
start = 18
assert(weight, 0.25)
```

- Accepted [NUC 38](nuc-0038.md) adds only unshadowed static
  `Math.inverseLerp(start, end, value)`. The accepted arithmetic
  `(value - start) / (end - start)` remains available and equivalent.
- Convert intrinsically, then compute numerator subtraction, span subtraction
  and division in exactly that order. Do not clamp, reorder ranges, shortcut
  endpoints or scale to avoid overflow. Descending ranges are valid.
- Nonfinite results, missing inputs, ignored-extra effects/reads, deferred
  properties and transactional recovery retain the existing machinery.
- The authoritative
  [inverse-interpolation section](../nucleoid.spec.md#reactive-inverse-interpolation)
  and the [reference](README.md#reactive-inverse-interpolation) give the full contract.

## Reactive range remapping

**Range remapping handles descending live source and target ranges**

```nuc
start = 10
end = 2
targetStart = 30
targetEnd = 10
sample = 8
mapped = Math.remap(start, end, targetStart, targetEnd, sample)
assert(mapped, 25)
sample = 4
assert(mapped, 15)
sample = 14
assert(mapped, 40)
start = 18
assert(mapped, 25)
```

- Accepted [NUC 39](nuc-0039.md) adds only unshadowed static
  `Math.remap(start, end, targetStart, targetEnd, value)`. The accepted
  `Math.lerp(targetStart, targetEnd, Math.inverseLerp(start, end, value))`
  remains available for the same numeric composition.
- Convert intrinsically, then subtract, subtract, divide, subtract, multiply
  and add, with separate rounding in exactly that order. Do not clamp, reorder
  ranges, rescale or shortcut endpoints; descending ranges and extrapolation
  are intentional.
- New-call expressions run once in listed order, unlike the nested spelling's
  target-first argument order. The sealed demonstrations use pure reads.
- Deferred inputs, ignored-extra reads/effects, strict failures and rollback
  retain the existing machinery. The authoritative
  [remapping section](../nucleoid.spec.md#reactive-range-remapping) and
  [reference](README.md#reactive-range-remapping) define the full contract.

## Comma-free bare indented blocks

**Comma-free blocks keep live input relationships**

```nuc
bias = 1
def combined left right:
    total = left + right
    return total + bias
left = 2
right = 3
reading = combined(left, right)
assert(reading, 6)
bias = 4
assert(reading, 9)
left = 5
assert(reading, 12)
```

- [NUC 40](nuc-0040.md) adds an optional wholly untyped bare block
  header with at least two names and no parameter commas. The final colon
  and genuine indentation remain mandatory; this is a statement suite,
  not an arrow expression or an implicit-return form.
- `def combined left, right:` and `def combined(left, right):` with this
  exact body remain valid. Body, call, list, object and anonymous-function
  punctuation is unchanged; typed/mixed lists still keep their commas.
- All other grammar, graph relationships and transactional behavior follow
  the [authoritative section](../nucleoid.spec.md#comma-free-bare-indented-blocks).

## Reactive flat mapping

**Flattened batches retain live object identities**

```nuc
class Task(label):
    this.label = label
task1 = Task("alpha")
task2 = Task("beta")
batches = [[task1], [task2, task1]]
flattened = batches.flatMap(batch => batch)
labels = flattened.map(task => task.label)
assert(labels, ["alpha", "beta", "alpha"])
task1.label = "gamma"
assert(labels, ["gamma", "beta", "gamma"])
first = flattened[0]
first.label = "delta"
assert(task1.label, "delta")
assert(labels, ["delta", "beta", "delta"])
task3 = Task("third")
batches.push([task3])
assert(labels, ["delta", "beta", "delta", "third"])
assert(batches.length, 3)
```

- Accepted [NUC 41](nuc-0041.md) adds the same one-level query to lists and
  class populations. It preserves duplicates, order and identities without
  mutating the receiver or recursively flattening deeper lists.
- The callback receives one snapshotted item, just as for `map`. Real reads,
  member updates, supplied-argument effects and errors retain their existing
  reactive and transactional behavior. Returning null alone does not imply
  the null read made by an explicit intermediate reducer.
- Existing map/reduce/concat programs remain valid. See the root
  [contract](../nucleoid.spec.md#reactive-flat-mapping) and the
  [reference](README.md#reactive-flat-mapping) for details.

## Reactive literal string replacement

**Literal replacement preserves frozen text normalizers**

```nuc
text = "archive::notes::today"
def normalize(value) => value.replaceAll("::", "/")
frozen = normalize.value
live = normalize(text)
snapshot = frozen(text)
assert(live, "archive/notes/today")
assert(snapshot, "archive/notes/today")
def normalize(value) => value.replaceAll("::", "-")
assert(live, "archive-notes-today")
assert(snapshot, "archive/notes/today")
text = "archive::notes"
assert(live, "archive-notes")
assert(snapshot, "archive/notes")
```

- Accepted [NUC 42](nuc-0042.md) adds literal all-occurrences string replacement.
  The function definition may be live or frozen without freezing its inputs.
- The method never mutates its receiver. Existing `replace` remains first-only;
  supplied arguments, actual reads and transactions keep their existing rules.
- See the [root contract](../nucleoid.spec.md#reactive-literal-string-replacement)
  and [reference](README.md#reactive-literal-string-replacement) for coercion,
  Unicode boundaries and inherited null/deferred behavior.

## Direct conditional alternatives

**Conditional alternatives keep frozen classifiers and live inputs separate**

```nuc
def classify(state, urgent):
    if state == "blocked"
        return "hold"
    else urgent
        return "fast"
    elif state == "ready"
        return "send"
    else:
        return "wait"
state = "ready"
urgent = false
live = classify(state, urgent)
frozen = classify.value
usingFrozen = frozen(state, urgent)
snapshot = usingFrozen.value
assert(live, "send")
assert(usingFrozen, "send")
urgent = true
assert(live, "fast")
assert(usingFrozen, "fast")
def classify(state, urgent):
    if state == "blocked"
        return "pause"
    else urgent
        return "rush"
    elif state == "ready"
        return "go"
    else:
        return "queue"
assert(live, "rush")
assert(usingFrozen, "fast")
assert(snapshot, "send")
state = "blocked"
assert(live, "pause")
assert(usingFrozen, "hold")
```

- [NUC 43](nuc-0043.md) adds only an optional spelling for genuine
  indented conditional alternatives. `else condition:` and `elif condition:`
  retain the complete AST and behavior of `else if condition:`.
- [NUC 49](nuc-0049.md) permits the additional colon-free spellings shown
  here, including initial and explicit else-if conditions, only at genuine
  indentation. Colon-bearing, mixed and legacy inline/braced suites remain
  valid wherever previously supported.
- Function definitions may be live or frozen without freezing their inputs.
  Ordinary noncapture, explicit returns, receiver scopes and transaction
  failures are unchanged; no receiver-frame repair is included.
- Explicit `else if`, unconditional `else:`/`elif:` and their accepted
  colon-free indented final forms remain supported. See the
  [root contract](../nucleoid.spec.md#colon-free-indented-conditional-suites) and
  [reference](README.md#conditionals) for layout and exact errors.

## Comma-free explicit object properties

**Compact records keep class rules independent**

```nuc
# Compact records keep class rules independent

class Ticket
first = Ticket()
second = Ticket()
first.amount = 2
second.amount = 5
$Ticket.payload = {reading: $Ticket.amount category: "sample" ready: true}
assert(first.payload.reading, 2)
assert(second.payload.reading, 5)
first.amount = 7
assert(first.payload.reading, 7)
assert(second.payload.reading, 5)
assert(first.payload.ready, true)
```

- [NUC 44](nuc-0044.md) uses the same ordered explicit
  properties and per-instance receiver reads as the comma-bearing spelling.
- The original form requires a key/colon pair after a fully parsed value.
  The [number-led form](#colon-free-number-led-object-values)
  also permits a key/number pair, only after every original parse fails.
  Shorthand qualification, list/call commas, class rules, aliases, `.value`
  snapshots and transaction failures remain unchanged.
- The [root contract](../nucleoid.spec.md#comma-free-explicit-object-properties)
  and [expression guidance](README.md#comma-free-explicit-properties)
  specify the bounded syntax. Comma-bearing forms remain supported.

## Colon-led assertion statements (Accepted NUC 45)

**Compact assertions verify class rules and snapshots**

```nuc
# Compact assertions verify class rules and snapshots

class Sensor
first = Sensor()
second = Sensor()
first.reading = 2
second.reading = 8
$Sensor.active = $Sensor.reading > 5
saved = second.active.value
assert: first.active, false
assert: second.active, true
second.reading = 1
assert: second.active, false
assert: saved, true
saved
# return: true
```

- Accepted [NUC 45](nuc-0045.md) lowers these statement-position checks
  exactly to `assert(actual, expected)`, which remains supported.
- Assertions do not install model rules or observers and do not replace the
  preceding program result. Class rules, `.value` snapshots and ordinary
  expression arguments retain their existing behavior.
- Only lowercase `assert` followed by `:` in statement position qualifies;
  existing typed declarations win before this new spelling is considered.

**Compact exception suites preserve independent class rules**

```nuc
# Compact exception suites preserve independent class rules

class Task(state: str):
    this.state = state
first = Task("open")
second = Task("open")
$Task.closed = $Task.state == "closed"
try
    first.state = "closed"
    throw "CANCEL"
catch issue
    assert(issue, "CANCEL")
assert(first.closed, false)
assert(second.closed, false)
first.state = "closed"
assert(first.closed, true)
assert(second.closed, false)
first.closed
# return: true
```

- Accepted [NUC 46](nuc-0046.md) changes only the optional suite colons.
  The same bodies with `try:` and `catch issue:` retain the complete AST,
  actual checks, explicit return, rollback and independent reactive rules.
- A real indent must qualify each omitted colon separately; inline/braced
  forms keep their existing required colons. The native REPL buffers a complete
  lexical bare `try` header through its catch until blank-line commit or EOF.

**Reasoning state filters separate supporting facts from derived totals**

```nuc
quantity = 3
subtotal = quantity * 10
total = subtotal + 2
facts = total |> why |> stated
conclusions = total |> why |> derived
assert(facts.map(step => step.node), ["quantity"])
assert(conclusions.map(step => step.node), ["total", "subtotal"])
quantity = 4
assert(facts[0].holds, 4)
assert(conclusions[0].holds, 42)
```

- The [NUC 48 candidate](nuc-0048.md) filters the explanation's existing
  step states without changing their order or live subscriptions.
- The accepted `.filter(step => step.state == "stated")` and
  `.filter(step => step.state == "derived")` spellings remain supported.
- Prefix `stated total` filters only `total` itself; it does not include
  supporting ancestors unless a preceding `why` selects them.

**Radian conversion keeps independent headings reactive**

```nuc
heading = 180
target = 90
radians = Math.toRadians(heading)
targetRadians = Math.toRadians(target)
assert(radians, Math.PI)
assert(targetRadians, Math.PI / 2)
heading = 360
assert(radians, Math.PI * 2)
assert(targetRadians, Math.PI / 2)
target = -90
assert(targetRadians, -Math.PI / 2)
```

- The [NUC 50 candidate](nuc-0050.md) intrinsically converts the first input
  and multiplies it by `PI / 180.0`, with division performed first.
  Finite maxima, signed zeros, subnormals and nonfinite inputs retain that
  exact composition; NaNs are classified without a payload guarantee.
- Omission supplies numeric NaN. Supplied Undefined, including an ignored
  extra, retains existing deferral. All expression effects/errors and namespace
  shadowing remain unchanged. The accepted arithmetic remains available;
  the [root specification](../nucleoid.spec.md#reactive-degree-to-radian-conversion)
  defines the complete contract.

## String iteration

**String iteration keeps independent receiver data separate**

```nuc
class Message(text):
    this.text = text
first = Message("ab")
second = Message("CD")
seen = []
for character of first.text:
    seen.push(character)
for character of second.text:
    seen.push(character)
assert(seen, ["a", "b", "C", "D"])
first.text = "xy"
assert(seen, ["a", "b", "C", "D"])
seen = []
for character of first.text:
    seen.push(character)
assert(seen, ["x", "y"])
assert(second.text, "CD")
```

- Each existing explicit `of`/`in` or implicit-`it` For statement evaluates
  its source once and snapshots one String per Unicode scalar.
- Later property updates do not replay the imperative body. Nested iteration
  bindings, enclosing `this`/`self`, early returns and transactional failures
  use the ordinary For machinery, not callbacks or a new iterator protocol.
- Empty Strings run no body. Supplementary characters stay whole, while
  combining marks and joiners remain separate scalars without normalization.
  Class populations and object-only List traversal are unchanged.
- Split/map remains available; its discarded map results are not a For
  statement's return value. The [root specification](../nucleoid.spec.md#string-iteration)
  defines the candidate contract and preserves legacy syntax.

## Read-only state versions

**Reactive property versions remain independent between instances**

```nuc
class Meter(seed):
    this.seed = seed
$Meter.total = $Meter.seed * 2
first = Meter(2)
second = Meter(3)
first.seed = 4
firstOriginal = first.total@first
firstLatest = first.total@last
firstPrevious = first.total@previous
secondOriginal = second.total@first
secondLatest = second.total@last
secondPrevious = second.total@previous
assert(firstOriginal, 4)
assert(firstLatest, 8)
assert(firstPrevious, 4)
assert(secondOriginal, 6)
assert(secondLatest, 6)
assert(secondPrevious, null)
```

- Each actual property slot retains its initial value and subsequent changes.
  Selection tracks the real owner identity; a constructor or class rule does
  not share one textual history between instances.
- A missing previous version defers to Null and stays live for recovery.
  No manual push, mirror property, wrapper, negative selector or deep object
  snapshot is needed. See [NUC 53](nuc-0053.md) and the
  [root contract](../nucleoid.spec.md#read-only-state-versions).

## Literal parameter defaults

**Defaulted calibration remains reactive to supplied arguments**

```nuc
def calibrate(raw, offset = 2) => raw + offset
sensor = 5
one = calibrate(sensor)
two = calibrate(7)
three = calibrate(9)
untouched = calibrate(2, 0)
assert(one, 7)
assert(two, 9)
assert(three, 11)
assert(untouched, 2)
sensor = 6
assert(one, 8)
```

- An omitted slot uses its scalar default; the supplied zero above remains
  zero. Reactive dependencies on supplied arguments still update callers.
- Parenthesized functions, methods and constructors use fresh effective
  parameter values before initializing their local history. No expression
  defaults, capture or bare-default syntax is introduced. See the
  [root contract](../nucleoid.spec.md#literal-parameter-defaults).

## Class-level state version anchors

**Inherited class receivers keep independent fixed history anchors**

```nuc
class Base(seed):
    this.x = seed
    this.orientation = 180
class Child: Base
    def init(seed):
        super(seed)
step = 1
$Base.x = $Base.x@0 - step
if $Base.orientation == 180:
    $Base.tag = "l4214"
    $Base.x = $Base.x@first - step
parent = Base(10)
child = Child(30)
assert([parent.x, child.x], [9, 29])
assert([parent.tag, child.tag], ["l4214", "l4214"])
assert([parent.x@first, child.x@first], [10, 30])
step = 2
assert([parent.x, child.x], [8, 28])
child.orientation = 0
child.orientation = 180
assert(child.x, 28)
assert(child.x@3, null)
```

- This is the appended inherited-anchor specification example. Each concrete
  property retains its first value even when a parent rule applies to a child.
  A guard re-evaluation repeats the anchored result, not another decrement.
- Non-self histories still observe real slots, including reset/recreation.
  Missing fixed self-entries do not seed themselves. Moving `@last`/`@previous`
  conditionals retain accepted imperative effects, while direct moving
  self-rules still raise `TypeError("Circular Dependency")`. See Draft NUC 55
  and the root **Class-level state version anchors** contract in
  `nucleoid.spec.md`.

## Reactive base two exponentiation

**Reactive power of two scaling**

```nuc
power = -1
amount = 80
factor = Math.exp2(power)
scaled = amount * factor
assert(scaled, 40)
amount = 20
assert(scaled, 10)
power = -2
assert(scaled, 5)
power = 2
assert(scaled, 80)
scaled
# return: 80
```

- Accepted [NUC 56](nuc-0056.md) provides the named base-two helper without
  changing accepted `Math.pow(2, power)`. The factor and scaled amount remain
  live; see the [root contract](../nucleoid.spec.md#reactive-base-two-exponentiation)
  for intrinsic conversion, ignored extras, deferral and numeric edge cases.

## Thin arrows and Python-style lambdas

**Thin arrows and lambdas chain live callbacks**

```nuc
threshold = 10
readings = [4, 12, 18]
alerts = readings.filter(reading -> reading > threshold)
labels = alerts.map(lambda reading: `R${reading}`)
assert(labels, ["R12", "R18"])
threshold = 15
assert(labels, ["R18"])
labels
# return: ["R18"]
```

- [NUC 57](nuc-0057.md) spells the same anonymous functions as
  `reading => reading > threshold` and a parenthesized `(reading) =>` arrow
  around the template body; the callbacks, their dependencies and the
  canonical `=>` arrow are unchanged.
  See the [root contract](../nucleoid.spec.md#thin-arrows-and-python-style-lambdas)
  for every accepted position and the places where `lambda` stays a name.

## Operator functions

**Operator functions keep lap times in numeric order**

```nuc
laps = [12.5, 9.8, 10.2]
best = laps[0]
assert(laps.sort((-)), [9.8, 10.2, 12.5])
laps.push(9.5)
assert(laps.sort((-)), [9.5, 9.8, 10.2, 12.5])
best
# return: 9.5
```

- [NUC 243](nuc-0243.md) passes `(-)`, the two-parameter function
  `(a, b) -> a - b`, as the comparator, so each in-place sort orders the
  lap times as numbers and the standing `best = laps[0]` follows the
  fastest lap. See the
  [root contract](../nucleoid.spec.md#parenthesized-operator-functions)
  for the sixteen operators and every position.

## Conditional expressions

**Conditional expressions grade live class records**

```nuc
class Student(name, score):
    this.name = name
    this.score = score
$Student.grade = $Student.score >= 90 ? "A" : $Student.score >= 75 ? "B" : "C"
ana = Student("Ana", 92)
ben = Student("Ben", 70)
honors = Student.filter(student => student.grade == "A").map(student => student.name)
assert(ben.grade, "C")
assert(honors, ["Ana"])
ben.score = 80
assert(ben.grade, "B")
ben.score = 95
assert(ben.grade, "A")
assert(honors, ["Ana", "Ben"])
honors
# return: ["Ana","Ben"]
```

- One class-level rule chains two conditionals to the right, in place of a
  class-level `if`/`elif`/`else` statement. Each student evaluates only its
  selected branch and is graded again when its score changes; the honors
  query follows the grades.
- See [NUC 59](nuc-0059.md) and the
  [root contract](../nucleoid.spec.md#conditional-expressions).

## Conditional list items and object entries

**Conditional items keep a ticket's escalation steps live**

```nuc
class Ticket
t = Ticket(priority=1)
steps = [
    "triage"
    "page on-call" if t.priority == 1
    "notify manager" if t.age > 5
]
assert: steps, ["triage", "page on-call"]
t.priority = 3
t.age = 7
steps
# return: ["triage","notify manager"]
```

- Every step after `triage` is a conditional item on a line of its own. A
  ticket without an `age` makes `t.age > 5` false, so the manager step stays
  out until the age is set; the paging step leaves when the priority drops,
  and no hole is left behind.
- See [NUC 222](nuc-0222.md) and the
  [root contract](../nucleoid.spec.md#conditional-list-items-and-object-entries).

## Nullish coalescing

**Nullish coalescing fills missing fields of live class records**

```nuc
class Product(name, price):
    this.name = name
    this.price = price
$Product.shown = $Product.price ?? "ask"
$Product.stock = $Product.count ?? 0
tea = Product("Tea", 4)
herb = Product("Herb", null)
labels = Product.map(product => `${product.name}: ${product.shown}`)
assert(herb.shown, "ask")
assert(herb.stock, 0)
assert(labels, ["Tea: 4", "Herb: ask"])
herb.price = 0
assert(herb.shown, 0)
assert(labels, ["Tea: 4", "Herb: 0"])
herb.count = 3
assert(herb.stock, 3)
labels
# return: ["Tea: 4","Herb: 0"]
```

- Two class-level rules default a missing price and stock count. Each product
  evaluates its own operands, `0` is kept as a real price, and the labels
  follow every change; an `||` default would store `null` for the null price.
- See [NUC 60](nuc-0060.md) and the
  [root contract](../nucleoid.spec.md#nullish-coalescing).

## Nil as null

**A nil default keeps every user's contact live**

```nuc
class User(name, email = nil):
    this.name = name
    this.email = email
$User.contact = $User.email ?? "no email"
ada = User("Ada")
bo = User("Bo", "bo@x.org")
assert([ada.contact, bo.contact], ["no email", "bo@x.org"])
ada.email = "ada@x.org"
bo.email = nil
[ada.contact, bo.contact]
# return: ["ada@x.org","no email"]
```

- Each user is written with the `nil` of Ruby and Go: the class parameter
  `email = nil` is a literal default, and the class-level rule
  `$User.contact` falls back to `"no email"` while a user's email is
  `nil`.
- Ada's new address replaces her fallback, and clearing Bo's with `nil`
  brings his back, as the same program written with `null` would. See
  [NUC 237](nuc-0237.md) and the
  [root contract](../nucleoid.spec.md#nil-as-null).

## Abbreviated combined comparisons

**Abbreviated comparisons sort garden beds by soil moisture**

```nuc
class Bed
roses = Bed(moisture=42.5)
herbs = Bed(moisture=12)
status = bed => bed.moisture < 20 or > 80 ? "check" : bed.moisture >= 35 and <= 60 ? "ideal" : "ok"
assert: [status(roses), status(herbs)], ["ideal", "check"]
herbs.moisture = 27.5
[status(roses), status(herbs)]
# return: ["ideal","ok"]
```

- Each band names the bed's moisture once: `bed.moisture < 20 or > 80` is
  `bed.moisture < 20 or bed.moisture > 80`, and
  `bed.moisture >= 35 and <= 60` is
  `bed.moisture >= 35 and bed.moisture <= 60`.
- Watering the herbs moves them from the `"check"` band to `"ok"`, while
  the roses stay `"ideal"`, as the written-out comparisons would. See
  [NUC 241](nuc-0241.md) and the
  [root contract](../nucleoid.spec.md#abbreviated-combined-comparisons).

## Instance list ranges and list queries

**Live leaderboards read instance lists by range and position**

```nuc
class Runner(name, time):
    this.name = name
    this.time = time
ana = Runner("Ana", 61)
ben = Runner("Ben", 58)
cy = Runner("Cy", 64)
cutoff = 62
latest = Runner.at(-1).name
qualified = Runner.list().filter(runner => runner.time < cutoff).map(runner => runner.name)
lastSlow = Runner.findLastIndex(runner => runner.time >= cutoff)
leaders = Runner[:2].map(runner => runner.name)
assert(latest, "Cy")
assert(qualified, ["Ana", "Ben"])
assert(lastSlow, 2)
assert(leaders, ["Ana", "Ben"])
cy.time = 60
assert(qualified, ["Ana", "Ben", "Cy"])
assert(lastSlow, -1)
dee = Runner("Dee", 63)
assert(latest, "Dee")
assert(lastSlow, 3)
assert(leaders, ["Ana", "Ben"])
qualified
# return: ["Ana","Ben","Cy"]
```

- `Runner.at(-1)` follows the newest runner, `Runner[:2]` keeps the first two
  in population order, and `Runner.findLastIndex(...)` searches from the end.
  Each declaration re-evaluates when a runner is created or a time changes.
- See [NUC 61](nuc-0061.md) and the
  [root contract](../nucleoid.spec.md#instance-list-ranges-and-list-queries).

## Quantifiers

**Quantifiers keep zone health true to every sensor**

```nuc
class Zone(name):
    this.name = name
class Sensor(zone, ok):
    this.zone = zone
    this.ok = ok
$Zone.healthy = all s in Sensor: s.zone != $Zone.name or s.ok
lab = Zone("lab")
dock = Zone("dock")
probe = Sensor("lab", true)
door = Sensor("dock", false)
alerts = Zone.filter(zone => not zone.healthy).map(zone => zone.name)
assert(lab.healthy, true)
assert(dock.healthy, false)
assert(alerts, ["dock"])
door.ok = true
assert(dock.healthy, true)
assert(alerts, [])
Sensor("lab", false)
assert(lab.healthy, false)
alerts
# return: ["lab"]
```

- The class-level rule states one claim per zone: every sensor is either in
  another zone or reports `ok`. Inside the condition, `$Zone.name` is the zone
  the rule is evaluated for, and `s` is the sensor being tested.
- Creating a sensor or changing one re-evaluates every zone's `healthy`, and
  `alerts` follows. The accepted spelling
  `Sensor.every(s => s.zone != $Zone.name or s.ok)` keeps working and gives
  the same results.
- See [NUC 62](nuc-0062.md) and the
  [root contract](../nucleoid.spec.md#quantifiers).

## Exponentiation

**Powers keep a kinetic energy model live**

```nuc
class Body(mass, speed):
    this.mass = mass
    this.speed = speed
$Body.energy = 0.5 * $Body.mass * $Body.speed ** 2
cart = Body(2, 3)
ball = Body(0.5, 4)
total = Body.reduce((sum, body) -> sum + body.energy, 0)
assert(cart.energy, 9)
assert(ball.energy, 4)
assert(total, 13)
cart.speed = 5
assert(cart.energy, 25)
assert(total, 29)
total
# return: 29
```

- The class-level rule states kinetic energy once for every body, and
  `$Body.speed ** 2` squares each body's own speed. Changing a speed
  re-evaluates that body's energy and the total that sums them.
- `$Body.speed ** 2` gives exactly `Math.pow($Body.speed, 2)`. Prefix
  operators apply to the whole power, so `-$Body.speed ** 2` is negative and
  `(-$Body.speed) ** 2` squares the negated speed.
- See [NUC 64](nuc-0064.md) and the
  [root contract](../nucleoid.spec.md#exponentiation).

## Member compound assignment

**Member compound assignment cleans imported rows in a loop**

```nuc
class Product
lamp = Product(sku=" ab-12 ", name=" Desk Lamp  ")
desk = Product(sku="cd-34 ", name="Desk ")
assert: [lamp.sku, desk.name], [" ab-12 ", "Desk "]
for Product
    it.sku .= trim().toUpperCase()
    it.name .= trim()
[lamp.sku, lamp.name, desk.sku, desk.name]
# return: ["AB-12","Desk Lamp","CD-34","Desk"]
```

- The loop visits every imported product and cleans its fields in place:
  `it.sku .= trim().toUpperCase()` is
  `it.sku = it.sku.trim().toUpperCase()`, so each statement names its
  field once.
- See [NUC 240](nuc-0240.md) and the
  [root contract](../nucleoid.spec.md#member-compound-assignment).

## Reactive common divisors and multiples

**Math.gcd keeps the largest square tile of every room live**

```nuc
depth = 240
widths = [360, 300]
tiles = widths.map(width -> Math.gcd(width, depth))
assert: tiles, [120, 60]
widths.push(400)
tiles
# return: [120,60,80]
```

- The rooms share a depth of 240. The largest square tile that covers a
  room without cutting is as wide as the greatest common divisor of the
  room's width and depth, so a 360-wide room takes tiles of 120 and a
  300-wide room tiles of 60.
- `tiles` maps every width, so a room pushed later, 400 wide, gets its tile
  of 80 at once.
  See [NUC 233](nuc-0233.md) and the
  [root contract](../nucleoid.spec.md#reactive-common-divisors-and-multiples).

## Reactive hyperbolic functions

**Math.acosh keeps the impedance of open-wire feed lines live**

```nuc
class Line
$Line.impedance = Math.round(120 * Math.acosh($Line.spacing / $Line.diameter))
twin = Line(spacing=12, diameter=2)
open = Line(spacing=150, diameter=2)
assert: [twin.impedance, open.impedance], [297, 601]
twin.spacing = 16
twin.impedance
# return: 332
```

- A line of two parallel wires in air has a characteristic impedance of
  about `120 * Math.acosh(spacing / diameter)` ohms, where `spacing` is
  the distance between the centres of the wires. Wires of diameter 2
  spaced 12 apart give about 297 ohms, and spaced 150 apart about 601.
- The class-level rule keeps the impedance of every line live: moving the
  twin line's wires 16 apart re-evaluates its impedance to 332, and the
  open line keeps its own.
  See [NUC 236](nuc-0236.md) and the
  [root contract](../nucleoid.spec.md#reactive-hyperbolic-functions).

## Reactive floored modulo

**Math.floorMod wraps a robot around the edges of a grid**

```nuc
grid = {width 8 height 6}
robot = {x 3 y 2}
dx = -13
dy = -9
cell = [Math.floorMod(robot.x + dx, grid.width), Math.floorMod(robot.y + dy, grid.height)]
assert: cell, [6, 5]
dx = 22
cell
# return: [1,5]
```

- On a grid whose edges wrap around, as on a torus, a robot that leaves
  one edge comes back through the opposite one. Moving 13 cells left and
  9 up from column 3 and row 2 of an 8 by 6 grid lands on column 6 and
  row 5, however many times the move crosses an edge.
- `cell` stays live: moving 22 cells right instead re-evaluates the column
  to 1, and the row keeps its value.
  See [NUC 246](nuc-0246.md) and the
  [root contract](../nucleoid.spec.md#reactive-floored-modulo).

## Hypotheticals

**Suppose blocks test restocking plans without committing them**

```nuc
class Item(name, stock, demand):
    this.name = name
    this.stock = stock
    this.demand = demand
$Item.short = $Item.stock < $Item.demand
shortages = Item.filter(item -> item.short).map(item -> item.name)
bolts = Item("bolts", 40, 50)
nuts = Item("nuts", 80, 30)
restock = suppose bolts.stock += 20: shortages
surge = suppose nuts.demand = 100: shortages
assert: restock, []
assert: surge, ["bolts", "nuts"]
assert: shortages, ["bolts"]
assert: bolts.stock, 40
nuts.stock = 20
shortages
# return: ["bolts","nuts"]
```

- Each `suppose` block applies one plan to the live model: the class-level
  rule re-derives `short` for every item, and `shortages` follows. The block
  keeps the resulting list as a snapshot and then rolls the plan back, so
  `bolts.stock` is still `40` afterwards.
- The snapshots do not follow later changes: after `nuts.stock = 20`,
  `shortages` lists both items while `restock` stays empty. See
  [NUC 65](nuc-0065.md) and the
  [root contract](../nucleoid.spec.md#hypotheticals).

## Value assignment

**Value assignments lock deposit rates while interest stays live**

```nuc
rate = 2
class Deposit(amount):
    this.amount = amount
    this.rate := rate
$Deposit.interest = $Deposit.amount * $Deposit.rate / 100
total = Deposit.reduce(lambda sum, deposit: sum + deposit.interest, 0)
early = Deposit(100)
rate = 3
late = Deposit(100)
opening := total
early.amount = 300
assert: early.interest, 6
assert: late.interest, 3
assert: total, 9
assert: opening, 5
Deposit.map(deposit -> deposit.rate)
# return: [2,3]
```

- Each deposit locks in the rate that holds when it opens. `this.rate := rate`
  runs once in the constructor and records no dependency on `rate`, so the
  later `rate = 3` reaches only `late`.
- `interest` and `total` stay live declarations, so raising `early.amount`
  updates both, while `opening := total` keeps the total from the moment it
  was taken. See [NUC 66](nuc-0066.md) and the
  [root contract](../nucleoid.spec.md#value-assignment).
- For a value that should be supplied only if still Null or Undefined,
  [NUC 144](nuc-0144.md) adds the statement `TARGET ??:= EXPR`. Its taken
  branch is the same one-shot action; a supplied value skips the RHS and
  leaves its declaration and history untouched. The entire check and action
  are isolated from enclosing rule dependencies.

## Solve statements

**Solve statements rebook a hall and a fee when demand grows**

```nuc
class Hall
Hall(seats=100, rent=300)
Hall(seats=250, rent=900)
demand = 160
event = {}
guests = demand - event.fee * 2
profit = guests * event.fee - event.hall.rent
viable = guests <= event.hall.seats and profit >= 2800
if !viable: solve event.hall in Hall, event.fee in [15, 30, 40]: viable
assert: [event.hall.seats, event.fee], [100, 40]
demand = 240
[event.hall.seats, event.fee, guests, profit]
# return: [250,30,180,4500]
```

- The rules say what a hall and a fee lead to: how many guests come, what the
  evening earns, and whether the plan is viable. Nothing computes them
  backwards. The solve statement finds a hall and a fee for which `viable`
  holds, trying every fee in the first hall before it moves to the next.
- For 160 people who would come for free, the first hall is too small at a
  fee of 15 and earns too little at 30, so the event settles on 40.
- The standing `if` runs the search again when the plan stops being viable.
  Once demand grows to 240 the first hall is too small at every fee, and in
  the second a fee of 15 earns too little, so the event moves there at 30.
- The event starts empty, so `viable` does not hold at first and the first
  search runs at once. See [NUC 249](nuc-0249.md) and the
  [root contract](../nucleoid.spec.md#solve-statements).

## Maximize and minimize statements

**Maximize and minimize statements place a beach stand against a rival**

```nuc
ours = 1
theirs = 40
share = ours < theirs ? ours + theirs : 100 - ours - theirs
if ours: minimize theirs in [12.5, 20.25, 31.5]: share
maximize ours in [27, 10, 24, 14]: share
assert: ours@previous, 1
[ours, theirs, share]
# return: [24,31.5,55.5]
```

- Two stands sell on a beach that is 50 meters long, and everyone walks to the
  nearer one, so the border between their customers lies halfway. `share` is
  our part of the beach in percent: everything up to the border, which is
  `ours + theirs` percent, when we stand to the left of the rival, and
  everything beyond it otherwise.
- The rival answers every place we take. The standing `if` says so: whenever
  `ours` changes, `theirs` moves to the spot that leaves us the smallest
  share. We start at 1, and the rival moves to 12.5, which leaves us 13.5
  percent.
- We choose first, and `maximize` looks one move ahead. It tries each of our
  spots in a hypothetical world, where the rival's rule runs too, and compares
  what the best reply leaves. At 27 the rival moves to 20.25 and leaves 52.75.
  At 10 it stays at 12.5 and leaves 22.5. At 24 it moves to 31.5 and leaves
  55.5. At 14 it moves to 20.25 and leaves 34.25. So 24 is the place for us.
- Against a rival that stays at 31.5, 27 would look best, with 58.5 percent.
- `ours@previous` is still 1, because the trials, and the replies in them,
  left nothing behind.
- Nothing writes down the reply to each place. A new spot or another rule for
  `share` changes the plan. See [NUC 252](nuc-0252.md) and the
  [root contract](../nucleoid.spec.md#maximize-and-minimize-statements).

## Backward chaining goal queries

**Backward chaining goal queries keep a departure checklist that empties itself**

```nuc
fuel = 20
doors = "open"
crew = 1
ready = fuel >= 60 and doors == "closed" and crew == 2
todo = (ready |> ways)[0]
sign = todo.length ? "waiting for " + todo.join(" and ") : "cleared"
assert: sign, "waiting for fuel>=60 and doors==\"closed\" and crew==2"
fuel = 80
crew = 2
assert: sign, "waiting for doors==\"closed\""
doors = "closed"
sign
# return: "cleared"
```

- A flight may leave with enough fuel, closed doors and a crew of two. `ready`
  says so once, as a rule.
- `ready |> ways` asks that rule what is missing. It has one way, so `todo` is
  the list of the open items, and `sign` writes them out.
- Both are declarations, so the sign follows the facts. The fuel and the crew
  leave the list, and then the doors. Once `ready` holds, the query gives
  `[[]]`: the way has nothing missing, and the sign says that the flight is
  cleared.
- No second list has to be kept in step with the rule. A new condition in
  `ready` appears on the sign by itself. See [NUC 282](nuc-0282.md) and the
  [root contract](../nucleoid.spec.md#backward-chaining-goal-queries).

## Theorem statements

**Theorem statements find the two meetings of a day that overlap**

```nuc
meetings = [[9, 10], [10, 12], [13, 14]]
theorem apart: all a in meetings: all b in meetings: a == b or a[1] <= b[0] or b[1] <= a[0]
meetings.push([11, 13])
try: theorem still_apart: all a in meetings: all b in meetings: a == b or a[1] <= b[0] or b[1] <= a[0]
catch: assert: error, "TypeError: theorem still_apart is false for a = [10.0,12.0], b = [11.0,13.0]"
meetings.length
# return: 4
```

- Each meeting is a start and an end hour. Two meetings are apart when one
  ends before the other starts, and the theorem states it for every pair, a
  meeting with itself excepted.
- The first three meetings are apart, so `apart` is proved. A meeting from
  11 to 13 overlaps the one from 10 to 12, and the refutation of
  `still_apart` names both: the binders of the two nested quantifiers, with
  the first pair, in the order of the list, that breaks the proposition.
- `apart` was decided when it ran and is not a law, so the push is allowed;
  stating the theorem again is what checks the new day. See
  [NUC 287](nuc-0287.md) and the
  [root contract](../nucleoid.spec.md#theorem-statements).

## Example statements

**Example statements find the time slot that ends before it starts**

```nuc
slots = [[9, 10], [10, 11], [13, 15]]
example: all s in slots: s[0] < s[1]
slots.push([12, 11])
try: example: all s in slots: s[0] < s[1]
catch: assert: error, "TypeError: example is false for s = [12.0,11.0]"
slots.length
# return: 4
```

- Each slot is a start and an end hour, and a slot starts before it ends.
  The first example states that for every slot of the day, and it is proved.
- A slot from 12 to 11 is pushed by mistake. Stating the example again
  refutes it and names the slot, `s = [12.0,11.0]`: an example needs no name
  of its own, because its refutation shows the member that breaks it.
- The first example was decided when it ran and is not a law, so the push is
  allowed. See [NUC 290](nuc-0290.md) and the
  [root contract](../nucleoid.spec.md#example-statements).

## Simultaneous updates

**Simultaneous updates carry an epidemic from one day to the next**

```nuc
healthy = 90
sick = 8
immune = 2
caught = sick * 2
healed = sick / 2
diary = []
if sick: diary.push([healthy, sick, immune])
def day():
    together:
        healthy -= caught
        sick += caught - healed
        immune += healed
day()
day()
diary
# return: [[90,8,2],[74,20,6],[34,50,16]]
```

- The two laws say what a day brings: every sick person infects two others, and
  half of the sick recover. They follow `sick`, so `caught` and `healed` always
  describe the coming day.
- `day` moves people between the three groups in one event. The suite reads the
  evening before: 16 people fall ill, 4 recover, and all three numbers change
  from that state. Assigned one after the other with `:=`, `sick` would become
  20 before the last assignment, `healed` would follow it to 10, and the first
  day would end with 74, 20 and 12, six people too many.
- The standing `if` keeps the diary. It depends on all three numbers, but an
  event wakes it once, so the diary has one entry for each day, and every entry
  adds up to 100 people. A law such as
  `if healthy + sick + immune != 100: throw "people lost"` would hold through
  every day too.
- See [NUC 256](nuc-0256.md) and the
  [root contract](../nucleoid.spec.md#simultaneous-updates).

## List and population sums

**Sums keep room and building power loads live**

```nuc
class Room(name, capacity):
    this.name = name
    this.capacity = capacity
class Device(room, watts, on):
    this.room = room
    this.watts = watts
    this.on = on
$Room.load = Device.filter(device -> device.room == $Room and device.on).sum(device -> device.watts)
$Room.tripped = $Room.load > $Room.capacity
building = Room.sum(room -> room.load)
kitchen = Room("kitchen", 3000)
office = Room("office", 1000)
kettle = Device(kitchen, 2000, true)
oven = Device(kitchen, 1500, false)
Device(office, 400, true)
assert(kitchen.load, 2000)
assert(building, 2400)
oven.on = true
assert(kitchen.tripped, true)
assert(building, 3900)
kettle.on = false
garage = Room("garage", 2000)
Device(garage, 700, true)
[kitchen.load, kitchen.tripped, building]
# return: [1500,false,2600]
```

- The class-level rule states each room's load once: it filters the devices
  that are in the room and switched on, and sums their watts. `building` sums
  the load of every room, so it follows a device switching on or off and a
  room being added.
- `$Room.tripped` compares each room's load with its capacity. Switching the
  oven on trips the kitchen; switching the kettle off brings it back to
  `1500` watts. The accepted spelling
  `Device.filter(...).reduce((sum, device) -> sum + device.watts, 0)` keeps
  working and gives the same results.
- See [NUC 68](nuc-0068.md) and the
  [root contract](../nucleoid.spec.md#list-and-population-sums).

## List and population extremes

**Extremes keep room temperature ranges live**

```nuc
class Room(name, limit):
    this.name = name
    this.limit = limit
class Sensor(room, temp, on):
    this.room = room
    this.temp = temp
    this.on = on
$Room.high = Sensor.filter(sensor -> sensor.room == $Room and sensor.on).max(sensor -> sensor.temp)
$Room.low = Sensor.filter(sensor -> sensor.room == $Room and sensor.on).min(sensor -> sensor.temp)
$Room.uneven = $Room.high - $Room.low > $Room.limit
hottest = Room.max(room -> room.high)
lab = Room("lab", 4)
den = Room("den", 3)
Sensor(lab, 22, true)
door = Sensor(lab, 19, true)
vent = Sensor(den, 20, false)
assert(den.high, Number.NEGATIVE_INFINITY)
assert(lab.uneven, false)
assert(hottest, 22)
door.temp = 16
assert(lab.uneven, true)
vent.on = true
Sensor(den, 27, true)
assert(den.uneven, true)
assert(hottest, 27)
[lab.low, den.high, hottest]
# return: [16,27,27]
```

- The class-level rules state each room's highest and lowest reading once:
  they filter the sensors that are in the room and switched on, then take
  the `max` and `min` of their temperatures. `uneven` compares the spread
  with the room's limit, and `hottest` takes the highest reading over every
  room.
- Until the vent is switched on, the den has no active sensor, so its `high`
  is `-Infinity`, the value of `Math.max()`. Cooling the door sensor to `16`
  makes the lab uneven; switching the vent on and adding a `27` reading does
  the same for the den and raises `hottest`. The accepted spelling
  `Sensor.filter(...).reduce((high, sensor) -> Math.max(high, sensor.temp), -1 / 0)`
  keeps working and gives the same results.
- See [NUC 69](nuc-0069.md) and the
  [root contract](../nucleoid.spec.md#list-and-population-extremes).

## List and population distinct values

**Distinct values keep the categories stocked in each warehouse live**

```nuc
class Warehouse(name, minimum):
    this.name = name
    this.minimum = minimum
class Item(warehouse, category, qty):
    this.warehouse = warehouse
    this.category = category
    this.qty = qty
$Warehouse.categories = Item.filter(item -> item.warehouse == $Warehouse and item.qty > 0).distinct(item -> item.category)
$Warehouse.narrow = $Warehouse.categories.length < $Warehouse.minimum
stocked = Item.filter(item -> item.qty > 0).distinct(item -> item.category)
north = Warehouse("north", 2)
south = Warehouse("south", 1)
pens = Item(north, "office", 40)
Item(north, "office", 15)
Item(south, "garden", 8)
assert(north.categories, ["office"])
assert(north.narrow, true)
assert(stocked, ["office", "garden"])
Item(north, "garden", 5)
pens.qty = 0
assert(north.categories, ["office", "garden"])
assert(north.narrow, false)
spades = Item(south, "tools", 0)
spades.qty = 3
[north.categories, south.categories, stocked]
# return: [["office","garden"],["garden","tools"],["office","garden","tools"]]
```

- The class-level rule states each warehouse's categories once: it filters
  the items that are in the warehouse and in stock, and lists their
  categories without repeats, in the order of the first item of each.
  `narrow` compares the count with the warehouse's minimum, and `stocked`
  lists the categories in stock anywhere.
- Emptying the pens keeps `office`, because the second office item is still
  in stock, and a garden item makes the north warehouse varied enough;
  restocking the spades adds `tools` to the south warehouse and to
  `stocked`. The accepted spelling
  `Item.filter(...).reduce((kinds, item) -> kinds.includes(item.category) ? kinds : kinds.concat([item.category]), [])`
  keeps working and gives the same results.
- See [NUC 71](nuc-0071.md) and the
  [root contract](../nucleoid.spec.md#list-and-population-distinct-values).

## Object entry loops

**Entry loops stock warehouses from delivery manifests**

```nuc
class Product(site, name, qty):
    this.site = site
    this.name = name
    this.qty = qty
$Product.low = $Product.qty < 10
class Warehouse(site):
    this.site = site
    this.units = 0
    def receive(manifest):
        for name, qty of manifest:
            Product(this.site, name, qty)
            this.units += qty
        return this.units
north = Warehouse("north")
south = Warehouse("south")
assert([north.receive({bolts: 40, nuts: 25, gears: 8}), south.receive({belts: 3, bolts: 12}), south.receive({nuts: 5, gears: 8, springs: 30})], [73, 15, 58])
Product.filter(product -> product.low).map(product -> product.site + ":" + product.name)
# return: ["north:gears","south:belts","south:nuts","south:gears"]
```

- `receive` turns a delivery manifest into products for the warehouse that
  received it and adds each quantity to the warehouse's total, in the order
  the manifest lists its entries. The loop body reads `this` and the entry's
  name and quantity, as a single-name loop body reads its item.
- The three deliveries list different products, and the one method reads
  each without naming them. The class-level rule marks every product under
  ten units as low, so the result lists the low products in the order they
  arrived: the north gears, then the south belts, nuts and gears. Each
  manifest is snapshotted when its loop starts, and the loop runs once; it is
  not a standing rule.
- See [NUC 72](nuc-0072.md) and the
  [root contract](../nucleoid.spec.md#object-entry-loops-with-ordered-rollback).

## While loops

**While loops run packing shifts until every order is done**

```nuc
class Order(qty):
    this.qty = qty
    this.packed = 0
$Order.done = $Order.packed >= $Order.qty
Order(3)
Order(5)
Order(2)
open = Order.filter(o => not o.done).length
shifts = 0
while open > 0:
    for order of Order:
        if not order.done:
            order.packed = order.packed + 2
    shifts = shifts + 1
assert(shifts, 3)
assert(open, 0)
assert(Order.map(o => o.packed), [4, 6, 2])
shifts
# return: 3
```

- The class-level rule keeps `done` true to each order's packed count, and
  `open` counts the orders that are not done. Each shift packs two units for
  every open order, and the loop tests `open` again after every shift, so it
  stops as soon as the last order is done.
- The nested `for` and `if` are part of the one-shot loop body, not standing
  rules. In accepted syntax the shifts need a `for` loop over placeholder
  instances, and their number must be known in advance.
- See [NUC 63](nuc-0063.md) and the
  [root contract](../nucleoid.spec.md#while-loops).

## Destructuring

**Destructuring keeps a rover heading model live**

```nuc
class Rover(name, position, heading):
    this.name = name
    this.position = position
    this.heading = heading
rover = Rover("scout", {x: 2, y: 3}, [1, 0])
{x, y} = rover.position
dx, dy = rover.heading
ahead = {x: x + dx, y: y + dy}
assert: ahead, {x: 3, y: 3}
rover.heading = [0, -1]
assert: ahead, {x: 2, y: 2}
rover.position = {x: 5, y: 5}
assert: [x, y, dx, dy], [5, 5, 0, -1]
ahead
# return: {"x":5,"y":4}
```

- `{x, y} = rover.position` and `dx, dy = rover.heading` declare one live
  name per field and per position, exactly as `x = rover.position.x` and
  `dx = rover.heading[0]` would.
- Turning the rover or moving it updates `x`, `y`, `dx`, `dy` and `ahead`
  together. See [NUC 67](nuc-0067.md) and the
  [root contract](../nucleoid.spec.md#destructuring-declarations).

## Predicate counts

**Predicate counts keep the unfinished tasks of each team live**

```nuc
class Team(name): this.name = name
class Task(team, done):
    this.team = team
    this.done = done
$Team.pending = Task.count(task -> task.team == $Team and not task.done)
north = Team("north")
south = Team("south")
first = Task(north, false)
second = Task(north, true)
Task(south, false)
assert: north.pending, 1
assert: south.pending, 1
second.done = false
assert: north.pending, 2
first.team = south
assert: north.pending, 1
assert: south.pending, 2
```

- The one class-level rule counts each team's unfinished tasks. Completing
  or transferring a task updates every affected team's count.
- `count(predicate)` keeps the invocation, dependency and missing-value
  behavior of `filter(predicate).length` without allocating its result list.
  It does not replace instance methods named `count`.
- See [NUC 73](nuc-0073.md) and the
  [root contract](../nucleoid.spec.md#list-and-population-predicate-counts).

## Final rest parameters

**Variadic totals keep ordinary argument dependencies live**

```nuc
def total(head = 0, ...tail) => head + tail.sum()
reading = 2
amount = total(1, reading, 3)
assert(amount, 6)
assert(total(), 0)
reading = 5
assert(amount, 9)
assert(total(4), 4)
amount
# return: 9
```

- Each invocation starts a fresh tail list and keeps ordinary fixed defaults
  and argument dependencies. Changing the supplied reading re-evaluates the
  standing call; it does not mutate a retained parameter frame.
- Only the final parenthesized formal may use `...`; rest defaults and
  call-site spread are not supported. See [NUC 74](nuc-0074.md) and the
  [root contract](../nucleoid.spec.md#final-rest-parameters).

## List and population modes

**Modes keep the most common defect of each production line live**

```nuc
class Line(name): this.name = name
class Defect(line, kind):
    this.line = line
    this.kind = kind
$Line.common = Defect.filter(defect -> defect.line == $Line).mode(defect -> defect.kind)
worst = Defect.mode(defect -> defect.kind)
press = Line("press")
paint = Line("paint")
Defect(press, "dent")
crack = Defect(press, "crack")
Defect(press, "crack")
Defect(paint, "drip")
assert: [press.common, paint.common, worst], ["crack", "drip", "crack"]
crack.kind = "dent"
assert: [press.common, worst], ["dent", "dent"]
crack.line = paint
assert: [press.common, paint.common], ["dent", "dent"]
Defect(paint, "drip")
assert: [paint.common, worst], ["drip", "dent"]
worst
# return: "dent"
```

- One class-level rule keeps each line's most common defect, and `worst`
  keeps the most common defect of every line. Reclassifying or moving a
  defect updates every affected line.
- On a tie the defect created first wins: once the reclassified dent moves to
  the paint line, that line has one dent and one drip, and the dent, created
  earlier, is its mode until a second drip arrives.
- See [NUC 75](nuc-0075.md) and the
  [root contract](../nucleoid.spec.md#list-and-population-modes).

## Noun list queries

**Noun queries keep the fill color and width of every shape live**

```nuc
class Shape(cells): this.cells = cells
$Shape.fill_color = mode of $Shape.cells.map(cell -> cell.color)
$Shape.width = max of $Shape.cells.map(cell -> cell.x) - min of $Shape.cells.map(cell -> cell.x) + 1
square = Shape([{x: 1, color: 3}, {x: 2, color: 3}, {x: 2, color: 5}])
line = Shape([{x: 4, color: 7}])
widest = max of Shape.map(shape -> shape.width)
assert: [square.fill_color, square.width, line.fill_color, line.width], [3, 2, 7, 1]
assert: widest, 2
square.cells.push({x: 5, color: 5})
square.cells.push({x: 5, color: 5})
assert: [square.fill_color, square.width, widest], [5, 5, 5]
widest
# return: 5
```

- Each shape's fill color is the most common color of its cells, and its
  width spans its smallest and largest column. Both are class-level rules,
  so every shape keeps its own, and `widest` follows every shape's width.
- `NOUN of OPERAND` takes a unary operand, so the width rule subtracts two
  queries and adds `1`. See [NUC 75](nuc-0075.md) and the
  [root contract](../nucleoid.spec.md#noun-list-queries-with-of).

## List and population extreme items

**Extreme items keep the nearest free charger of every robot live**

```nuc
class Charger(name, x, free):
    this.name = name
    this.x = x
    this.free = free
class Robot(name, x, battery):
    this.name = name
    this.x = x
    this.battery = battery
$Robot.dock = Charger.filter(charger -> charger.free).minBy(charger -> Math.abs(charger.x - $Robot.x))
neediest = Robot.minBy(robot -> robot.battery)
north = Charger("north", 0, true)
south = Charger("south", 10, true)
rex = Robot("rex", 2, 80)
ivy = Robot("ivy", 9, 35)
assert: [rex.dock, ivy.dock, neediest], [north, south, ivy]
north.free = false
ivy.battery = 90
assert: [rex.dock, neediest], [south, rex]
Charger("mid", 4, true)
rex.x = 6
assert: [rex.dock.name, ivy.dock.name], ["mid", "south"]
neediest.dock.name
# return: "mid"
```

- A class-level rule keeps each robot's dock, the free charger nearest to it.
  `$Robot` inside the selector is the robot the rule is evaluated for, so
  every robot measures its own distances, and `neediest` keeps the robot with
  the lowest battery.
- Taking `north` out of service moves `rex` to `south`. A new charger at `4`
  becomes the dock of `rex` and stays so when `rex` moves to `6`, while `ivy`
  keeps `south`, and `neediest.dock` follows both rules.
- See [NUC 77](nuc-0077.md) and the
  [root contract](../nucleoid.spec.md#list-and-population-extreme-items).

## Extends clauses

**Extends clauses keep a fleet's inherited insurance rule live**

```nuc
threshold = 1000
class Asset(name, worth):
    this.name = name
    this.worth = worth
$Asset.insured = $Asset.worth > threshold
class Vehicle(name, worth, wheels) extends Asset:
    this.name = name
    this.worth = worth
    this.wheels = wheels
class Drone extends Asset
van = Vehicle("van", 30000, 4)
probe = Drone("probe", 800)
assert([van.insured, probe.insured], [true, false])
threshold = 500
assert(probe.insured, true)
van.worth = 400
assert(van.insured, false)
[Asset.length, Vehicle.length, Drone.length]
# return: [0,1,1]
```

- `Vehicle` names its parent with `extends` and declares its own
  constructor, while the bodyless `class Drone extends Asset` uses the
  constructor of `Asset`. The class-level rule `$Asset.insured` applies to
  both, so lowering `threshold` insures the drone and a lower worth uninsures
  the van.
- The populations stay separate: `Asset` has no instances of its own. See
  [NUC 78](nuc-0078.md) and the
  [root contract](../nucleoid.spec.md#extends-clauses-for-subclasses).

## Property selector arguments

**Selector arguments keep the stock levels of every bin live**

```nuc
class Bin(zone, sku, qty):
    this.zone = zone
    this.sku = sku
    this.qty = qty
$Bin.low = $Bin.qty < 5
stocked = Bin.sum(.qty)
short = Bin.filter(.low).map(.sku)
fullest = Bin.maxBy(.qty)
zones = Bin.distinct(.zone)
north = Bin("north", "bolt", 40)
south = Bin("south", "nut", 3)
Bin("north", "gear", 12)
assert: [stocked, short, fullest, zones], [55, ["nut"], north, ["north", "south"]]
north.qty = 2
south.qty = 30
assert: [stocked, short, fullest.sku], [44, ["bolt"], "nut"]
fullest.zone
# return: "south"
```

- `.qty`, `.low`, `.sku` and `.zone` stand for the functions that read those
  properties from each bin, so `Bin.sum(.qty)` totals the stock and
  `Bin.filter(.low).map(.sku)` lists the parts that run short. `.low` reads
  the class-level rule `$Bin.low`, so it follows every quantity change.
- Changing two quantities re-evaluates every declaration that reads them:
  the bolt bin runs short, and the nut bin is no longer short and becomes
  the fullest. See
  [NUC 79](nuc-0079.md) and the
  [root contract](../nucleoid.spec.md#property-selector-arguments).

## Subscript selector arguments

**Subscript selectors keep the first free slot of every room live**

```nuc
class Room(name, slots):
    this.name = name
    this.slots = slots
$Room.next = $Room.slots.findIndex(.[1])
oak = Room("oak", [["09:00", false], ["10:00", true], ["11:00", true]])
elm = Room("elm", [["09:00", false], ["10:00", false]])
assert: [oak.next, elm.next], [1, -1]
oak.slots.shift()
elm.slots.push(["11:00", true])
assert: [oak.next, elm.next], [0, 2]
elm.slots[elm.next][0]
# return: "11:00"
```

- `.[1]` stands for the function that reads the second item of each slot,
  its free flag, so `$Room.slots.findIndex(.[1])` keeps the index of the
  first free slot of every room in a class-level rule.
- The rule follows every change to the slots: dropping the oak room's first
  slot moves its first free slot from `1` to `0`, and a free slot added to
  the elm room gives it one at `2`. See [NUC 286](nuc-0286.md) and the
  [root contract](../nucleoid.spec.md#subscript-selector-arguments).

## List and population averages

**Averages keep the rating of every product live as reviews arrive**

```nuc
class Product(name): this.name = name
class Review(product, stars):
    this.product = product
    this.stars = stars
$Product.rating = Review.filter(review -> review.product == $Product).average(review -> review.stars)
$Product.featured = $Product.rating >= 4
lamp = Product("lamp")
desk = Product("desk")
Review(lamp, 5)
Review(lamp, 4)
late = Review(desk, 2)
store = Review.average(review -> review.stars)
assert: [lamp.rating, lamp.featured, desk.rating, desk.featured, store], [4.5, true, 2, false, 3.6666666666666665]
late.stars = 5
Review(desk, 4)
assert: [desk.rating, desk.featured, store], [4.5, true, 4.5]
chair = Product("chair")
assert: [Number.isNaN(chair.rating), chair.featured], [true, false]
[lamp.featured, desk.featured, chair.featured]
# return: [true,true,false]
```

- `$Product.rating` is the mean of the stars of each product's reviews, and
  `$Product.featured` follows it. Raising the late review to five stars and
  adding a four-star review lift the desk to `4.5`, so it becomes featured,
  and `store`, the mean of every review, follows both changes.
- The chair has no reviews, so its rating is NaN, the mean of nothing, and
  it is not featured, because NaN compares false. See
  [NUC 80](nuc-0080.md) and the
  [root contract](../nucleoid.spec.md#list-and-population-averages).

## Object spread entries

**Spread entries keep shipping labels in step with their customers**

```nuc
class Customer(name, city):
    this.name = name
    this.city = city
class Order(customer, item, qty):
    this.customer = customer
    this.item = item
    this.qty = qty
$Order.label = {...$Order.customer, item: $Order.item, qty: $Order.qty}
ada = Customer("ada", "Paris")
lamp = Order(ada, "lamp", 1)
desk = Order(ada, "desk", 2)
assert: lamp.label, {id: "ada", name: "ada", city: "Paris", item: "lamp", qty: 1}
ada.city = "Lyon"
ada.zip = "69001"
desk.qty = 3
assert: desk.label, {id: "ada", name: "ada", city: "Lyon", zip: "69001", item: "desk", qty: 3}
[lamp.label.city, lamp.label.zip, desk.label.qty]
# return: ["Lyon","69001",3]
```

- `$Order.label` copies every entry of the order's customer, its `id`
  first, and adds the order's item and quantity. Each order gets its own
  label from the same rule.
- The labels follow their sources: Ada's move to Lyon, her new `zip` entry
  and the desk's new quantity re-evaluate them without naming any of the
  customer's fields. See [NUC 81](nuc-0081.md) and the
  [root contract](../nucleoid.spec.md#object-spread-entries).

## Depth-limited reasoning selections

**Depth keeps the direct effects of a part's cost in view**

```nuc
class Part(cost):
    this.cost = cost
bolt = Part(2)
gear = Part(5)
motor = bolt.cost * 4 + gear.cost
robot = motor * 2 + 10
kit = bolt.cost * 10
direct = bolt.cost |> affects |> depth(1)
assert: direct.map(step -> step.node), ["motor", "kit"]
assert: (affects bolt.cost).length, 3
bolt.cost = 3
[direct.length, direct[0].holds, direct[1].holds]
# return: [2,17,30]
```

- `bolt.cost |> affects |> depth(1)` selects what reads the bolt's cost
  directly, the motor and the kit, and leaves out the robot, which reads it
  only through the motor; `affects bolt.cost` selects all three.
- The selection follows the model: a new cost updates both steps it keeps,
  and a new direct reader of the cost would join it. See
  [NUC 82](nuc-0082.md) and the
  [root contract](../nucleoid.spec.md#depth-limited-reasoning-selections).

## Hypothetical differences

**Diff shows which orders a delayed shipment would make late**

```nuc
class Order(item, days):
    this.item = item
    this.days = days
$Order.late = $Order.days > 3
overdue = Order.filter(order -> order.late).map(order -> order.item)
desk = Order("desk", 2)
lamp = Order("lamp", 5)
def changes() => (model |> diff).map(step -> step.node)
delay = suppose desk.days = 6: changes()
rush = suppose lamp.days = 1: changes()
assert: delay, ["overdue", "desk.days", "desk.late"]
assert: rush, ["overdue", "lamp.days", "lamp.late"]
lamp.days = 2
suppose lamp.days = 3: changes()
# return: ["lamp.days"]
```

- `changes()` evaluates `model |> diff` inside each `suppose` block that
  calls it, so one function reports what each plan would change: a six-day
  delay makes the desk late and adds it to `overdue`, and rushing the lamp
  takes the lamp off it.
- The answer follows the model: once the lamp ships in two days, a third day
  would change only its `days`, because it stays on time. See
  [NUC 83](nuc-0083.md) and the
  [root contract](../nucleoid.spec.md#hypothetical-differences).

## List and population medians

**Medians keep the typical rent of every district live as listings change**

```nuc
class District(name): this.name = name
class Flat(district, rent):
    this.district = district
    this.rent = rent
$District.typical = Flat.filter(flat -> flat.district == $District).median(flat -> flat.rent)
$District.affordable = $District.typical < 1500
north = District("north")
south = District("south")
Flat(north, 1200)
Flat(north, 1400)
penthouse = Flat(north, 4000)
Flat(south, 1600)
Flat(south, 1700)
assert: [north.typical, north.affordable, south.typical, south.affordable], [1400, true, 1650, false]
penthouse.district = south
Flat(north, 950)
assert: [north.typical, south.typical, south.affordable], [1200, 1700, false]
[north.affordable, south.affordable]
# return: [true,false]
```

- `$District.typical` is the median rent of each district's flats, and
  `$District.affordable` follows it. The penthouse leaves the north
  affordable: however high its rent, the north's median is the middle flat's
  1,400, while the mean of the three northern rents is 2,200.
- Moving the penthouse to the south and adding a cheaper northern flat
  re-evaluates both districts: the north's median falls to 1,200 and the
  south's rises to 1,700. See [NUC 84](nuc-0084.md) and the
  [root contract](../nucleoid.spec.md#list-and-population-medians).

## Equals method aliases

**Equals names keep a warehouse's arrived shipments and late orders live**

```nuc
class Shipment
$Shipment.arrived = $Shipment.scanned.equals($Shipment.expected)
s1 = Shipment(expected=[3, 4], scanned=[3, 4])
s2 = Shipment(expected=[5], scanned=[])
late = Shipment.filter(s -> !s.arrived).map(s -> s.expected)
assert: [s1.arrived, s2.arrived, late], [true, false, [[5]]]
s2.scanned = [5]
[s2.arrived, late]
# return: [true,[]]
```

- `$Shipment.arrived` compares each shipment's scanned items with the ones
  it expects, item by item, and `late` lists what the shipments that have
  not arrived still expect.
- The class-level rule and `late` are declarations, so scanning the missing
  item re-evaluates both: the second shipment arrives and `late` empties.
  See [NUC 261](nuc-0261.md) and the
  [root contract](../nucleoid.spec.md#equals-method-aliases).

## Lua-style inequality

**Lua inequality keeps a help desk's open tickets live**

```nuc
class Ticket
$Ticket.open = $Ticket.state ~= "closed"
t1 = Ticket(state="new")
t2 = Ticket(state="closed")
board = Ticket.filter(t => t.open).map(t => t.state)
assert: [t1.open, t2.open, board], [t1.state != "closed", t2.state != "closed", ["new"]]
t2.state = "reopened"
t1.state = "closed"
[t1.open, t2.open, board]
# return: [false,true,["reopened"]]
```

- `$Ticket.open` is Lua's `~=`, the accepted `!=`, over each ticket's
  state, and `board` lists the states of the open tickets.
- The class-level rule and `board` are declarations, so reopening the
  second ticket and closing the first re-evaluate both: the board now holds
  only the reopened ticket. See [NUC 278](nuc-0278.md) and the
  [root contract](../nucleoid.spec.md#lua-style-inequality).

## Kotlin coercion method aliases

**Coercion names keep every drone's reserve charge within live limits**

```nuc
class Drone
minimum = 20
$Drone.reserve = $Drone.charge.coerceIn(minimum, 100)
$Drone.spare = ($Drone.charge - minimum).coerceAtLeast(0)
scout = Drone(charge=12)
carrier = Drone(charge=140)
assert: [scout.reserve, scout.spare, carrier.reserve, carrier.spare], [20, 0, 100, 120]
minimum = 30
scout.charge = 45
[scout.reserve, scout.spare, carrier.spare]
# return: [45,15,110]
```

- `$Drone.reserve` keeps each drone's charge between the minimum and 100,
  and `$Drone.spare` keeps what it holds above the minimum, never less
  than zero.
- The class-level rules are declarations, so raising the minimum and
  charging the scout coerce both drones again: the carrier's spare charge
  falls to 110 and the scout's reserve rises to 45. See
  [NUC 266](nuc-0266.md) and the
  [root contract](../nucleoid.spec.md#kotlin-coercion-method-aliases).

## Bare rethrow in catch clauses

**A bare throw reports the first failure when a backup cannot serve a key**

```nuc
def primary(key):
    throw "primary offline"
def backup(key):
    if key == "spare":
        return "from backup"
    throw "backup has no " + key
def load(key):
    try:
        return primary(key)
    catch first:
        try:
            return backup(key)
        catch:
            pass
        throw
assert(load("spare"), "from backup")
try:
    load("main")
catch problem:
    failure = problem
assert(failure, "primary offline")
[load("spare"), failure]
# return: ["from backup","primary offline"]
```

- `load` tries the backup in the clause that caught the primary's
  failure. When the backup fails too, its nested clause has finished, so
  the bare `throw` re-raises the error of the innermost clause still
  running: the primary's `"primary offline"`, not the backup's.
- The error leaves unchanged, with its kind, message, thrown value and
  error trace. See [NUC 270](nuc-0270.md) and the
  [root contract](../nucleoid.spec.md#bare-rethrow-in-catch-clauses).

## Object keys, values, and entries

**Object.values keeps each person's circle of friends live**

```nuc
class Person
$Person.circle = Object.values($Person.friends)
a = Person(friends={school: null})
b = Person()
assert: [a.circle, b.circle], [[null], null]
a.friends.work = b
b.friends = {work: a}
assert: [a.circle, b.circle], [[null, b], [a]]
$Person.circle = null
[a.circle, Object.keys(a.friends)]
# return: [null,["school","work"]]
```

- `friends` names where each friend comes from, and nobody knows those names
  in advance: `$Person.circle` lists the friends themselves for every person,
  whatever the names are. A friend who is not known yet is listed as `null`.
- `b` has no `friends` at first, so that circle waits as `null`. The rule is
  evaluated again when `a` gains a friend from work and when `b` gets an object
  of its own. Every listed friend is the person, not a copy.
- `$Person.circle = null` ends the rule, and `Object.keys(a.friends)` lists
  once where the friends of `a` come from. See [NUC 268](nuc-0268.md) and the
  [root contract](../nucleoid.spec.md#object-keys-values-and-entries).

## If-then-else statements and expressions

**If-then-else rules diagnose why an engine does not start**

```nuc
turns = false
lights = "dim"
fuel = 30
if turns then
    fault = if fuel == 0 then "empty tank" else "ignition"
elif lights == "dim" then
    fault = "flat battery"
else
    fault = "starter motor"
bring = ["gloves", if fault == "flat battery" then "charger" else "toolbox"]
assert: [fault, bring], ["flat battery", ["gloves", "charger"]]
lights = "bright"
assert: [fault, bring], ["starter motor", ["gloves", "toolbox"]]
turns = true
assert: fault, "ignition"
fuel = 0
fault
# return: "empty tank"
```

- The rule is a mechanic's list of causes. An engine that turns lacks fuel or
  a spark. One that does not turn has a flat battery when its lights are dim,
  and otherwise a broken starter motor.
- Every new observation runs the rule again, and `bring` follows the fault.
  Its second item is an if-then-else expression, which needs its `else`. See
  [NUC 274](nuc-0274.md) and the
  [root contract](../nucleoid.spec.md#if-then-else-statements-and-expressions).

## Reactive fixed-decimal number text

**Fixed-decimal texts show a temperature on both scales**

```nuc
celsius = 36.6
label = `${celsius.toFixed(1)} °C = ${(celsius * 9 / 5 + 32).toFixed(1)} °F`
assert: label, "36.6 °C = 97.9 °F"
celsius = 40
label
# return: "40.0 °C = 104.0 °F"
```

- `36.6` degrees Celsius convert to `97.88000000000001` degrees Fahrenheit,
  and `40` to `104`. `toFixed(1)` writes both with one decimal, `97.9` and
  `104.0`.
- `label` follows `celsius`, so a new reading writes both temperatures again.
  The rounding is for the reader only: `celsius` and the conversion keep the
  unrounded numbers. See [NUC 285](nuc-0285.md) and the
  [root contract](../nucleoid.spec.md#reactive-fixed-decimal-number-text).

## Event rules

**Event rules reorder products and write a letter when the debt grows**

```nuc
class Product
debt = 60
log = []
when $Product.stock < 10: $Product.stock += 5; debt += 30; log.push($Product.id)
when debt > 50: log.push("letter")
oil = Product(stock=12)
tea = Product(stock=2)
debt -= 50
for product in Product: product.stock -= 5
[log, oil.stock]
# return: [["letter","tea","oil","letter"],12]
```

- A shop orders five more of a product, on credit, each time its stock falls
  below 10. Its supplier writes a letter each time the debt passes 50.
- The debt is 60 when the second rule is stated, so a letter is written at once.
- `oil` is in stock when it is created. `tea` is short, so it is ordered, and
  the debt rises to 90. That brings no second letter, because the debt has been
  above 50 all along.
- The shop pays 50, which starts nothing. Then it sells five of each product.
  `oil` falls to 7 and is ordered, and the debt passes 50 again, which brings
  the second letter. `tea` has been short all along, even after its order, so it
  is not ordered again.
- With `if` in the place of `when`, the log would end up with ten entries,
  because each rule would apply again whenever the other one had changed the log
  or the debt. See [NUC 289](nuc-0289.md) and the
  [root contract](../nucleoid.spec.md#event-rules).

## List and population clusters

**Clusters gather the words that compounds join**

```nuc
words = "tea rain sun pot teapot flower rainbow".split(" ")
families = words.clusters((a, b) -> b.includes(a))
assert: families[0], ["tea", "pot", "teapot"]
words.push("flowerpot") families
# return: [["tea","pot","teapot","flower","flowerpot"],["rain","rainbow"],["sun"]]
```

- A word is linked to every word that contains it. `tea` and `pot` have nothing
  in common, but `teapot` contains both, so the three form one family.
- The new word `flowerpot` contains `flower` and `pot`, so it brings `flower`
  into that family. `rain` and `rainbow` keep one of their own, and `sun` stays
  alone.
- The families come in the order of their first words, and the words of a
  family in the order of the list. See [NUC 291](nuc-0291.md) and the
  [root contract](../nucleoid.spec.md#list-and-population-clusters).

## Growing lists and texts

**Growing lists keep a conversation and the messages that the next answer needs**

```nuc
class Chat
$Chat.turns = $Chat.log.length
$Chat.context = $Chat.log[-2:]
chat = Chat(log=["hello"])
chat.log.push("hi, how can I help?")
chat.log.push("my order is late")
chat.log.push("which order is it?")
[chat.turns, chat.context, chat.log@1]
# return: [4,["my order is late","which order is it?"],["hello","hi, how can I help?"]]
```

- An assistant keeps the whole conversation. Its next answer needs only the last
  two messages, which `context` holds, and `turns` counts the messages.
- Both rules read only the size and the end of the log. So they cost the same in
  a conversation of thousands of messages as in this one.
- Every version stays readable. `chat.log@1` is the conversation when the
  assistant had answered for the first time. See [NUC 292](nuc-0292.md) and the
  [root contract](../nucleoid.spec.md#growing-lists-and-texts).

## Generator arguments

**A plan lists its open tasks and adds up the long ones**

```nuc
class Task(name, days, done):
    this.name = name
    this.days = days
    this.done = done
Task("dig", 4, true)
paint = Task("paint", 2, false)
Task("roof", 7, false)
comma = ", "
open = comma.join(
    task.name
    for task in Task
    if not task.done
)
long = sum(
    task.days
    for task in Task
    if not task.done
    if task.days > 2
)
assert([open, long], ["paint, roof", 7])
paint.days = 3
assert(long, 10)
paint.done = true
[open, long]
# return: ["roof",7]
```

- A long call may give the element, the `for` and each `if` a line of its own,
  as Python formatters lay it out. Both conditions of `long` must hold.
- `comma` names the separator. A text in quotes works as well:
  `", ".join(task.name for task in Task)`.
- `paint` is open and takes 2 days, so it is on the list but not in the sum.
  With 3 days it counts as long, and once it is done it leaves both.
- `dig` is done from the start and never appears. See [NUC 294](nuc-0294.md)
  and the [root contract](../nucleoid.spec.md#generator-arguments).

## Initializing constructor parameters

**Initializing parameters keep a fleet's service schedule live**

```nuc
class Truck(this.plate, this.km, this.limit = 30000)
$Truck.due = $Truck.km >= $Truck.limit
$Truck.left = $Truck.limit - $Truck.km
north = Truck("NO-1", 29500)
south = Truck("SO-2", 12000, 15000)
due = Truck.filter(truck -> truck.due).map(truck -> truck.plate)
assert([north.left, south.left, due], [500, 3000, []])
north.km = 30100
south.limit = 12000
assert(due, ["NO-1", "SO-2"])
due
# return: ["NO-1","SO-2"]
```

- The header of `Truck` both declares and stores each truck's plate,
  mileage and service limit, so the class-level rules `$Truck.due` and
  `$Truck.left` read them from the first truck on, and `south` keeps its own
  limit instead of the default.
- Driving `north` past its limit and lowering the limit of `south` put both
  trucks on the `due` list. See [NUC 87](nuc-0087.md) and the
  [root contract](../nucleoid.spec.md#initializing-constructor-parameters).

## Derivation path selections

**Paths show which steps a late supplier pushes back**

```nuc
class Supplier(days):
    this.days = days
steel = Supplier(5)
glass = Supplier(3)
frame = steel.days + 2
panes = glass.days + 1
assembly = frame + panes
crating = steel.days + 1
delivery = assembly + 4
invoice = crating * 10
late = steel.days |> affects |> path(delivery)
assert(late.map(step -> step.node), ["frame", "assembly", "delivery"])
assert((affects steel.days).length, 5)
steel.days = 9
late.map(step -> step.holds)
# return: [11,15,19]
```

- `steel.days |> affects |> path(delivery)` selects what the steel lead time
  moves on its way to the delivery date: the frame, the assembly and the
  delivery. It leaves out the crating and the invoice, which also read the lead
  time but do not reach the delivery; `affects steel.days` selects all five.
- The selection follows the model: a longer lead time updates the three steps
  it keeps, and a new step between the steel and the delivery would join it.
  See [NUC 88](nuc-0088.md) and the
  [root contract](../nucleoid.spec.md#derivation-path-selections).

## Named function declarations

**Function declarations keep a class's grading rule live**

```nuc
function grade(score) {
    if score >= 80:
        return "merit"
    if score >= 50:
        return "pass"
    return "fail"
}
class Student(name, score):
    this.name = name
    this.score = score
$Student.result = grade($Student.score)
ana = Student("ana", 72)
bo = Student("bo", 41)
assert([ana.result, bo.result], ["pass", "fail"])
bo.score = 85
assert(bo.result, "merit")
function grade(score) { return score >= 60 }
[ana.result, bo.result]
# return: [true,true]
```

- `grade` is declared with the JavaScript spelling and called by the
  class-level rule `$Student.result`, so each student's result follows its
  own score: raising the score of `bo` moves it to `"merit"`.
- Redeclaring `grade` updates every result that calls it, as redefining a
  `def` function does: both students now reach the new mark of `60`. See
  [NUC 89](nuc-0089.md) and the
  [root contract](../nucleoid.spec.md#named-function-declarations).

## Enum declarations

**Enums keep a ticket's priority rules readable**

```nuc
enum Priority: LOW = 1, HIGH = 3
enum State: OPEN, CLOSED
class Ticket(title, priority):
    this.title = title
    this.priority = priority
    this.state = State.OPEN
$Ticket.urgent = $Ticket.priority == Priority.HIGH && $Ticket.state == State.OPEN
crash = Ticket("crash", Priority.HIGH)
typo = Ticket("typo", Priority.LOW)
assert([crash.urgent, typo.urgent], [true, false])
crash.state = State.CLOSED
[crash.urgent, Ticket.filter(t -> t.priority > Priority.LOW).length]
# return: [false,1]
```

- `Priority` gives its members numbers, so the filter compares
  `t.priority > Priority.LOW`, and `State` names the two states a ticket
  can be in. Members read as ordinary values in constructors and class-level
  rules.
- Closing the crash ticket clears `urgent`, because the rule reads the
  ticket's state. Every write to an enum raises
  `TypeError("Enums are read-only")`, so the categories cannot drift. See
  [NUC 90](nuc-0090.md) and the
  [root contract](../nucleoid.spec.md#enum-declarations).

## List comprehensions

**List comprehensions keep a class's shipping labels live**

```nuc
class Parcel(code, weight):
    this.code = code
    this.weight = weight
limit = 5
heavy = [parcel.code for parcel of Parcel if parcel.weight > limit]
labels = ["#" + code for code in heavy]
Parcel("A1", 2)
b2 = Parcel("B2", 8)
assert(labels, ["#B2"])
b2.weight = 4
assert(labels, [])
limit = 1
[heavy, labels]
# return: [["A1","B2"],["#A1","#B2"]]
```

- `heavy` filters the parcels over the weight limit and keeps their codes,
  and `labels` builds a label from each of those codes. Both are
  comprehensions, exactly the `filter` and `map` calls they spell.
- `labels` follows `heavy`, which follows the parcels, their weights and the
  limit: lightening `B2` empties the labels, and lowering the limit brings
  both parcels back. See [NUC 92](nuc-0092.md) and the
  [root contract](../nucleoid.spec.md#list-comprehensions).

## Reactive cotangent

**Cotangents keep directional ratios live as angles change**

```nuc
class Direction(angle):
    this.angle = angle
$Direction.ratio = Math.cot($Direction.angle)
north = Direction(0)
diagonal = Direction(1)
assert([north.ratio, diagonal.ratio], [Number.POSITIVE_INFINITY, 1 / Math.tan(1)])
diagonal.angle = -1
assert(diagonal.ratio, 1 / Math.tan(-1))
north.angle = 0.5
assert(north.ratio, 1 / Math.tan(0.5))
try:
    diagonal.angle = 0
    throw "restore"
catch error:
    assert(error, "restore")
assert(diagonal.angle, -1)
assert(diagonal.ratio, 1 / Math.tan(-1))
```

- The [NUC 100 candidate](nuc-0100.md) names exactly `1 / Math.tan(angle)`,
  with radians as input and tangent followed by reciprocal in that order.
  Each direction's ratio follows its own angle; a failed transaction restores
  the angle and its derived ratio. The tangent assertions remain independent
  controls. See the [root contract](../nucleoid.spec.md#reactive-cotangent).
- Intrinsic numeric conversion, missing-first NaN, signed-zero reciprocal
  infinities, ignored-extra dependencies, the supplied-Undefined gate and
  inherited live-null/parameter deferral remain as for existing Math calls.

## Implicit receiver properties

**Leading dots keep an order line's rules about its own fields**

```nuc
class Line(item, qty, price):
    this.item = item
    this.qty = qty
    this.price = price
$Line.total = .qty * .price
$Line.size = .qty >= 10 ? "bulk" : "single"
$Line.text = `${.item} x${.qty}: ${.total}`
pens = Line("pen", 12, 2)
ink = Line("ink", 1, 9)
assert([pens.size, ink.text], ["bulk", "ink x1: 9"])
pens.qty = 4
ink.price = 10
[pens.total, pens.size, pens.text, ink.text]
# return: [8,"single","pen x4: 8","ink x1: 10"]
```

- Each rule names `$Line` once, in its target, and reads the line's other
  fields with a leading dot: `.qty * .price` is
  `$Line.qty * $Line.price`, and the template reads `$Line.item`,
  `$Line.qty` and `$Line.total`.
- The rules stay live like their spelled-out forms: dropping the pens to
  four makes them single-quantity and updates their total and text, and a
  new ink price updates the ink's text. See
  [NUC 102](nuc-0102.md) and the
  [root contract](../nucleoid.spec.md#implicit-receiver-properties).

## Any and all class references

**Any and all keep every shelf's reorder rule live**

```nuc
class Shelf(stock, minimum):
    this.stock = stock
    this.minimum = minimum
all Shelf.low = all Shelf.stock < all Shelf.minimum
if any Shelf.low:
    all Shelf.order = all Shelf.minimum * 2 - all Shelf.stock
else:
    all Shelf.order = 0
apples = Shelf(4, 10)
pears = Shelf(12, 10)
assert([apples.order, pears.order], [16, 0])
pears.stock = 3
all Shelf is tracked
[apples.order, pears.order, pears.tracked]
# return: [16,17,true]
```

- `all Shelf` and `any Shelf` stand for `$Shelf`, so each shelf knows
  whether it runs low and orders enough to reach twice its minimum, and a
  shelf that is not low orders nothing.
- Lowering the pears' stock to 3 makes them low, and their order follows.
  The predicate sentence `all Shelf is tracked` states
  `$Shelf.tracked = true` for every shelf. See [NUC 104](nuc-0104.md) and the
  [root contract](../nucleoid.spec.md#any-and-all-class-references).

## Python-style True and False

**Python's booleans keep every room's heating decision live**

```nuc
class Room(name, temp, away = False):
    this.name = name
    this.temp = temp
    this.away = away
$Room.heat = True if $Room.temp < 18 and not $Room.away else False
kitchen = Room("kitchen", 16)
office = Room("office", 15, True)
assert([kitchen.heat, office.heat], [true, false])
kitchen.temp = 21
office.away = False
[kitchen.heat, office.heat]
# return: [false,true]
```

- Each room is written with Python's `True` and `False`: the class
  parameter `away = False` is a literal default, and the class-level
  rule `$Room.heat` gives `True` or `False` from the room's own
  temperature and presence.
- A warmer kitchen stops its heating and an occupied office starts it, as
  the same rule written with `true` and `false` would. See
  [NUC 234](nuc-0234.md) and the
  [root contract](../nucleoid.spec.md#python-style-true-and-false).

## List and population sorting by key

**Sorting by key keeps every courier's route in order of distance**

```nuc
class Courier(name, stops):
    this.name = name
    this.stops = stops
$Courier.route = $Courier.stops.sortBy(stop -> stop.km).map(stop -> stop.name)
ana = Courier("ana", [{name: "mill", km: 12}, {name: "dock", km: 3}, {name: "farm", km: 7}])
bo = Courier("bo", [{name: "pier", km: 5}])
assert([ana.route, bo.route], [["dock", "farm", "mill"], ["pier"]])
ana.stops.push({name: "yard", km: 1})
ana.stops[0].km = 2
bo.stops = [{name: "gate", km: 9}, {name: "lane", km: 2}]
assert(ana.stops[0].name, "mill")
[ana.route, bo.route]
# return: [["yard","mill","dock","farm"],["lane","gate"]]
```

- A class-level rule keeps the route of each courier: the names of its stops
  in order of distance. `$Courier.stops.sortBy(stop -> stop.km)` sorts the
  courier's own list, so every courier has its own route.
- A new stop, a changed distance and a new list of stops re-sort the routes,
  while each courier's `stops` keep the order they were listed in. See
  [NUC 105](nuc-0105.md) and the
  [root contract](../nucleoid.spec.md#list-and-population-sorting-by-key).

## Intersect and except reasoning selections

**Except shows what a steel delay moves and a glass delay does not**

```nuc
steel = 5
glass = 3
frame = steel + 2
panes = glass + 1
assembly = frame + panes
crating = steel + 1
delivery = assembly + 4
invoice = crating * 10
pushed = affects steel |> except(affects glass)
shared = affects steel |> intersect(affects glass)
assert(pushed.map(step -> step.node), ["frame", "crating", "invoice"])
assert(shared.map(step -> step.node), ["assembly", "delivery"])
crating = panes + 1
steel = 9
[pushed.map(step -> step.node), shared.map(step -> step.holds)]
# return: [["frame"],[15,19]]
```

- `affects steel |> except(affects glass)` is what a later steel delivery
  moves and a later glass delivery does not: the frame, the crating and the
  invoice. `affects steel |> intersect(affects glass)` is what both delays
  move: the assembly and the delivery.
- Both follow the model: once the crating is built from the panes, a steel
  delay moves only the frame of its own, and the shared steps hold the new
  dates. See [NUC 106](nuc-0106.md) and the
  [root contract](../nucleoid.spec.md#intersect-and-except-reasoning-selections).

## Python-style self parameters

**Python-style methods keep a tank farm's rules live**

```nuc
class Tank:
    def __init__(self, name, level, capacity):
        self.name = name
        self.level = level
        self.capacity = capacity
    def pump(self, amount):
        self.level = self.level + amount
$Tank.full = $Tank.level >= $Tank.capacity
east = Tank("east", 70, 80)
west = Tank("west", 20, 80)
east.pump(10)
assert([east.full, west.full], [true, false])
west.pump(60)
assert(west.full, true)
[east.level, west.level]
# return: [80,80]
```

- Each tank is written as a Python class: `def __init__(self, ...)` is its
  constructor and `def pump(self, amount)` a method whose leading `self` is
  the receiver, so `east.pump(10)` passes only the amount.
- The class-level rule `$Tank.full` follows every pump, as it would for the
  same methods written without `self`. See [NUC 107](nuc-0107.md) and the
  [root contract](../nucleoid.spec.md#python-style-self-parameters).

## List and population partitions

**Partition keeps every store's shelves to restock apart from the stocked ones**

```nuc
class Store(name, shelves):
    this.name = name
    this.shelves = shelves
$Store.restock = $Store.shelves.partition(shelf -> shelf.have < shelf.need).map(side -> side.map(shelf -> shelf.item))
north = Store("north", [{item: "tea", have: 2, need: 5}, {item: "jam", have: 9, need: 4}, {item: "oat", have: 1, need: 3}])
south = Store("south", [{item: "rice", have: 8, need: 2}])
assert([north.restock, south.restock], [[["tea", "oat"], ["jam"]], [[], ["rice"]]])
north.shelves[0].have = 7
south.shelves.push({item: "salt", have: 0, need: 1})
[north.restock, south.restock]
# return: [[["oat"],["tea","jam"]],[["salt"],["rice"]]]
```

- A class-level rule keeps each store's plan: the items of the shelves that
  have less than they need, then the items of the others.
  `$Store.shelves.partition(...)` splits the store's own list, so every store
  has its own two sides, each in shelf order.
- A refilled shelf moves to the stocked side, and a new empty shelf fills the
  south store's restock side, which started empty. See
  [NUC 108](nuc-0108.md) and the
  [root contract](../nucleoid.spec.md#list-and-population-partitions).

## Operator section arguments

**Operator sections keep every sensor's alarm count live**

```nuc
class Sensor(name, readings, limit):
    this.name = name
    this.readings = readings
    this.limit = limit
$Sensor.alarms = $Sensor.readings.count(> $Sensor.limit)
$Sensor.first = $Sensor.readings.findIndex(> $Sensor.limit)
north = Sensor("north", [12, 31, 7], 20)
south = Sensor("south", [5, 9], 10)
assert([north.alarms, north.first, south.first], [1, 1, -1])
north.limit = 10
south.readings.push(14)
[north.alarms, north.first, south.alarms, south.first]
# return: [2,0,1,2]
```

- Each sensor's two class-level rules count its readings above its own
  limit and find the first of them.
  `$Sensor.readings.count(> $Sensor.limit)` is
  `$Sensor.readings.count(reading -> reading > $Sensor.limit)`, so each
  section reads `$Sensor.limit` for the sensor that its rule computes.
- Lowering the north limit and a new south reading update the rules of the
  sensor they touch, and `findIndex` gives `-1` while no reading is above
  the limit. See [NUC 109](nuc-0109.md) and the
  [root contract](../nucleoid.spec.md#operator-section-arguments).

## Python string method aliases

**Python string methods keep an order desk's rules live**

```nuc
class Order(code, items):
    this.code = code
    this.items = items
$Order.rush = $Order.code.startswith("RUSH-")
$Order.summary = ", ".join($Order.items)
first = Order("RUSH-1", ["tea", "jam"])
second = Order("STD-2", ["oat"])
assert([first.rush, second.rush, first.summary], [true, false, "tea, jam"])
second.code = "RUSH-2"
first.items.push("rye")
[second.rush, first.summary]
# return: [true,"tea, jam, rye"]
```

- Each order's two class-level rules are written as Python writes them:
  `$Order.code.startswith("RUSH-")` is `$Order.code.startsWith("RUSH-")`,
  and `", ".join($Order.items)`, with the separator as the receiver, is
  `$Order.items.join(", ")`.
- A changed code makes the second order a rush order, and a new item extends
  the first order's summary; each rule reads only its own order. See
  [NUC 110](nuc-0110.md) and the
  [root contract](../nucleoid.spec.md#python-string-method-aliases).

## Reactive string padding

**Padded labels follow every bin's aisle and slot**

```nuc
class Bin(aisle, slot):
    this.aisle = aisle
    this.slot = slot
$Bin.label = $Bin.aisle.padEnd(3, "-") + String($Bin.slot).padStart(3, "0")
north = Bin("N", 7)
east = Bin("E2", 45)
assert([north.label, east.label], ["N--007", "E2-045"])
north.slot = 12
east.aisle = "EAST"
[north.label, east.label]
# return: ["N--012","EAST045"]
```

- Each bin's class-level rule writes its label from two padded parts: the
  aisle, padded at the end with dashes to three characters, and the slot
  number, padded at the start with zeros to three digits.
  `$Bin.aisle.padEnd(3, "-")` is `$Bin.aisle + "-".repeat(3 - $Bin.aisle.length)`.
- A new slot and a renamed aisle update the label of the bin they touch. An
  aisle that already holds three characters or more, such as `"EAST"`, is
  not padded. See [NUC 111](nuc-0111.md) and the
  [root contract](../nucleoid.spec.md#reactive-string-padding).

## Node names of reasoning selections

**Nodes names the facts and rules behind a loan decision**

```nuc
income = 5000
debt = 1200
score = 700
ratio = debt / income
approved = ratio < 0.4 && score > 650
facts = approved |> why |> stated |> nodes
rules = approved |> why |> derived |> nodes
assert([facts, rules], [["score", "debt", "income"], ["approved", "ratio"]])
years = 3
approved = ratio < 0.4 && score > 650 && years > 2
moved = income |> affects |> nodes
assert(moved, ["ratio", "approved"])
[facts, rules]
# return: [["score","years","debt","income"],["approved","ratio"]]
```

- `approved |> why |> stated |> nodes` names the facts the decision rests
  on and `approved |> why |> derived |> nodes` the rules it passes through,
  each in the order of the explanation. `income |> affects |> nodes` names
  what a change of income reaches.
- The names follow the model: once the decision also asks for more than two
  years of history, `years` joins the facts. See [NUC 112](nuc-0112.md) and the
  [root contract](../nucleoid.spec.md#node-names-of-reasoning-selections).

## List and population products

**Products keep every account's compounded balance live**

```nuc
class Account(start, rates):
    this.start = start
    this.rates = rates
$Account.balance = $Account.start * $Account.rates.product(rate -> 1 + rate)
saver = Account(100, [0.2, 0.1])
opened = Account(200, [])
assert([saver.balance, opened.balance], [132, 200])
saver.rates.push(0.25)
opened.rates.push(1)
[saver.balance, opened.balance]
# return: [165,400]
```

- Each account's class-level rule compounds its yearly rates:
  `$Account.rates.product(rate -> 1 + rate)` multiplies `1 + rate` over
  the account's rates, left to right from `1`, exactly as
  `$Account.rates.reduce((total, rate) => total * (1 + rate), 1)` does, so
  the saver's `100` grows by 20% and then 10% to `132`.
- The new account has no rates yet, so its growth is `1`, the product of
  nothing, and its balance is its start. A new rate on either account
  updates only that account's balance. See [NUC 114](nuc-0114.md) and the
  [root contract](../nucleoid.spec.md#list-and-population-products).

## Repeat loops

**Repeat loops build the cars of every train**

```nuc
class Car(train):
    this.train = train
    this.seats = 40
class Train(cars):
    repeat cars:
        Car(this)
$Train.capacity = Car.filter(car -> car.train == $Train).sum(car -> car.seats)
local = Train(2)
express = Train(3)
assert([local.capacity, express.capacity], [80, 120])
Car(local)
[local.capacity, express.capacity]
# return: [120,120]
```

- Each train's constructor builds as many cars as it is given:
  `repeat cars:` runs `Car(this)` that many times, and `this` is the train
  being built. The loop needs no counter and leaves none behind, where
  accepted syntax writes `for _ of "a".repeat(cars):` or a `while` loop that
  counts `cars` down.
- The class-level rule keeps each train's capacity live over its cars, so a
  car added to the local train later updates that train alone, and the loop
  in the constructor does not run again. See [NUC 115](nuc-0115.md) and the
  [root contract](../nucleoid.spec.md#count-controlled-repeat-loops).

## Size and emptiness aliases

**Emptiness methods keep every shelf's restock count live**

```nuc
class Shelf(aisle):
    this.aisle = aisle
    this.items = []
$Shelf.empty = $Shelf.items.isEmpty()
$Shelf.stocked = $Shelf.items.len()
north = Shelf("north")
south = Shelf("south")
north.items.push("bolt", "nut")
assert([north.empty, north.stocked, south.empty, south.stocked], [false, 2, true, 0])
restock = Shelf.filter(shelf -> shelf.empty).size()
assert(restock, 1)
south.items.push("gear")
restock
# return: 0
```

- Each shelf's `empty` and `stocked` follow its own list through the
  class-level rules, written as Java's `isEmpty()` and Rust's `len()` where
  accepted syntax writes `$Shelf.items.length == 0` and
  `$Shelf.items.length`.
- `restock` counts the empty shelves with `size()`, so stocking the south
  shelf takes it to `0`. See [NUC 116](nuc-0116.md) and the
  [root contract](../nucleoid.spec.md#size-and-emptiness-method-aliases).

## First and last element methods

**First and last methods keep the next urgent patient live**

```nuc
class Patient(name, urgent):
    this.name = name
    this.urgent = urgent
nextUrgent = Patient.first(patient -> patient.urgent)
newest = Patient.last()
ana = Patient("ana", false)
bo = Patient("bo", true)
assert([nextUrgent, newest], [bo, bo])
cy = Patient("cy", true)
ana.urgent = true
assert([nextUrgent, newest], [ana, cy])
[nextUrgent.name, newest.name]
# return: ["ana","cy"]
```

- `nextUrgent` is the first patient, in arrival order, whose case is
  urgent, written as Kotlin's `first` with a predicate where accepted syntax
  writes `Patient.find(patient -> patient.urgent)`, and `newest` is the
  latest arrival, written as `last()` where accepted syntax writes
  `Patient.at(-1)`.
- Both follow the population: `cy`'s arrival moves `newest`, and `ana`
  turning urgent moves `nextUrgent` back to her, since she arrived first.
  See [NUC 117](nuc-0117.md) and the
  [root contract](../nucleoid.spec.md#first-and-last-element-methods).

## Case conversion method aliases

**Case conversions match badge scans to every employee**

```nuc
class Employee(name):
    this.name = name
$Employee.key = $Employee.name.lowercase()
scans = ["ANA LIMA", "bo chen"]
seen = scans.map(scan -> scan.to_lowercase())
ana = Employee("Ana Lima")
bo = Employee("Bo Chen")
assert([ana.key, bo.key], ["ana lima", "bo chen"])
present = Employee.filter(employee -> seen.includes(employee.key)).map(employee -> employee.name.uppercased())
assert(present, ["ANA LIMA", "BO CHEN"])
scans.pop()
present
# return: ["ANA LIMA"]
```

- Badge scans arrive in whatever case the reader prints, so `seen` lowers
  each one with Rust's `to_lowercase()`, and each employee's `key` lowers
  the name on file with Kotlin's `lowercase()`, where accepted syntax
  writes `toLowerCase()` for both.
- `present` matches the two sources and shows each name with Swift's
  `uppercased()`, so withdrawing a scan leaves only the employees still
  scanned. See [NUC 118](nuc-0118.md) and the
  [root contract](../nucleoid.spec.md#case-conversion-method-aliases).

## Finally clauses

**Finally clauses log every dispatch of a driver**

```nuc
class Driver(name, shift):
    this.name = name
    this.shift = shift
    this.log = []
$Driver.busy = $Driver.log.length > 2
def dispatch(driver, hours):
    try:
        if driver.shift + hours > 8:
            throw "OVERTIME"
        return driver.name + " goes"
    catch reason:
        return reason
    finally:
        driver.log.push(hours)
ana = Driver("Ana", 6)
assert(dispatch(ana, 1), "Ana goes")
assert(dispatch(ana, 3), "OVERTIME")
assert([ana.log, ana.busy], [[1, 3], false])
dispatch(ana, 2)
ana.busy
# return: true
```

- `dispatch` sends a driver out or refuses overtime, and both paths return.
  The `finally` suite logs the hours asked for on either path, where the
  accepted spelling would repeat the push before each `return`.
- Each driver's `busy` rule follows its log, so the third dispatch makes
  Ana busy. See [NUC 119](nuc-0119.md) and the
  [root contract](../nucleoid.spec.md#finally-clauses).

## Union reasoning selections

**Union shows every figure that a change of rent or of wages moves**

```nuc
rent = 1200
wages = 3000
power = 150
overhead = rent + power
payroll = wages * 1.2
costs = overhead + payroll
price = costs / 100
moved = affects rent |> union(affects wages)
assert(moved.map(step -> step.node), ["overhead", "costs", "price", "payroll"])
power = rent / 8
wages = 3500
[moved.map(step -> step.node), price]
# return: [["overhead","power","costs","price","payroll"],55.5]
```

- `affects rent |> union(affects wages)` is everything a change of the rent
  or of the wages moves: what the rent moves, in its order, then what only
  the wages move, here the payroll. The costs and the price, which both move,
  appear once.
- The union follows the model: once the power bill is a share of the rent,
  it joins what the rent moves, and the price follows the new wages. See
  [NUC 120](nuc-0120.md) and the
  [root contract](../nucleoid.spec.md#union-reasoning-selections).

## Held values of reasoning selections

**Holds shows the figures behind an invoice and the totals on the way**

```nuc
hours = 12
rate = 80
travel = 150
labor = hours * rate
invoice = labor + travel
inputs = invoice |> why |> stated |> holds
totals = invoice |> why |> derived |> holds
assert([inputs, totals], [[150, 12, 80], [1110, 960]])
discount = 100
invoice = labor + travel - discount
hours = 15
[inputs, totals]
# return: [[150,100,15,80],[1250,1200]]
```

- `invoice |> why |> stated |> holds` gives the figures the invoice rests
  on, the travel cost, the hours and the rate, and
  `invoice |> why |> derived |> holds` the totals on the way to it, the
  invoice and the labor, each in the order of the explanation.
- The values follow the model: once the invoice takes off a discount, the
  discount joins the figures, and more hours raise both totals. See
  [NUC 121](nuc-0121.md) and the
  [root contract](../nucleoid.spec.md#held-values-of-reasoning-selections).

## Python-style except clauses

**Except clauses refuse an overdrawn transfer and keep both wallets whole**

```nuc
class Wallet(owner, coins):
    this.owner = owner
    this.coins = coins
def transfer(source, target, amount):
    target.coins = target.coins + amount
    if amount > source.coins.value:
        throw source.owner + " LACKS " + amount
    source.coins = source.coins - amount
ana = Wallet("Ana", 50)
ben = Wallet("Ben", 10)
try:
    transfer(ana, ben, 80)
except Exception as refusal:
    log = refusal
assert([ana.coins, ben.coins, log], [50, 10, "Ana LACKS 80"])
transfer(ana, ben, 20)
[ana.coins, ben.coins]
# return: [30,30]
```

- `transfer` credits the target before it finds that the source lacks the
  coins, so the refused transfer has already changed Ben's wallet when it
  throws. The failed body is rolled back before the `except` clause runs,
  so both wallets keep what they had, and the clause records the refusal.
- `except Exception as refusal:` is exactly `catch refusal:`, so a transfer
  the source can afford then goes through as before. See
  [NUC 122](nuc-0122.md) and the
  [root contract](../nucleoid.spec.md#python-style-except-clauses).

## List and population variances and standard deviations

**Standard deviations flag the machines whose readings drift**

```nuc
class Machine(name, readings):
    this.name = name
    this.readings = readings
$Machine.drift = $Machine.readings.stdev()
$Machine.unstable = $Machine.drift > 2
press = Machine("press", [50, 54, 46])
lathe = Machine("lathe", [30, 31, 29])
assert([press.drift, lathe.unstable], [3.265986323710904, false])
lathe.readings.push(35)
press.readings.push(50)
[lathe.unstable, press.drift]
# return: [true,2.8284271247461903]
```

- Each machine keeps the standard deviation of its own readings in a
  class-level rule, and a second rule flags the machines whose readings
  scatter with a standard deviation above 2.
- Both rules follow every reading: a reading of 35 makes the lathe unstable,
  and a reading at the press's mean narrows its drift from
  `3.265986323710904` to `2.8284271247461903`. See [NUC 123](nuc-0123.md)
  and the
  [root contract](../nucleoid.spec.md#list-and-population-variances-and-standard-deviations).

## List and population quantiles

**Ninetieth percentiles flag the routes whose trips run late**

```nuc
class Route(name, times):
    this.name = name
    this.times = times
$Route.slow = $Route.times.quantile(0.9)
$Route.late = $Route.slow > 40
north = Route("north", [22, 25, 31, 28, 35, 24])
south = Route("south", [30, 41, 38, 33, 36, 52])
assert([north.late, south.slow, south.late], [false, 46.5, true])
north.times.push(50)
south.times.pop()
[north.slow, north.late, south.slow, south.late]
# return: [41,true,39.8,false]
```

- Each route keeps the ninetieth percentile of its own trip times in a
  class-level rule, and a second rule flags the routes whose slowest tenth
  runs past 40 minutes.
- Both rules follow every trip: a 50-minute trip on the north route lifts its
  percentile from `33` to `41` and flags it, and dropping the south route's
  52-minute trip lowers its percentile from `46.5` to `39.8`, which clears its
  flag. See [NUC 124](nuc-0124.md) and the
  [root contract](../nucleoid.spec.md#list-and-population-quantiles).

## Stepped slices

**Stepped slices mirror the rows of every sprite**

```nuc
class Sprite(rows):
    this.rows = rows
$Sprite.mirrored = $Sprite.rows.map(row -> row[::-1])
$Sprite.symmetric = $Sprite.mirrored == $Sprite.rows
arrow = Sprite(["#..", "##.", "#.."])
heart = Sprite([".#.#.", "#####", ".###.", "..#.."])
assert([arrow.mirrored, arrow.symmetric, heart.symmetric], [["..#", ".##", "..#"], false, true])
heart.rows.push("#....")
[heart.mirrored, heart.symmetric]
# return: [[".#.#.","#####",".###.","..#..","....#"],false]
```

- Each sprite keeps its rows mirrored in a class-level rule: `row[::-1]`
  reverses the characters of a row, and a second rule compares the mirror
  with the sprite to flag symmetric shapes.
- Both rules follow every row: a new bottom row `#....` appears mirrored as
  `....#` and breaks the heart's symmetry. See [NUC 125](nuc-0125.md) and the
  [root contract](../nucleoid.spec.md#stepped-slices).

## Repeat-until loops

**Repeat-until loops give every ferry enough lifeboats**

```nuc
class Lifeboat(ferry):
    this.ferry = ferry
    this.seats = 20
class Ferry(passengers):
    this.passengers = passengers
    this.crew = 0
    def equip():
        repeat: Lifeboat(this); this.crew += 2
        until this.safe
$Ferry.seats = Lifeboat.filter(boat -> boat.ferry == $Ferry).sum(boat -> boat.seats)
$Ferry.safe = $Ferry.seats >= $Ferry.passengers + $Ferry.crew
big = Ferry(50)
dinghy = Ferry(0)
big.equip()
dinghy.equip()
assert([big.crew, dinghy.crew, Lifeboat.length], [6, 2, 4])
big.passengers = 60
[big.seats, big.safe, dinghy.safe]
# return: [60,false,true]
```

- Each ferry's `equip` method launches lifeboats until the class-level rule
  `safe` holds: the seats must cover the passengers and the crew, and every
  lifeboat brings two more crew. The body runs before the test, so even the
  dinghy, which carries no passengers, gets one lifeboat and its crew, where a
  `while` loop would launch none.
- The rules stay live after the loop: when more passengers board the big
  ferry, `safe` turns false, and the loop in `equip` does not run again until
  the method is called. See [NUC 126](nuc-0126.md) and the
  [root contract](../nucleoid.spec.md#exit-controlled-repeat-until-loops).

## Origins and outcomes of reasoning selections

**Origins and outcomes show where more nights enter a trip budget and the figures they end at**

```nuc
nights = 4
flight = 300
hotel = nights * 120
meals = nights * 40
trip = flight + hotel + meals
daily = trip / nights
enters = nights |> affects |> origins
ends = nights |> affects |> outcomes
assert([enters.map(step -> step.node), ends.map(step -> step.node)], [["hotel", "meals"], ["daily"]])
taxis = nights * 15
assert(ends.map(step -> step.node), ["daily", "taxis"])
trip = flight + hotel + meals + taxis
nights = 6
[enters.map(step -> step.node), ends.map(step -> step.holds)]
# return: [["hotel","meals","taxis"],[225]]
```

- `nights |> affects |> origins` keeps where another night enters the
  budget: the hotel and the meals, which the nights price directly. The
  daily cost reads the nights too, but it rests on the trip, so the change
  does not enter there.
- `nights |> affects |> outcomes` keeps the figures the change ends at: the
  daily cost, and the taxis until the trip adds them. The taxis join where
  the change enters, and six nights cost 225 a day. See
  [NUC 128](nuc-0128.md) and the
  [root contract](../nucleoid.spec.md#origins-and-outcomes-of-reasoning-selections).

## List and population zipping

**Zip measures every climb between the checkpoints of a trail**

```nuc
class Trail(heights):
    this.heights = heights
$Trail.climbs = $Trail.heights.zip($Trail.heights[1:], (low, high) -> high - low)
$Trail.steep = $Trail.climbs.max() > 100
ridge = Trail([120, 180, 150, 240])
dale = Trail([40, 60, 60, 80])
assert([ridge.climbs, ridge.steep, dale.climbs], [[60, -30, 90], false, [20, 0, 20]])
ridge.heights.push(390)
dale.heights.push(200)
[ridge.climbs, ridge.steep, dale.steep]
# return: [[60,-30,90,150],true,true]
```

- Each trail keeps the climbs between its neighbouring checkpoints in a
  class-level rule: zipping the heights with `heights[1:]`, the same list
  without its first height, pairs every checkpoint with the next one, and the
  combiner subtracts their heights. A second rule flags the trails with a
  climb of more than 100.
- Both rules follow every checkpoint: a summit at 390 adds a climb of `150`
  to the ridge, and one at 200 adds `120` to the dale, whose two checkpoints at
  the same height climb `0` between them. See [NUC 129](nuc-0129.md) and the
  [root contract](../nucleoid.spec.md#list-and-population-zipping).

## Reversal method aliases

**Reversal methods trace every delivery route back to its depot**

```nuc
class Route(stops):
    this.stops = stops
$Route.back = $Route.stops.reversed()
$Route.sign = $Route.stops.toReversed().join(" < ")
north = Route(["depot", "mill", "harbor"])
south = Route(["depot", "farm"])
assert([north.back, south.sign], [["harbor", "mill", "depot"], "farm < depot"])
north.stops.push("lighthouse")
south.stops.push("orchard")
[north.back[0], south.sign]
# return: ["lighthouse","orchard < farm < depot"]
```

- Each route keeps its way back in class-level rules: `reversed()` lists its
  stops from the last one to the depot, and the sign a driver follows home
  joins the stops that `toReversed()` gives. Both are exactly the accepted
  `reverse()`, which copies the stops and never reorders the route itself.
- Both rules follow every stop: the lighthouse at the end of the north route
  becomes the first stop on its way back, and the orchard heads the south
  route's sign. See [NUC 131](nuc-0131.md) and the
  [root contract](../nucleoid.spec.md#reversal-method-aliases).

## Edge lists of reasoning selections

**Edges traces where a supplier's delay travels through a build schedule**

```nuc
delay = 2
parts = 5 + delay
assembly = parts + 3
testing = 2
ship = assembly + testing
moved = delay |> affects |> edges
assert(moved, [["delay", "parts"], ["parts", "assembly"], ["assembly", "ship"], ["testing", "ship"]])
paint = assembly + 1
ship = paint + testing
moved
# return: [["delay","parts"],["parts","assembly"],["assembly","paint"],["paint","ship"],["testing","ship"]]
```

- `delay |> affects |> edges` lists every edge the delay travels along:
  from the delay to the parts, from the parts to the assembly and from the
  assembly to the shipping date, which also reads the testing time, so its
  edge from the testing stays in the list.
- The edges follow the schedule: once painting sits between the assembly
  and the shipping date, the delay travels through it, and the direct edge
  from the assembly to the shipping date is gone. See
  [NUC 133](nuc-0133.md) and the
  [root contract](../nucleoid.spec.md#edge-lists-of-reasoning-selections).

## Input counts of reasoning selections

- [NUC 145](nuc-0145.md) adds `selection |> indegrees`, the ordered Number
  projection `(selection).map(step -> step.from.length)`. For the schedule
  above, `delay |> affects |> indegrees` reports each reached step's fan-in,
  including the testing input even though delay does not reach testing.
- Replacing shipping's two inputs by three changes its count even if its
  value stays the same. Stated/zero-input steps contribute `0`, and an empty
  selection gives `[]` while retaining its structural subscriptions.
- The complete paired reference program and its six reactive assertions are
  in [the language reference](README.md#input-counts-of-reasoning-selections);
  the [root contract](../nucleoid.spec.md#input-counts-of-reasoning-selections)
  specifies unchanged source coercion, observers, shadowing and final-list
  boundaries. No additional executable-document case is introduced here.

## Reactive list flattening

**Flattening keeps the dirty tiles of every room counted**

```nuc
class Room(tiles):
    this.tiles = tiles
$Room.floor = $Room.tiles.flat()
$Room.dirty = $Room.floor.count(tile => tile == "dirt")
kitchen = Room([["dirt", "clean"], ["clean", "dirt"]])
hall = Room([["clean"]])
assert([kitchen.dirty, hall.dirty], [2, 0])
kitchen.tiles.push(["dirt", "dirt"])
hall.tiles = [["dirt"], ["clean"]]
[kitchen.dirty, hall.dirty]
# return: [4,1]
```

- Each room keeps its tiles as rows, and `$Room.floor` flattens them into
  one list per room, exactly as `$Room.tiles.flatMap(v => v)` would, so
  `$Room.dirty` counts the dirty tiles of every room.
- A new row of tiles in the kitchen and a new floor plan in the hall update
  both counts. See [NUC 103](nuc-0103.md) and the
  [root contract](../nucleoid.spec.md#reactive-list-flattening).

## Membership tests

**Membership tests keep an order book's rules live**

```nuc
class Order(status):
    this.status = status
$Order.open = $Order.status in ["new", "paid"]
if $Order.status not in ["new", "paid"]:
    $Order.archived = true
first = Order("new")
second = Order("shipped")
assert([first.open, second.open], [true, false])
assert(second.archived, true)
first.status = "paid"
first.open
# return: true
```

- `$Order.open = $Order.status in ["new", "paid"]` gives every order its
  own `open`, and the class-level `if` archives each order whose status is
  not in that list.
- Changing `first.status` re-evaluates both rules for that order. See
  [NUC 97](nuc-0097.md) and the
  [root contract](../nucleoid.spec.md#membership-tests).

## Every and predicate sentences

**Every keeps a fleet's rules stated as claims about every truck**

```nuc
class Truck(name, load, limit):
    this.name = name
    this.load = load
    this.limit = limit
every Truck is registered
every Truck.overloaded = every Truck.load > every Truck.limit
if any Truck.overloaded:
    all Truck.status = "hold"
else:
    all Truck.status = "go"
north = Truck("north", 8, 10)
south = Truck("south", 12, 10)
assert([north.status, south.status], ["go", "hold"])
assert(every truck in Truck: truck.registered, true)
south.load = 9
safe = every truck in Truck: not truck.overloaded
[south.status, safe]
# return: ["go",true]
```

- `every Truck is registered` states `$Truck.registered = true`, and
  `every Truck` stands for `$Truck` in the overloaded rule. Inside the if
  statement `every` is rejected, so its condition reads `any Truck` and both
  of its clauses `all Truck`, which stand for `$Truck` too. So each truck is
  registered, knows whether it is overloaded and takes its status from that.
- `every truck in Truck: not truck.overloaded` is the quantifier
  `all truck in Truck: not truck.overloaded`. Lightening `south` releases it
  and makes the fleet safe. See [NUC 98](nuc-0098.md) and the
  [root contract](../nucleoid.spec.md#every-quantifiers-class-references-and-predicate-sentences).

## Abbreviated membership tests

**Abbreviated membership tests search each sequencing read apart**

```nuc
left = "CCGAT"
right = "TACAGG"
found = "GATTACA" in left or in right
assert: found, false
right = "TGATTACA"
assert: found, true
left = "GATTACAC"
right = "TACAGG"
found
# return: true
```

- `"GATTACA" in left or in right` searches each read for the motif on its
  own, as `"GATTACA" in left or "GATTACA" in right` does, so a motif that
  only spans the seam between the two reads is not found, where searching
  `left + right` would find it.
- Changing either read re-evaluates `found`. See [NUC 255](nuc-0255.md) and
  the [root contract](../nucleoid.spec.md#abbreviated-membership-tests).

## Colon-free implicit iterator suites

**Colon-free implicit iterators keep population walks one shot**

```nuc
class Counter(amount):
    this.amount = amount
first = Counter(2)
second = Counter(3)
total = 0
for Counter
    total += it.amount
first.amount = 9
Counter(4)
assert(total, 5)
total
# return: 5
```

- The genuine indented suite runs exactly as `for Counter:` would.
  Later instance updates or population growth do not rerun the completed
  body, and the loop retains the accepted scopes and transaction behavior.
- See [NUC 127](nuc-0127.md) and the
  [root contract](../nucleoid.spec.md#implicit-iterator-indented-loops).

## Rust string boundary method aliases

**Rust boundary methods keep a document desk's selection live**

```nuc
class Document(name):
    this.name = name
$Document.draft = $Document.name.starts_with("draft_")
$Document.table = $Document.name.ends_with(".csv")
first = Document("draft_sales.csv")
second = Document("notes.txt")
selected = Document.filter(doc -> doc.draft and doc.table).map(doc -> doc.name)
assert(selected, ["draft_sales.csv"])
second.name = "draft_costs.csv"
assert(selected, ["draft_sales.csv", "draft_costs.csv"])
first.name = "sent_sales.csv"
assert(selected, ["draft_costs.csv"])
selected
# return: ["draft_costs.csv"]
```

- Each document's literal prefix and suffix rules use the same operations
  as `startsWith` and `endsWith`. The live selection follows changed names
  without an imperative walk.
- These are Rust's names with Nucleoid's conversions and call semantics,
  not Rust pattern overloads. See [NUC 132](nuc-0132.md) and the
  [root contract](../nucleoid.spec.md#rust-string-boundary-method-aliases).

## NumPy and pandas method aliases

**NumPy and pandas names keep a production line's yield, typical rate and operators live**

```nuc
line = [{operator: "kim", rate: 0.5}, {operator: "lee", rate: 1}, {operator: "kim", rate: 0.75}]
overall = line.prod(station -> station.rate)
typical = line.mean(station -> station.rate)
operators = line.unique(station -> station.operator)
assert([overall, typical, operators], [0.375, 0.75, ["kim", "lee"]])
line[1].rate = 0.5
line.push({operator: "ray", rate: 1})
[overall, typical, operators]
# return: [0.1875,0.6875,["kim","lee","ray"]]
```

- `prod` multiplies the stations' rates into the line's yield, `mean`
  gives the typical rate and `unique` lists each operator once.
- All three are declarations, so the slower second station and the new
  station derive them again: the yield halves to `0.1875`, and `ray` joins
  the operators. See [NUC 239](nuc-0239.md) and the
  [root contract](../nucleoid.spec.md#numpy-and-pandas-method-aliases).

## Unknown constructor arguments as properties

**Unknown constructor arguments describe a fleet's vehicles**

```nuc
class Vehicle(plate):
    this.plate = plate
$Vehicle.heavy = $Vehicle.weight > 3500
van = Vehicle(plate="V1", weight=2800, color="WHITE")
truck = Vehicle(plate="T1", weight=7200)
heavy = Vehicle.filter(vehicle -> vehicle.heavy).map(vehicle -> vehicle.plate)
assert(heavy, ["T1"])
assert([van.color, truck.color], ["WHITE", null])
van.weight = 4000
assert(heavy, ["V1", "T1"])
heavy
# return: ["V1","T1"]
```

- Each vehicle carries the attributes its caller names, though the class
  declares only `plate`; the class-level rule and the live selection read
  `weight` like any property and follow its changes.
- A label that names no parameter becomes a property after the
  constructor's statements, as [NUC 136](nuc-0136.md) and the
  [root contract](../nucleoid.spec.md#unknown-constructor-arguments-as-properties)
  define. A vehicle built without a `color` label has none.

## Integer range literals

**Ranges keep every elevator's stops live**

```nuc
class Elevator(name, lowest, highest):
    this.name = name
    this.lowest = lowest
    this.highest = highest
$Elevator.stops = $Elevator.lowest..=$Elevator.highest
low = Elevator("low", -1, 6)
high = Elevator("high", 5, 12)
call = 3
serving = Elevator.filter(e -> call in e.stops).map(e -> e.name)
assert(serving, ["low"])
call = 5
assert(serving, ["low", "high"])
low.highest = 4
assert([low.stops.length, serving], [6, ["high"]])
serving
# return: ["high"]
```

- Each elevator stops at the floors from its lowest through its highest,
  `$Elevator.lowest..=$Elevator.highest`, a class-level rule that holds for
  every elevator and follows a change of either floor, basements included.
- The stops are an ordinary list, so `call in e.stops` tests them as it tests
  any list, and the elevators that serve a call follow the call, the
  elevators and their floors. See [NUC 148](nuc-0148.md) and the
  [root contract](../nucleoid.spec.md#integer-range-literals).

## Population instance removal

**Removing shipped orders keeps a warehouse's pick list live**

```nuc
class Order(item, qty, shipped):
    this.item = item
    this.qty = qty
    this.shipped = shipped
$Order.boxes = $Order.qty / 4
pick = Order.filter(order -> !order.shipped).map(order -> order.item)
boxes = Order.map(order -> order.boxes).reduce((total, count) -> total + count, 0)
Order("tea", 8, true)
Order("jam", 4, false)
Order("rye", 12, true)
assert([pick, boxes], [["jam"], 6])
for order in Order:
    if order.shipped:
        Order.remove(order)
assert([Order.length, pick, boxes], [1, ["jam"], 1])
Order("oat", 4, false)
[pick, boxes]
# return: [["jam","oat"],2]
```

- A loop over the orders removes every shipped one with
  `Order.remove(order)`: its properties first, the box count that the
  class-level rule derived among them, and then the order. Inside the loop
  `delete order` would only unbind the loop variable, so the accepted
  spelling names each property and then deletes `Order[order.id]`.
- The orders are created without a name, so no variable is unbound, and
  the pick list and the box count follow every removal and the order
  created last. See [NUC 162](nuc-0162.md) and the
  [root contract](../nucleoid.spec.md#population-instance-removal).

## Distances of reasoning selections

**Distances show how far a delay travels through a build schedule**

```nuc
delay = 2
parts = 5 + delay
assembly = parts + 3
testing = 2
ship = assembly + testing
reach = delay |> affects |> distances
assert(reach, [1, 2, 3])
paint = assembly + 1
ship = paint + testing
reach
# return: [1,2,3,4]
```

- `delay |> affects |> distances` gives every step the delay reaches the
  number of edges it travels to get there: one to the parts, two to the
  assembly and three to the shipping date. A change never reaches its own
  step, so no distance is 0.
- The distances follow the schedule: once painting sits between the
  assembly and the shipping date, the paint is three edges away and the
  shipping date four. See [NUC 164](nuc-0164.md) and the
  [root contract](../nucleoid.spec.md#distances-of-reasoning-selections).

## Population clearing

**Clearing a finished sprint's tasks keeps its bugs on the board**

```nuc
class Task(title, points):
    this.title = title
    this.points = points
class Bug extends Task
sprint = Task.map(task -> task.title)
effort = Task.map(task -> task.points).reduce((total, size) -> total + size, 0)
bugs = Bug.map(bug -> bug.title)
Task("login", 3)
Task("search", 5)
Bug("crash", 2)
assert([sprint, effort, bugs], [["login", "search"], 8, ["crash"]])
Task.clear()
assert([sprint, effort, bugs], [[], 0, ["crash"]])
Task("export", 2)
[sprint, effort, bugs]
# return: [["export"],2,["crash"]]
```

- `Task.clear()` closes the sprint: every task leaves the board with the
  title and points it holds, in one statement, and the sprint's titles and
  effort follow it down to nothing.
- A bug is a task of its own subclass, so it lives in `Bug`'s population
  and stays on the board for the next sprint; `Bug.clear()` would remove
  the bugs. The first task of the next sprint joins the emptied population.
  See [NUC 167](nuc-0167.md) and the
  [root contract](../nucleoid.spec.md#population-clearing).

## Entries of reasoning selections

**Entries show the values a thermostat change reaches**

```nuc
setpoint = 20
outside = 5
gap = setpoint - outside
heat = gap * 2
cost = heat * 3
reach = setpoint |> affects |> entries
assert(reach, [["gap", 15], ["heat", 30], ["cost", 90]])
setpoint = 22
assert(reach, [["gap", 17], ["heat", 34], ["cost", 102]])
heat = 40
reach
# return: [["gap",17]]
```

- `setpoint |> affects |> entries` pairs every step that a change of the
  setpoint reaches with the value it now holds: the gap to the outside
  temperature, the heat that closes it and what the heat costs.
- A higher setpoint moves every value it reaches. Once the heat is set
  directly, the setpoint reaches only the gap, and the heat and the cost
  leave the list. See [NUC 169](nuc-0169.md) and the
  [root contract](../nucleoid.spec.md#entries-of-reasoning-selections).

## Predicate population removal

**Discarding expired batches keeps a pantry's stock live**

```nuc
class Batch(item, made, qty):
    this.item = item
    this.made = made
    this.qty = qty
today = 3
shelf = 2
$Batch.expired = today - $Batch.made > shelf
stock = Batch.map(batch -> batch.qty).reduce((total, qty) -> total + qty, 0)
def discard():
    Batch.removeWhere(batch -> batch.expired)
Batch("milk", 0, 4)
Batch("bread", 2, 6)
Batch("cheese", 1, 3)
discard()
assert([Batch.length, stock], [2, 9])
today = 5
Batch("eggs", 5, 12)
discard()
[Batch.map(batch -> batch.item), stock]
# return: [["eggs"],12]
```

- `discard()` removes every batch past its shelf life with
  `Batch.removeWhere(batch -> batch.expired)`. The class-level rule decides
  from today's date which batches are expired, and each one leaves with
  every property it holds, the `expired` that the rule derived among them.
- The stock follows every discard. Once the date moves on, the bread and
  the cheese expire too, so the second discard leaves only the eggs, which
  arrived that day. See [NUC 172](nuc-0172.md) and the
  [root contract](../nucleoid.spec.md#predicate-population-removal).

## Guarded for loops

**Guarded loops keep only the digits of each phone number**

```nuc
home = {raw: "(555) 010-9999"}
work = {raw: "+1 555.0100"}
def clean(phone): phone.digits = ""; for ch of phone.raw if ch in "0123456789": phone.digits += ch
clean(home)
clean(work)
assert: [home.digits, work.digits], ["5550109999", "15550100"]
home.raw = "(555) 123-4567"
assert: home.digits, "5550109999"
clean(home)
home.digits
# return: "5551234567"
```

- `clean(phone)` runs over the characters of a phone record's raw number
  with `for ch of phone.raw if ch in "0123456789"` and appends only the
  digits, skipping the parentheses, spaces, dots, dashes and the plus sign.
  The guard is tested once for each character, as
  `for ch of phone.raw: if ch in "0123456789":` tests it. The records are
  plain objects, since nothing reads a population of them.
- The loop runs once, each time `clean` is called: a later raw number
  leaves `digits` as the loop built it until `clean` runs again. See
  [NUC 174](nuc-0174.md) and the
  [root contract](../nucleoid.spec.md#guarded-for-loops).

## Instances from object entries

**An applicant's record becomes a candidate and then an employee**

```nuc
class Candidate
$Candidate.score = $Candidate.test + $Candidate.talk
class Employee
$Employee.level = $Employee.score > 150 ? "senior" : "junior"
apps = [{name: "Ann" test: 90 talk: 70}, {name: "Bob" test: 60 talk: 50}]
ann = Candidate.from(apps.find(a -> a.test > 80))
hire = Employee.from(ann)
[ann, hire]
# return: [{"id":"ann","name":"Ann","score":160,"talk":70,"test":90},{"id":"hire","level":"senior","name":"Ann","score":160,"talk":70,"test":90}]
```

- `Candidate.from(...)` creates a candidate from the entries of the
  application that `find` picks, and the class-level rule adds its
  `score`. `Employee.from(ann)` then creates an employee from the
  candidate's entries, its `name`, `test`, `talk` and derived `score`, but
  not its `id`, so the employee takes its own name, `hire`, and its class's
  rule adds `level`.
- Each call creates what the constructor call with those entries as named
  arguments creates, such as
  `Employee(name="Ann", test=90, talk=70, score=160)`. See
  [NUC 218](nuc-0218.md) and the
  [root contract](../nucleoid.spec.md#instances-from-object-entries).

## Population find-or-create

**Posts share the tag that names their topic and each tag counts its posts**

```nuc
class Tag
class Post
$Post.tag = Tag.findOrCreate({word: $Post.topic})
$Tag.posts = Post.count(p -> p.tag == $Tag)
Post(topic="home cooking")
Post(topic="road trips").topic = "home cooking"
Tag.map(t -> [t.word, t.posts])
# return: [["home cooking",2],["road trips",0]]
```

- `Tag.findOrCreate({word: $Post.topic})` gives each post the tag whose
  `word` is its topic and creates that tag the first time the topic
  appears, so the posts of one topic share one tag, which counts them.
- The second post starts under `road trips`, which creates that tag, and
  moves to `home cooking`, whose tag it finds. The tag it left stays, with
  no posts. See [NUC 227](nuc-0227.md) and the
  [root contract](../nucleoid.spec.md#population-find-or-create).

## Comma-free named arguments

**Named arguments keep a reading list without commas**

```nuc
class Book
dune = Book(pages=412 read=100)
left = Book.sum(book -> book.pages - book.read)
assert: left, 312
dune.read = 412
Book(pages=320 read=20)
left
# return: 300
```

- Each book takes its length and the pages read so far as two named
  arguments separated by a space alone: `Book(pages=320 read=20)` means
  exactly `Book(pages=320, read=20)`, and the labels become the instance's
  properties, as they do with commas.
- `left` adds up the pages still to read over the population and follows
  every change: finishing Dune takes its 312 pages off, and the next book
  adds its own 300. See [NUC 175](nuc-0175.md) and the
  [root contract](../nucleoid.spec.md#comma-free-named-arguments).

## Semicolon-separated argument rows

**Argument rows find several letters in a word at once**

```nuc
word = "abc"
spots = word.indexOf("c"; "a")
assert: spots, [2, 0]
word = "ca"
spots
# return: [0,1]
```

- `word.indexOf("c"; "a")` calls the method once per row and gives the list
  of the results, exactly as `[word.indexOf("c"), word.indexOf("a")]` does.
- `spots` is a declaration, so it follows the word: when the word changes,
  both positions are read again. See [NUC 229](nuc-0229.md) and the
  [root contract](../nucleoid.spec.md#semicolon-separated-argument-rows).

## Transitive property paths

**Transitive paths list the stations a trip reaches, nearest first**

```nuc
class Station
dock = Station()
mill = Station()
port = Station(links=[mill, dock])
park = Station(links=[port])
mill.links = [park]
trip = park.links+
assert: trip, [port, mill, dock, park]
port.links = [mill]
trip.length
# return: 3
```

- `park.links+` follows the links from the park one station at a time: the
  port first, then the mill and the dock that the port links to, and last
  the park itself, which the mill links back to. Each station is listed
  once, in the order it is first reached, so the walk ends although the
  line goes round in a loop.
- `trip` is live: once the port no longer links to the dock, the dock drops
  out and the trip reaches three stations. See [NUC 179](nuc-0179.md) and
  the [root contract](../nucleoid.spec.md#transitive-property-paths).

## Multi-property transitive paths

**Multi-property paths list the stops a trip reaches by train, bus or ferry, nearest first**

```nuc
class Stop
isle = Stop()
pier = Stop(ferry=isle)
zoo = Stop()
mall = Stop(bus=pier)
park = Stop(trains=[mall], bus=zoo)
mall.trains = [park]
trip = park.(trains, bus, ferry)+
assert: trip, [mall, zoo, park, pier, isle]
mall.bus = null
trip.length
# return: 3
```

- `park.(trains, bus, ferry)+` follows trains, buses and ferries from the
  park one stop at a time, trying them in that order at every stop: the
  mall and the zoo first, then the park, which the mall's train leads back
  to, and the pier, which the mall's bus reaches, and last the isle, which
  the pier's ferry reaches. Each stop is listed once, in the order it is
  first reached, so the walk ends although the trains go back and forth.
- `trip` is live: once the mall has no bus, the pier and the isle drop out,
  and the trip reaches three stops. See [NUC 226](nuc-0226.md) and the
  [root contract](../nucleoid.spec.md#multi-property-transitive-paths).

## Multi-axis subscripts

**Multi-axis subscripts cut a picture into tiles**

```nuc
picture = [[1, 2, 3, 4], [5, 6, 7, 8]]
tiles = [0, 2].map(c -> picture[:, c:c + 2])
assert: tiles, [[[1, 2], [5, 6]], [[3, 4], [7, 8]]]
picture.push([9, 0, 1, 2])
tiles
# return: [[[1,2],[5,6],[9,0]],[[3,4],[7,8],[1,2]]]
```

- `picture[:, c:c + 2]` keeps every row of the picture and, from each row,
  the two pixels that start at column `c`, so each tile is a strip two
  pixels wide. The callback's parameter `c` chooses the strip, which a
  nested callback such as `picture.map(row -> row[c:c + 2])` cannot read.
- `tiles` is live: a third row of pixels adds a row to both tiles. See
  [NUC 180](nuc-0180.md) and the
  [root contract](../nucleoid.spec.md#multi-axis-subscripts).

## Destructured list parameters

**Destructured list parameters multiply complex numbers**

```nuc
def times([a, b], [c, d]) => [a * c - b * d, a * d + b * c]
i = [0, 1]
assert: times(i, i), [-1, 0]
times([1, 2], [3, 4])
# return: [-5,10]
```

- A complex number `a + bi` is the pair `[a, b]`, and `times` names the
  parts of both of its arguments with two list patterns. Each name reads
  the item at its position, so the product is written as the formula
  `(ac - bd) + (ad + bc)i` reads, without `p[0]` or `q[1]`.
- `times(i, i)` squares the imaginary unit to `-1`. See
  [NUC 182](nuc-0182.md) and the
  [root contract](../nucleoid.spec.md#destructured-list-parameters).

## Kotlin aggregate method aliases

**Kotlin aggregate names keep the stock of every shelf live**

```nuc
class Shelf
$Shelf.stock = $Shelf.bins.sumOf(b -> b.qty)
$Shelf.fullest = $Shelf.bins.maxOf(b -> b.qty)
$Shelf.emptiest = $Shelf.bins.minOf(b -> b.qty)
top = Shelf(bins=[{qty: 4}, {qty: 9}])
assert: [top.stock, top.fullest, top.emptiest], [13, 9, 4]
top.bins.push({qty: 1})
[top.stock, top.fullest, top.emptiest]
# return: [14,9,1]
```

- `sumOf`, `maxOf` and `minOf` are Kotlin's names for `sum`, `max` and
  `min`. Each class-level rule totals or bounds a shelf's own bins, so every
  shelf keeps its stock and its fullest and emptiest bin.
- The rules follow each shelf's bins: a third bin of one item raises the
  stock to 14 and becomes the emptiest. See [NUC 183](nuc-0183.md) and the
  [root contract](../nucleoid.spec.md#kotlin-aggregate-method-aliases).

## List and population chunks

**Chunks mirror every row of a flattened grid**

```nuc
cells = [1, 2, 0, 0, 3, 4]
mirror = cells.chunk(3).map(r -> r.reverse())
assert: mirror, [[0, 2, 1], [4, 3, 0]]
cells.push(5, 0, 0)
mirror
# return: [[0,2,1],[4,3,0],[0,0,5]]
```

- A grid is often kept flat, its cells read row by row, as ARC grids are
  flattened and rebuilt. `cells.chunk(3)` rebuilds the rows of a grid three
  cells wide, and `r.reverse()` mirrors each row from left to right.
- `mirror` is live: three more cells add a third mirrored row. See
  [NUC 184](nuc-0184.md) and the
  [root contract](../nucleoid.spec.md#list-and-population-chunks).

## Swift boundary and predicate method aliases

**Swift method names keep every order's express and shipping state live**

```nuc
class Order
$Order.express = $Order.code.hasPrefix("EX-")
$Order.shipped = $Order.parcels.allSatisfy(p -> p.sent)
a = Order(code="EX-7", parcels=[{sent: true}, {sent: false}])
b = Order(code="ST-9", parcels=[])
assert: [a.express, a.shipped, b.express, b.shipped], [true, false, false, true]
a.parcels.pop()
[a.shipped, b.shipped]
# return: [true,true]
```

- `hasPrefix` and `allSatisfy` are Swift's names for `startsWith` and
  `every`. Each class-level rule reads an order's own code and parcels, so
  every order keeps its express flag and its shipping state.
- An order without parcels is shipped, since an empty list satisfies
  `allSatisfy` as it satisfies `every`. Popping the unsent parcel ships the
  first order too. See [NUC 186](nuc-0186.md) and the
  [root contract](../nucleoid.spec.md#swift-boundary-and-predicate-method-aliases).

## Implicit targets in class-level conditionals

**Implicit targets keep every item's reorder state**

```nuc
class Item
restock = 20
if $Item.low:
    .status is low
    .order = restock
    .supplier = "acme"
    .priority is 1
    .label = "reorder"
i = Item()
assert: [i.status, i.order], [undefined, undefined]
i.low = true
assert: [i.status, i.order, i.supplier, i.priority, i.label], ["low", 20, "acme", 1, "reorder"]
restock = 30
i.order
# return: 30
```

- One condition states the rule of every item that runs low: its status,
  order size, supplier, priority and label. The condition `$Item.low`
  names the class, so each line of the suite begins with a dot.
- The suite is a class-level rule: it reaches each item once it runs low,
  and its order follows `restock`. See [NUC 188](nuc-0188.md) and the
  [root contract](../nucleoid.spec.md#implicit-targets-in-class-level-conditionals).

## None quantifiers

**None quantifiers keep the rooms without a loud guest**

```nuc
class Room
class Guest
den = Room()
loft = Room()
ben = Guest(room=den, loud=true)
kim = Guest(room=loft, late=true)
calm = Room.filter(r -> none g in Guest: g.room == r && g.loud)
settled = none g in Guest: g.loud && g.late
assert: [calm, settled], [[loft], true]
kim.loud = true
assert: [calm, settled], [[], false]
ben.loud = false
calm
# return: [{"id":"den"}]
```

- `calm` keeps the rooms in which no guest is loud: the quantifier in the
  lambda reads the lambda's parameter `r` in place. `settled` holds while no
  loud guest is also late.
- Both follow every change: Kim turning loud empties `calm` and breaks
  `settled`, and Ben quieting down brings the den back. See
  [NUC 189](nuc-0189.md) and the
  [root contract](../nucleoid.spec.md#none-quantifiers).

## Uniqueness quantifiers

**Uniqueness quantifiers keep exactly one goalkeeper on the pitch**

```nuc
class Player
ana = Player(keeper=true, on=true)
bo = Player(on=true)
ready = one p in Player: p.keeper && p.on
assert: ready, true
bo.keeper = true
assert: ready, false
ana.on = false
assert: ready, true
bo.on = false
ready
# return: false
```

- `ready` holds while exactly one player on the pitch keeps goal: Ana at
  first, and Bo taking the gloves too breaks the claim.
- It follows every change: Ana leaving the pitch leaves Bo as the one
  keeper, and Bo leaving too empties the goal. See [NUC 245](nuc-0245.md)
  and the [root contract](../nucleoid.spec.md#uniqueness-quantifiers).

## List transposition

**Transposition drops the empty columns of a sprite**

```nuc
sprite = [[0, 1, 0, 2, 3], [0, 4, 0, 0, 5], [0, 6, 0, 7, 0]]
shape = sprite.transpose().filter(c -> c.sum()).transpose()
assert: shape, [[1, 2, 3], [4, 0, 5], [6, 7, 0]]
sprite.push([8, 0, 0, 0, 0])
shape
# return: [[0,1,2,3],[0,4,0,5],[0,6,7,0],[8,0,0,0]]
```

- A sprite is a grid of colors with `0` as its background, as ARC grids
  are. `sprite.transpose()` lists its columns, `filter(c -> c.sum())` keeps
  those that hold a color, since no color is negative, and the second
  `transpose()` turns the kept columns back into rows.
- `shape` is live: the new bottom row colors the first column, so the shape
  keeps that column too. See [NUC 190](nuc-0190.md) and the
  [root contract](../nucleoid.spec.md#list-transposition).

## List and population windows

**Windows keep the average of every three laps live**

```nuc
class Lap
a = Lap(time=62)
b = Lap(time=58)
c = Lap(time=60)
stints = Lap.windows(3)
assert: stints, [[a, b, c]]
Lap(time=56)
stints.map(s -> s.average(l -> l.time))
# return: [60,58]
```

- `Lap.windows(3)` reads the laps of the class in population order, three
  at a time, so every stint holds three consecutive laps, the instances
  themselves.
- `stints` follows the population: the fourth lap adds the stint of the last
  three laps, and `s.average(l -> l.time)` gives each stint's mean lap time.
  See [NUC 192](nuc-0192.md) and the
  [root contract](../nucleoid.spec.md#list-and-population-windows).

## List copy method aliases

**Copies of a class list share its instances and follow new ones**

```nuc
class Task
a = Task(title="ship", done=false)
b = Task(title="test", done=false)
board = Task.toList()
board[0].done = true
assert: [a.done, board.length], [true, 2]
Task(title="docs", done=false)
board.map(t -> t.title)
# return: ["ship","test","docs"]
```

- `Task.toList()` copies the instance list of `Task` in population order.
  The copy holds the instances themselves, so marking `board[0]` done marks
  the task `a`.
- `board` is a declaration, so it follows the population: the new task
  joins it. See [NUC 193](nuc-0193.md) and the
  [root contract](../nucleoid.spec.md#list-copy-method-aliases).

## Ruby enumerable method aliases

**Ruby names keep a support queue's oldest and newest tickets and its first urgent one live**

```nuc
tickets = [{id: 7, age: 3, urgent: false}, {id: 8, age: 9, urgent: true}, {id: 9, age: 5, urgent: true}]
oldest = tickets.max_by(t -> t.age).id
newest = tickets.min_by(t -> t.age).id
urgent = tickets.detect(t -> t.urgent).id
place = tickets.find_index(t -> t.urgent)
assert: [oldest, newest, urgent, place], [8, 7, 8, 1]
tickets.shift()
[oldest, newest, urgent, place]
# return: [8,9,8,0]
```

- `max_by` and `min_by` keep the tickets with the largest and the smallest
  age, `detect` keeps the first urgent ticket and `find_index` gives its
  position.
- All four are declarations, so closing the first ticket with `shift()`
  derives them again: ticket 9 becomes the newest, and the first urgent
  ticket moves to position 0. See [NUC 220](nuc-0220.md) and the
  [root contract](../nucleoid.spec.md#ruby-enumerable-method-aliases).

## Character list method aliases

**Character lists keep a board's cells and wall counts live as rows arrive**

```nuc
rows = ["#..", ".#."]
board = rows.map(r -> r.toCharArray())
walls = board.map(cells -> cells.count(c -> c == "#"))
assert: [board, walls], [[["#", ".", "."], [".", "#", "."]], [1, 1]]
rows.push("##.")
[board[2], walls]
# return: [["#","#","."],[1,1,2]]
```

- `toCharArray()` turns each text row into a list of its cells, as
  `r.split("")` does, so `count` can count the walls of each row.
- `board` and `walls` are declarations, so the pushed row joins both: its
  cells become `board[2]` and its two walls the last count. See
  [NUC 225](nuc-0225.md) and the
  [root contract](../nucleoid.spec.md#character-list-method-aliases).

## C# LINQ query method aliases

**LINQ names keep a fleet's free trucks and its lightest load live**

```nuc
class Truck
Truck(load=8, free=false)
Truck(load=3, free=true)
Truck(load=5, free=true)
spare = Truck.Where(t => t.free).Count()
assert: [spare, Truck.Min(t => t.load), Truck.First(t => t.free).load], [2, 3, 3]
Truck(load=1, free=true)
[spare, Truck.Min(t => t.load), Truck.All(t => t.load < 8)]
# return: [3,1,false]
```

- `Truck.Where(t => t.free)` lists the free trucks in population order, and
  `Count()` without arguments counts them, as `size()` does; with a
  predicate, `Count(f)` is `count(f)`.
- `spare` is a declaration, so the new free truck joins it, and the lightest
  load drops to 1. See [NUC 212](nuc-0212.md) and the
  [root contract](../nucleoid.spec.md#c-linq-query-method-aliases).

## C# List method aliases

**C# List names keep a hotel's free rooms live and book the last one**

```nuc
class Room
Room(number=101, free=false)
Room(number=102, free=true)
Room(number=103, free=true)
vacant = Room.FindAll(r => r.free).ConvertAll(r => r.number)
assert: [vacant, Room.TrueForAll(r => r.free), Room.Find(r => r.free).number], [[102, 103], false, 102]
Room.FindLast(r => r.free).free = false
Room(number=104, free=true)
[vacant, Room.FindLastIndex(r => !r.free)]
# return: [[102,104],2]
```

- `Room.FindAll(r => r.free)` lists the free rooms in population order, and
  `ConvertAll(r => r.number)` takes their numbers, as `filter` and `map` do.
  `Find` and `FindLast` give the first and the last free room, and
  `FindLastIndex` the position of the last room that is not free.
- `vacant` is a declaration, so booking room 103 drops it and the new room
  104 joins it. See [NUC 213](nuc-0213.md) and the
  [root contract](../nucleoid.spec.md#c-list-method-aliases).

## Kotlin list method aliases

**Kotlin list names keep a print queue's first big job and the documents before it live**

```nuc
class Print
Print(doc="cv", pages=2)
Print(doc="memo", pages=1)
Print(doc="atlas", pages=40)
Print(doc="map", pages=12)
big = Print.indexOfFirst(p -> p.pages > 10)
before = Print.map(p -> p.doc).subList(0, big).joinToString(", ")
assert: [big, before, Print.indexOfLast(p -> p.pages > 10)], [2, "cv, memo", 3]
Print.find(p -> p.doc == "memo").pages = 30
[big, before]
# return: [1,"cv"]
```

- `Print.indexOfFirst(p -> p.pages > 10)` finds the position of the first
  big print job in population order, as `findIndex` does, and
  `indexOfLast` the position of the last one. `subList(0, big)` takes the
  documents queued before it, as `slice` does, and `joinToString(", ")`
  joins their names, as `join` does.
- `big` and `before` are declarations, so the memo, grown to 30 pages,
  becomes the first big job and leaves only the CV before it. See
  [NUC 214](nuc-0214.md) and the
  [root contract](../nucleoid.spec.md#kotlin-list-method-aliases).

## String conversion method aliases

**Conversion names keep a board of meter readings and their digit counts live**

```nuc
class Meter
$Meter.text = $Meter.reading.toString()
$Meter.digits = $Meter.reading.to_string().length
a = Meter(reading=4711)
b = Meter(reading=93)
board = Meter.map(m -> m.text).ToString()
assert: [a.text, b.digits, board], ["4711", 2, "4711,93"]
b.reading = 128934
[board, b.digits]
# return: ["4711,128934",6]
```

- `$Meter.reading.toString()` gives each reading's text, and
  `to_string().length` counts its digits. `Meter.map(m -> m.text)` lists the
  readings' texts, and `ToString()` writes them separated by commas, as
  `String` does.
- The class-level rules and `board` are declarations, so the new reading of
  meter `b` converts, counts and joins again. See [NUC 219](nuc-0219.md) and
  the [root contract](../nucleoid.spec.md#string-conversion-method-aliases).

## Indexed repeat loops

**An indexed repeat loop pairs each closing bracket with its opening one**

```nuc
def pairs(text):
    open = []
    out = []
    repeat text.length as k: text[k] == "(" ? open.push(k) : out.push([open.pop(), k])
    return out
assert: pairs("(()())"), [[1, 2], [3, 4], [0, 5]]
pairs("()()")
# return: [[0,1],[2,3]]
```

- `repeat text.length as k:` visits every position of the text, with `k`
  counting from `0`. An opening bracket pushes its position on `open`, and a
  closing one pairs the latest open position with its own.
- The body runs in the scope of `pairs` with no frame of its own, so it
  reads and changes the locals `open` and `out` directly. See
  [NUC 195](nuc-0195.md) and the
  [root contract](../nucleoid.spec.md#indexed-repeat-loops).

## Count descriptions

**Count descriptions tally the votes of every candidate**

```nuc
class Candidate
class Ballot
ana = Candidate()
bo = Candidate()
Ballot(pick=ana)
Ballot(pick=bo)
late = Ballot(pick=ana)
tally = Candidate.map(c -> count b in Ballot: b.pick == c)
assert: tally, [2, 1]
late.pick = bo
assert: tally, [1, 2]
Candidate()
tally
# return: [1,2,0]
```

- Each candidate gets the number of ballots that pick it, in the order the
  candidates were created. The description reads the callback's parameter
  `c` in place, which a nested callback cannot:
  `Ballot.count(b -> b.pick == c)` there raises
  `ReferenceError("c is not defined")`.
- `tally` follows every change: a changed pick moves a vote, and a new
  candidate that no ballot picks counts `0`. See [NUC 235](nuc-0235.md) and
  the [root contract](../nucleoid.spec.md#count-descriptions).

## List and population repetition

**Repeat keeps the turn order of every round live**

```nuc
class Player
ann = Player(name="ann")
ben = Player(name="ben")
rounds = 2
turns = Player.repeat(rounds)
assert: turns, [ann, ben, ann, ben]
Player(name="cy")
rounds = 3
turns.map(p -> p.name)
# return: ["ann","ben","cy","ann","ben","cy","ann","ben","cy"]
```

- `Player.repeat(rounds)` lists the players of the class in population
  order, once for every round, so each turn holds a player instance itself.
- `turns` follows the population and the count: the new player joins every
  round, and the third round adds a pass through all three. See
  [NUC 197](nuc-0197.md) and the
  [root contract](../nucleoid.spec.md#list-and-population-repetition).

## Definite descriptions

**Definite descriptions find the one guest of every room**

```nuc
class Room
class Guest
den = Room()
loft = Room()
ben = Guest(room=den)
kim = Guest(room=loft)
solo = Room.map(r -> the g in Guest: g.room == r)
assert: solo, [ben, kim]
Guest(room=den)
assert: solo, [null, kim]
kim.room = den
solo
# return: [null,null]
```

- `Room.map(r -> the g in Guest: g.room == r)` lists, room by room, the one
  guest who stays there, or `null` for a room with no guest or with
  several. The description reads the callback's parameter `r` in place.
- `solo` follows the guests: a second guest in the den makes its entry
  `null`, and moving `kim` to the den leaves the loft without one. See
  [NUC 198](nuc-0198.md) and the
  [root contract](../nucleoid.spec.md#definite-descriptions).

## Counting quantifiers

**Counting quantifiers keep every room within its beds**

```nuc
class Room
class Guest
den = Room(beds=1)
suite = Room(beds=2)
Guest(room=den)
kim = Guest(room=den)
Guest(room=suite)
fits = all r in Room: at most r.beds g in Guest: g.room == r
assert: fits, false
kim.room = suite
assert: fits, true
suite.beds = 1
fits
# return: false
```

- `fits` holds when no room has more guests than beds. Each room's count is
  its own `r.beds`, read through the binder of the enclosing `all`, and the
  condition reads that binder too, so one declaration states the rule for
  every room.
- The rule follows every change: two guests in the den's one bed break it,
  moving Kim to the suite mends it, and taking a bed out of the suite breaks
  it again. See [NUC 176](nuc-0176.md) and the
  [root contract](../nucleoid.spec.md#counting-quantifiers).

## Percentage quantifiers

**Percentage quantifiers find the regions with a small share of the sales**

```nuc
class Region
class Sale
north = Region()
south = Region()
west = Region()
Sale(region=north)
Sale(region=north)
Sale(region=south)
minor = Region.filter(r -> at most 40% s in Sale: s.region == r)
assert: minor, [south, west]
Sale(region=south)
assert: minor, [west]
Sale(region=west)
minor.length
# return: 3
```

- `minor` lists the regions that make at most 40% of the sales. The
  quantifier reads the callback's parameter `r` in place, and a region
  without sales has none of them, 0%.
- The list follows every sale: a second sale in the south gives it half of
  the four sales and drops it, and a sale in the west lowers the north and
  the south to two of five, exactly 40%, so every region is listed. See
  [NUC 217](nuc-0217.md) and the
  [root contract](../nucleoid.spec.md#percentage-quantifiers).

## Semicolon-separated list rows

**Semicolon rows draw a live image of every shape**

```nuc
class Shape
Shape(c=4)
bar = Shape(c=6)
images = Shape.map(s -> [0, s.c; s.c, 0])
assert: images[0], [[0, 4], [4, 0]]
bar.c = 2
images[1]
# return: [[0,2],[2,0]]
```

- Each shape's image is a two-by-two grid written row by row: the callback
  `s -> [0, s.c; s.c, 0]` builds the rows `[0, s.c]` and `[s.c, 0]`, which
  put the shape's color on the anti-diagonal.
- `images` maps over the population, so it follows every change: recoloring
  `bar` redraws its image. See [NUC 199](nuc-0199.md) and the
  [root contract](../nucleoid.spec.md#semicolon-separated-list-rows).

## First and last descriptions

**First descriptions give every parcel the first van with room for it**

```nuc
class Van
class Parcel
small = Van(room=2)
big = Van(room=9)
Parcel(size=1)
Parcel(size=5)
plan = Parcel.map(p -> first v in Van: v.room >= p.size)
assert: plan, [small, big]
small.room = 6
assert: plan, [small, small]
Parcel(size=12)
plan
# return: [{"id":"small","room":6},{"id":"small","room":6},null]
```

- Each parcel gets the first van, in the order the vans were created, with
  room for it. The description reads the callback's parameter `p` in place,
  which a nested callback cannot: `Van.find(v -> v.room >= p.size)` there
  raises `ReferenceError("p is not defined")`.
- `plan` follows every change: once `small` has room `6` it takes both
  parcels, and a parcel that no van can hold gets `null`. See
  [NUC 232](nuc-0232.md) and the
  [root contract](../nucleoid.spec.md#first-and-last-descriptions).

## Property picks

**Property picks give every robot a live position**

```nuc
class Robot
$Robot.pos = $Robot.{x, y}
bot = Robot(x=1, y=2, power=80)
assert: bot.pos, {x: 1, y: 2}
bot.x = 4
bot.pos
# return: {"x":4,"y":2}
```

- The class-level rule `$Robot.pos = $Robot.{x, y}` gives every robot a
  `pos` record that holds its `x` and `y` and leaves `power` out.
- Each record follows its own robot: moving `bot` to `x = 4` updates
  `bot.pos`. See [NUC 201](nuc-0201.md) and the
  [root contract](../nucleoid.spec.md#property-picks).

## Plural descriptions

**Plural descriptions check that every desk serves its visitors in order of arrival**

```nuc
class Desk
class Visitor
front = Desk(queue=[])
fair = all d in Desk: (those v in Visitor: v.desk == d) == d.queue
assert: fair, true
ana = Visitor(desk=front)
assert: fair, false
front.queue.push(ana)
assert: fair, true
front.queue = [Visitor(desk=front), ana]
fair
# return: false
```

- `fair` holds when, at every desk, the visitors who chose the desk, in the
  order they arrived, are exactly its queue. The description reads the
  quantifier's binder `d` in place, which a callback cannot:
  `Visitor.filter(v -> v.desk == d)` there raises
  `ReferenceError("d is not defined")`.
- A new visitor makes `fair` false until the queue holds her. The
  description lists the visitors in the order they were created, so a
  queue that puts a later visitor before an earlier one is unfair again.
  See [NUC 228](nuc-0228.md) and the
  [root contract](../nucleoid.spec.md#plural-descriptions).

## Most quantifiers

**Most quantifiers find the party that holds most seats**

```nuc
class Party
class Seat
red = Party()
blue = Party()
Seat(party=red)
Seat(party=blue)
Seat(party=red)
winners = Party.filter(p -> most s in Seat: s.party == p)
assert: winners, [red]
Seat(party=blue)
winners
# return: []
```

- `winners` keeps every party that holds more than half of the seats. The
  most quantifier reads the callback's parameter `p` in place, which a
  callback nested inside the callback cannot:
  `Seat.average(s -> s.party == p)` there raises
  `ReferenceError("p is not defined")`.
- Red holds two of the three seats, so it wins. A fourth seat for blue ties
  the parties at two seats each, and half is not a majority, so no party
  wins. See [NUC 202](nuc-0202.md) and the
  [root contract](../nucleoid.spec.md#most-quantifiers).

## List and population rotation

**RotateRight reads a ring of sensors from a chosen start**

```nuc
class Sensor
Sensor(level=3)
Sensor(level=5)
Sensor(level=8)
start = 1
readings = Sensor.rotateRight(start).map(s -> s.level)
assert: readings, [8, 3, 5]
Sensor(level=1)
readings
# return: [1,3,5,8]
```

- `Sensor.rotateRight(start)` reads the sensors of the class in population
  order and turns them towards the back: a start of `1` moves the last
  sensor to the front, and `map` lists their levels.
- `readings` follows the population: once a fourth sensor joins, it is the
  last one and leads the ring. See [NUC 211](nuc-0211.md) and the
  [root contract](../nucleoid.spec.md#list-and-population-rotation).

## Guarded quantifiers

**Guarded quantifiers find the teams whose every starter is fit**

```nuc
class Team
class Player
red = Team()
blue = Team()
Player(team=red, starter=true, fit=true)
Player(team=red, starter=false, fit=false)
Player(team=blue, starter=true, fit=false)
ready = Team.filter(t -> all p in Player if p.team == t and p.starter: p.fit)
assert: ready, [red]
gray = Team()
assert: ready, [red, gray]
Player(team=gray, starter=true, fit=false)
ready
# return: [{"id":"red"}]
```

- `ready` keeps every team whose starters are all fit. The guard
  `p.team == t and p.starter` restricts the quantifier to the team's
  starters, and it reads the callback's parameter `t` in place, as a
  quantifier's condition does.
- Red's only starter is fit, and its unfit bench player fails the guard, so
  red is ready; blue's starter is not fit. A new team, `gray`, has no
  starters, so no member passes the guard and `all` holds: gray is ready
  until an unfit starter joins it. See [NUC 206](nuc-0206.md) and the
  [root contract](../nucleoid.spec.md#guarded-quantifiers).

## List and population leading runs

**DropWhile keeps the tasks waiting behind a blocked task live**

```nuc
class Task
Task(ready=true, hours=2)
stuck = Task(ready=false, hours=3)
Task(ready=true, hours=1)
waiting = Task.dropWhile(t -> t.ready).map(t -> t.hours)
assert: waiting, [3, 1]
stuck.ready = true
waiting
# return: []
```

- `Task.dropWhile(t -> t.ready)` reads the tasks of the class in population
  order and skips the leading ready ones; every task from the first blocked
  one on still waits, ready or not, and `map` lists their hours.
- `waiting` follows the tasks: once the blocked task is ready, every task is
  ready and nothing waits. See [NUC 209](nuc-0209.md) and the
  [root contract](../nucleoid.spec.md#list-and-population-leading-runs).

## Quantifier binder groups

**Binder groups find the teams whose members can work every shift**

```nuc
class Shift
class Team
Shift(start=8, end=12)
late = Shift(start=14, end=18)
red = Team(members=[{start: 8, end: 18}, {start: 6, end: 20}])
blue = Team(members=[{start: 8, end: 16}])
ready = Team.filter(t -> all m in t.members, s in Shift: m.start <= s.start and s.end <= m.end)
assert: ready, [red]
late.end = 16
assert: ready, [red, blue]
blue.members.push({start: 9, end: 20})
ready.length
# return: 1
```

- `ready` keeps every team each of whose members can work every shift: one
  `all` binds a member of the team and a shift, and the member's hours
  must cover the shift's. The first group's collection reads the
  callback's parameter `t` in place.
- Red's members both cover both shifts; blue's only member leaves at `16`,
  before the late shift ends at `18`. Ending the late shift at `16` makes
  blue ready too, until a member who starts at `9`, after the early shift
  starts, joins it. See [NUC 207](nuc-0207.md) and the
  [root contract](../nucleoid.spec.md#quantifier-binder-groups).

## List and population running sums

**Cumsum keeps the crates loaded after every delivery live**

```nuc
class Delivery
Delivery(crates=4)
Delivery(crates=6)
loaded = Delivery.cumsum(d -> d.crates)
assert: loaded, [4, 10]
Delivery(crates=5)
loaded.findIndex(t -> t >= 12)
# return: 2
```

- `Delivery.cumsum(d -> d.crates)` reads the deliveries of the class in
  population order and lists the crates loaded after each one, the running
  totals of their crates.
- `loaded` follows the population: the third delivery adds the total `15`,
  and `findIndex` finds the first delivery after which twelve crates are
  aboard. See [NUC 208](nuc-0208.md) and the
  [root contract](../nucleoid.spec.md#list-and-population-running-sums).

## Throw expressions

**Throw expressions keep empty shifts out of the hours total**

```nuc
class Shift
day = Shift(hours=8)
total = Shift.sum(s -> s.hours or throw "empty shift")
try: day.hours = 0 catch: assert: [error, total], ["empty shift", 8]
Shift(hours=4)
total
# return: 12
```

- `Shift.sum` adds up the hours of every shift through its callback, and
  `or throw` rejects a shift without any. Emptying `day` throws inside the
  callback, so the change rolls back and `total` keeps `8`, while a new
  four-hour shift joins the total.
- A class-level `if !$Shift.hours: throw "empty shift"` beside
  `total = Shift.sum(.hours)` would say the same in a statement of its own.
  See [NUC 200](nuc-0200.md) and the
  [root contract](../nucleoid.spec.md#throw-expressions).

## Comma-separated assignment values

**Comma-separated assignment values keep a delivery route's stops live**

```nuc
class Stop
depot = Stop(open=8)
shop = Stop(open=10)
route = depot, shop, depot
assert: route.length, 3
shop.open = 9
route
# return: [{"id":"depot","open":8},{"id":"shop","open":9},{"id":"depot","open":8}]
```

- `route` lists the stops of a round trip after `=`, separated by commas,
  and the depot stands at both ends. The list holds the stops themselves,
  not copies, so the shop opening an hour earlier shows in the route.
- The bracketed `route = [depot, shop, depot]` says the same with two more
  tokens. See [NUC 230](nuc-0230.md) and the
  [root contract](../nucleoid.spec.md#comma-separated-assignment-values).

## Comma-separated return values

**Comma-separated return values report a transfer that would empty a bin**

```nuc
class Bin
if $Bin.stock < 0: throw "empty bin"
a = Bin(stock=5)
b = Bin(stock=0)
def move(): try: return true, [a.stock -= 3, b.stock += 3] catch: return false, error
assert: move(), [true, [2, 3]]
assert: move(), [false, "empty bin"]
return a.stock, b.stock
# return: [2,3]
```

- `move` transfers three crates from `a` to `b` and returns two values:
  `true` and the new stocks, or `false` and the error the transfer raised.
  Each `return` lists them after the keyword, and the caller receives one
  list.
- The first transfer leaves `[2, 3]`. The second would leave `a` at `-1`,
  so the class-level rule throws, the whole transfer rolls back, `b` keeps
  its three crates and `move` reports the error. The program ends with a
  top-level `return` of both stocks. See [NUC 210](nuc-0210.md) and the
  [root contract](../nucleoid.spec.md#comma-separated-return-values).

## All-distinct quantifiers

**All-distinct quantifiers keep tags unique whatever their case**

```nuc
tags = ["Rust", "go", "GO"]
clean = every distinct t in tags: t.toLowerCase()
assert: clean, false
tags.pop()
assert: clean, true
tags.push("rust")
clean
# return: false
```

- `every distinct t in tags: t.toLowerCase()` keys every tag by its
  lower-case spelling, so `go` and `GO` count as the same tag. `every`
  spells `all` here, as it does in every quantifier.
- `clean` follows the list: popping `GO` leaves every tag unique, and
  pushing `rust` repeats `Rust`. See [NUC 204](nuc-0204.md) and the
  [root contract](../nucleoid.spec.md#all-distinct-quantifiers).

## F-strings and string templates

**F-strings and string templates keep a weather report live**

```nuc
city = "Oslo"
temp = -3
report = f"{city}: {temp} C"
alert = "Frost in $city at ${temp} C"
assert: report, "Oslo: -3 C"
temp = -5
assert: alert, "Frost in Oslo at -5 C"
report
# return: "Oslo: -5 C"
```

- `report` is an f-string and `alert` a string template: `{temp}` and
  `${temp}` interpolate the temperature, and `$city` the name of the city.
- Both follow every change of the values they read, as template literals
  do: the colder reading reaches the report and the alert at once. See
  [NUC 177](nuc-0177.md) and the
  [root contract](../nucleoid.spec.md#f-strings-and-string-templates).

## All-equal quantifiers

**All-equal quantifiers keep the one-color rows of a grid live**

```nuc
grid = [[3, 3, 3], [3, 0, 3]]
solid = grid.filter(row -> every equal c in row: c)
assert: solid, [[3, 3, 3]]
grid.push([0, 0, 0])
assert: solid.length, 2
grid.shift()
solid
# return: [[0,0,0]]
```

- `every equal c in row: c` holds for a row whose cells all show one
  color, so the filter keeps `[3, 3, 3]` and drops `[3, 0, 3]`. `every`
  spells `all` here, as it does in every quantifier.
- `solid` follows the grid: a pushed row of zeros joins it, and shifting
  the first row away leaves only the zeros. See [NUC 250](nuc-0250.md)
  and the [root contract](../nucleoid.spec.md#all-equal-quantifiers).

## Consecutive quantifiers

**Consecutive quantifiers find the ridges that rise to a summit**

```nuc
class Ridge
north = Ridge(heights=[2, 5, 3])
east = Ridge(heights=[1, 2, 4])
summits = Ridge.filter(r -> any consecutive a, b, c in r.heights: b > a and b > c)
assert: summits, [north]
east.heights.push(3)
assert: summits, [north, east]
north.heights.shift()
summits
# return: [{"heights":[1,2,4,3],"id":"east"}]
```

- `any consecutive a, b, c in r.heights: b > a and b > c` holds for a
  ridge with a height above both of its neighbors: three names bind runs
  of three consecutive heights. `north` rises to `5` and falls to `3`,
  while `east` only climbs until a `3` follows its `4`.
- `summits` follows every ridge: pushing `3` makes `east` a summit, and
  shifting `2` away leaves `north` two heights, too few for a run of
  three. See [NUC 251](nuc-0251.md) and the
  [root contract](../nucleoid.spec.md#consecutive-quantifiers).

## One-sided string trimming

**Saving keeps every snippet's indentation and drops its trailing spaces**

```nuc
class Snippet
hello = Snippet(lines=["def hello(name):  ", "    print(name)   "])
$Snippet.saved = $Snippet.lines.map(line -> line.trimEnd())
assert: hello.saved, ["def hello(name):", "    print(name)"]
hello.lines.push("hello('Ada')  ")
assert: hello.saved[2], "hello('Ada')"
bye = Snippet(lines=["  print('bye') \t"])
bye.saved
# return: ["  print('bye')"]
```

- `line.trimEnd()` drops the spaces and tabs at the end of each line and
  keeps its indentation, which `trim()` would also remove.
- `saved` follows every snippet: pushing a line to `hello` adds its
  trimmed copy, and a new snippet gets its own. See [NUC 253](nuc-0253.md)
  and the
  [root contract](../nucleoid.spec.md#reactive-one-sided-string-trimming).

## Interpolated lists and objects as JSON

**JSON interpolations keep a stock report live**

```nuc
stock = {apples: 3, pears: 0}
report = f"Stock: {stock}"
assert: report, 'Stock: {"apples":3,"pears":0}'
stock.pears = 5
stock.plums = 2
report
# return: "Stock: {\"apples\":3,\"pears\":5,\"plums\":2}"
```

- `{stock}` renders the object as compact JSON, its keys in their own
  order, as JavaScript's `JSON.stringify` writes it.
- The report reads every entry it shows, so a changed count and a new
  fruit reach it at once. See [NUC 178](nuc-0178.md) and the
  [root contract](../nucleoid.spec.md#interpolated-lists-and-objects-as-json).

## Mustache string interpolation

**Mustache interpolations keep a parcel label live**

```nuc
parcel = "P-7"
items = ["pen", "ink"]
label = '{{parcel}}: {{items.length}} items {{items}}'
assert: label, 'P-7: 2 items ["pen","ink"]'
items.push("pad")
parcel = "P-8"
label
# return: "P-8: 3 items [\"pen\",\"ink\",\"pad\"]"
```

- `{{items}}` renders the list as JSON in a plain quoted string, as
  `{items}` would in `f'...'`, and `{{parcel}}` reads the name.
- The label follows both names, so a pushed item and a new parcel number
  reach it at once. See [NUC 187](nuc-0187.md) and the
  [root contract](../nucleoid.spec.md#mustache-string-interpolation).

## Padding method aliases

**Padding aliases keep every order's receipt line aligned**

```nuc
class Order(number, item, total):
    this.number = number
    this.item = item
    this.total = total
$Order.line = String($Order.number).PadLeft(5, "0") + " " + $Order.item.PadRight(8, ".") + String($Order.total).PadLeft(6)
first = Order(17, "tea", 4)
second = Order(204, "honey", 12)
assert([first.line, second.line], ["00017 tea.....     4", "00204 honey...    12"])
first.total = 150
second.item = "marmalade"
receipt = Order.map(order -> order.line)
assert(receipt, ["00017 tea.....   150", "00204 marmalade    12"])
Order(9, "jam", 3)
receipt.length
# return: 3
```

- Each order's class-level rule writes its receipt line with C#'s padding
  names: the order number padded at the start with zeros to five digits,
  the item padded at the end with dots to eight characters, and the total
  right-aligned in six. `$Order.item.PadRight(8, ".")` is
  `$Order.item.padEnd(8, ".")`, and `PadLeft` is `padStart`, so every line
  is what the accepted spelling gives.
- A new total and a renamed item update the line of the order they touch,
  and the receipt follows every order, the one created last included. An
  item that already holds eight characters, such as `"marmalade"`, is not
  padded. See [NUC 157](nuc-0157.md) and the
  [root contract](../nucleoid.spec.md#padding-method-aliases).

## Reactive hypotenuse

**Math.hypot keeps the antennas that serve a moving phone live**

```nuc
class Antenna(name, x, y, reach):
    this.name = name
    this.x = x
    this.y = y
    this.reach = reach
phone = {x: 3, y: 2}
$Antenna.distance = Math.hypot($Antenna.x - phone.x, $Antenna.y - phone.y)
tower = Antenna("tower", 15, 7, 13)
mast = Antenna("mast", -9, -7, 14)
assert([tower.distance, mast.distance], [13, 15])
serving = Antenna.filter(antenna -> antenna.distance <= antenna.reach).map(antenna -> antenna.name)
assert(serving, ["tower"])
phone.y = -2
assert([tower.distance, mast.distance], [15, 13])
assert(serving, ["mast"])
Antenna("relay", 6, 2, 5)
assert(serving, ["mast", "relay"])
serving
# return: ["mast","relay"]
```

- Each antenna's class-level rule measures its distance to the phone,
  `Math.hypot($Antenna.x - phone.x, $Antenna.y - phone.y)`, and an antenna
  serves the phone while that distance is within its reach. The tower's
  distance of exactly 13 is within its reach of 13, because `Math.hypot`
  gives whole distances exactly.
- When the phone moves, every antenna's distance follows, so the tower
  hands the phone over to the mast, and the relay built last joins the
  antennas that serve it. See [NUC 159](nuc-0159.md) and the
  [root contract](../nucleoid.spec.md#reactive-hypotenuse).

## Symmetric difference reasoning selections

**Xor lists what tells two diagnoses apart**

```nuc
temperature = 39
cough = true
white_cells = 12
fever = temperature > 38
flu = fever && cough
infection = fever && white_cells > 11
apart = why flu |> xor(why infection) |> stated
assert(apart.map(step -> step.node), ["cough", "white_cells"])
infection = fever && white_cells > 11 && cough
[apart.map(step -> step.node), infection]
# return: [["white_cells"],true]
```

- `why flu |> xor(why infection)` is what one diagnosis rests on and the
  other does not: the flu's own steps, in their order, then the
  infection's. The fever and the temperature behind both diagnoses are left
  out, and `|> stated` keeps the findings that tell them apart, the cough
  and the white cell count.
- The selection follows the model: once the infection rule also reads the
  cough, the cough supports both diagnoses and only the white cell count
  still tells them apart. See [NUC 139](nuc-0139.md) and the
  [root contract](../nucleoid.spec.md#symmetric-difference-reasoning-selections).

## Negated membership with !in

**Negated membership keeps a support queue's open tickets live**

```nuc
class Ticket(status):
    this.status = status
closed = ["done", "spam"]
$Ticket.open = $Ticket.status !in closed
first = Ticket("new")
second = Ticket("done")
queue = Ticket.filter(ticket -> ticket.open).map(ticket -> ticket.status)
assert(queue, ["new"])
second.status = "reopened"
assert(queue, ["new", "reopened"])
closed.push("new")
assert(queue, ["reopened"])
queue
# return: ["reopened"]
```

- `$Ticket.status !in closed` is Kotlin's spelling of
  `$Ticket.status not in closed`. Each ticket's `open` follows its status and
  the `closed` list, and the queue follows every ticket, so reopening a ticket
  and closing a status both reach it without an imperative walk.
- See [NUC 135](nuc-0135.md) and the
  [root contract](../nucleoid.spec.md#negated-membership-with-in).

## Colon-free number-led object values

**Number led records preserve class rules and rollback**

```nuc
class Gauge
first = Gauge()
second = Gauge()
first.level = 2
second.level = 5
$Gauge.metrics = {bias 1 + $Gauge.level, scale 2}
assert(first.metrics.bias, 3)
assert(second.metrics.bias, 6)
first.level = 7
assert(first.metrics.bias, 8)
assert(second.metrics.bias, 6)
message = ""
try:
    first.level = 9
    first.metrics = {bias 1 + missing, scale 2}
catch error:
    message = error
assert(message, ReferenceError("missing is not defined"))
assert(first.level, 7)
assert(first.metrics.bias, 8)
1
# return: 1
```

- [NUC 168](nuc-0168.md) reuses the complete ordinary value parser
  for each number-led field. Each instance keeps its receiver and live
  dependency; the failing update keeps its whole ReferenceError and rolls
  back both the level and metrics.
- Explicit colons and every successful original whole-input parse remain
  supported. The [root contract](../nucleoid.spec.md#colon-free-number-led-object-values)
  and [reference](README.md#colon-free-number-led-values-nuc-168)
  define the bounded fallback, unchanged key grammar and canonical rendering.

## Isolated reasoning selections

**Isolation observes paths through unselected steps.**

```nuc
start = 1
middle = start + 1
finish = middle + 1
free = 7
detached = model |> except(middle) |> isolated
assert(detached.map(s -> s.node), ["free"])
assert(detached.map(s -> s.holds), [7])
first = model |> except(middle) |> origins
last = model |> except(middle) |> outcomes
assert(first.map(s -> s.node), ["start", "free"])
assert(last.map(s -> s.node), ["finish", "free"])
middle = 2
assert(detached.map(s -> s.node), ["start", "finish", "free"])
1
# return: 1
```

- [NUC 170](nuc-0170.md) uses the two ends of the same original selection.
  Dropping `middle` from the selection does not hide its dependency path.
  Replacing its relationship with the same held value breaks that path
  and refreshes the selection, without replacing any step's record.
- Its [root contract](../nucleoid.spec.md#isolated-steps-of-reasoning-selections)
  and [reference](README.md#isolated-steps-of-reasoning-selections-nuc-170)
  preserve the accepted NUC 128 graph ends, observer cutoffs and live
  subscriptions, including empty results.

## Copyright

Copyright 2020 Nucleoid

This document is licensed under the Apache License, Version 2.0. See
[LICENSE](../LICENSE) for the full text.
