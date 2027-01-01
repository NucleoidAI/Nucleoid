# Nucleoid guide

Nucleoid is a logic language. `=` states a rule that stays in force: when a fact changes, everything that depends on it follows. Write a whole program, one statement a line. There is no output statement. The value of the last line is the result, and the result also lists everything that changed. `[a, b]` returns several values.

## Facts and rules

```nuc
price = 10
quantity = 3
total = price * quantity
start := price
price = 20
```

`total` is `60`, because it follows `price`. `start` is `10`, because `:=` computes a value once and stores it. Use `=` for what always holds and `:=` for an action, such as `quantity := quantity - 1`.

## Classes

```nuc
class Room(this.name, this.temp, this.target = 21)

every Room.heating = .temp < .target

hall = Room("hall", 18)
lab = Room(name="lab", temp=23)
cold = Room.filter(.heating).map(.name)
```

`hall.heating` is `true` and `cold` is `["hall"]`. After `lab.temp = 19`, `cold` is `["hall","lab"]`.

- `class Room(this.name, …)` declares the properties and the constructor in one line. Add `extends Place` to inherit. A default is a number, a text, `true`, `false` or `null`.
- `every Room.heating = …` holds for each room, present and future. A leading dot reads the instance that the rule is about, so it has no meaning outside a rule.
- `Room` is the live list of all rooms, and `Room.remove(hall)` takes one out. An instance gets the name of its variable as `id`: `hall.id` is `"hall"`.
- A property that was never set reads as null, without an error. Check the spelling when a null surprises you.
- A rule that reads a null gives null, even `x == null` and `x or 5`. Only `??` puts a value in its place, in parentheses: `every Room.hot = (.temp ?? 0) > 30`. Questions and constraints can compare with null.

## Links between instances

```nuc
class Task(this.name, this.days, this.needs)

every Task.start = .needs.max(.end) if .needs.length > 0 else 0
every Task.end = .start + .days
every Task.before = .needs+
every Task.holdsUp = Task.filter(t => this in t.before)

design = Task("design", 3, [])
build = Task("build", 5, [design])
docs = Task("docs", 4, [design])
release = Task("release", 1, [build, docs])
```

`release.end` is `9`. After `build.days = 8`, `release.end` is `12`. Give every instance its list, an empty one too, and ask for the length first, because an empty list has no largest item.

`.needs+` follows a link to its end, also around a ring. No recursion and no graph search is needed to find ancestors, descendants, connections or everything else that is reachable: `(release.needs+).map(.name)` is `["build","docs","design"]`. Ask with the instance and not with its name: `design in release.needs+` is `true`. `holdsUp` goes the other way. There, `this` is the instance that the rule is about: `design.holdsUp.length` is `3`.

## Constraints

```nuc
class Account(this.owner, this.balance)

if any Account.balance < 0: throw "overdrawn"

ada = Account("Ada", 100)
bo = Account("Bo", 50)
```

`ada.balance = -5` now fails with `overdrawn`, and nothing from that run is kept. Always write `any` before the class: `if Account.balance < 0` never fires. A constraint can also compare instances:

```nuc
class Booking(this.room, this.from, this.to)

if any a in Booking, b in Booking: a != b and a.room == b.room and a.from < b.to and b.from < a.to: throw "overlap"

Booking("Blue", 9, 11)
Booking("Blue", 11, 12)
```

`Booking("Blue", 10, 12)` now fails with `overlap`. Two changes that only fit together go into one block:

```nuc
ada = 100
bo = 50

if ada + bo != 150: throw "money lost"

together:
    ada := ada - 30
    bo := bo + 30
```

`[ada, bo]` is `[70,80]`.

## Events

```nuc
class Product(this.name, this.stock)

orders = []
debt = 0

when any Product.stock < 10:
    orders.push($Product.name)
    debt += 30

tea = Product("tea", 12)
oil = Product("oil", 4)
```

`orders` is `["oil"]` and `debt` is `30`. After `oil.stock = 3`, `debt` is `30`, because the stock was low before. After `tea.stock = 8`, `orders` is `["oil","tea"]`.

`if` keeps applying: it acts at every change of what it reads. `when` acts once each time its condition turns true, for every instance on its own. Write `if` for what always holds, and `when` for what counts, logs or orders. An event rule stands at the top level, has no `else`, and `$Product` is the instance at hand.

## Questions

```nuc
class Room(this.name, this.temp, this.floor)

Room("hall", 18, 1)
Room("lab", 23, 1)
Room("attic", 27, 2)
```

- Which: `Room.filter(r => r.temp > 20).map(.name)` is `["lab","attic"]`. A comprehension does the same: `[r.name for r in Room if r.temp > 20]` is `["lab","attic"]`.
- The one: `(the r in Room: r.name == "lab").temp` is `23`, and `Room.maxBy(.temp).name` is `"attic"`.
- How many: `Room.length` is `3` and `count r in Room: r.temp > 20` is `2`.
- Whether: `all r in Room: r.temp > 20` is `false`, `any r in Room: r.temp > 25` is `true`, `at least 2 r in Room: r.floor == 1` is `true`. There are also `none`, `exactly 1` and `at most 2`. They nest: `all t in Task: any w in Worker: w.skill == t.skill`. Within a longer expression they stand in parentheses.
- Figures: `Room.sum(.temp)` is `68`, and `Room.sum(r => r.temp * r.floor)` is `95`. In the same way `.average(.temp)`, `.min(.temp)`, `.max(.temp)` and `.sortBy(.temp)`.
- Groups: `[[f, (those r in Room: r.floor == f).map(.name)] for f in Room.map(.floor).distinct()]` is `[[1,["hall","lab"]],[2,["attic"]]]`.
- Clusters: a function of two rooms links them, also through other rooms: `Room.clusters((a, b) => Math.abs(a.temp - b.temp) < 5).map(g => g.map(.name))` is `[["hall"],["lab","attic"]]`. A function of one room puts equal values together: `Room.clusters(.floor).map(g => g.map(.name))` is `[["hall","lab"],["attic"]]`.

## Reasoning

```nuc
outside = 4
loss = 21 - outside
heater = loss * 2
```

- `why heater` lists the rules and facts behind a value, and `affects outside` everything that depends on it. `(why heater).map(.rule)` is `["heater = loss*2","loss = 21-outside","outside = 4"]`.
- `suppose outside = 15: heater` is `12` and changes nothing. `suppose outside = 15: model |> diff |> entries` is `[["outside",15],["loss",6],["heater",12]]`.
- `solve outside in 0..<21: heater <= 20` is `11`. It tries the values in order, sets `outside` to the first that meets the goal, and fails when none does. The goal is one condition, and the rules compute what it needs. `maximize price in 0..<100: revenue` sets the best value, and so does `minimize`.

A search can fill in several unknowns:

```nuc
pets = ["dog", "fish", "parrot"]
solve ann in pets, bob in pets, cat in pets: [ann, bob, cat].distinct().length == 3 and ann != "dog" and bob == "fish"
```

`[ann, bob, cat]` is `["parrot","fish","dog"]`.

## Blocks, functions and loops

```nuc
def grade(score):
    if score >= 90:
        return "A"
    elif score >= 80:
        return "B"
    else:
        return "C"

def area(w, h): return w * h

fuel = 100
repeat 3 as i: fuel := fuel - 10 * i

class Lamp(this.name, this.on = false)
Lamp("desk")
Lamp("hall")
for lamp in Lamp: lamp.on := true
```

`grade(85)` is `"B"`, `area(3, 4)` is `12`, `fuel` is `70` and `Lamp.every(.on)` is `true`. `while` loops, `a if c else b`, `c ? a : b`, `and`, `or`, `not`, `&&`, `||`, `!`, f-strings, slices, `x in xs` and `try:` with `catch reason:` work as you know them.

## What differs from Python and JavaScript

These fail without an error, so they matter most:

| Do not write | Because | Write |
| --- | --- | --- |
| `class Lamp(name, watts)` | it drops the values | `class Lamp(this.name, this.watts)` |
| `class Box(this.w): area = .w * 2` | `area` is one variable for all boxes | `class Box(this.w): this.area = .w * 2` |
| `class Hall(Room)` | it adds a parameter and does not inherit | `class Hall extends Room` |
| `for x in [3, 1, 2]:` | `for` visits instances and skips everything else | `repeat xs.length as i:` with `xs[i]`, or `xs.sum()`, `xs.map(x => x * 2)` |
| `xs.max` or `Room.count` | lists, texts and classes only have `length`, so this is null | `xs.max()`, `Room.length` |
| `hall == "hall"` or `"hall" in Room` | an instance never equals a text | `hall.name == "hall"`, `hall in Room` |
| `xs.sort()` on numbers | it sorts them as text | `xs.sortBy(x => x)` |
| `7 // 2` | `//` starts a comment | `Math.floor(7 / 2)` |
| `Math.round(2.345, 2)` | it takes one number and gives a whole one | `Math.round(2.345 * 100) / 100` |
| `xs + ys` on lists | the result is NaN | `xs.concat(ys)` |
| `xs.map((x, i) => i)` | there is no index | `[i * xs[i] for i in 0..<xs.length]` |
| `Room({name: "a"})` | the object becomes the first property | `Room(name="a")` |
| `every r in Room: r.hot = r.temp > 20` | this is a question, and it stops at the first false | `every Room.hot = .temp > 20` |
| `every Room.temp >= 0` | it checks nothing | `if any Room.temp < 0: throw "too cold"` |
| `x is 5` | as a line of its own it sets x | `x == 5` |
| `y = x == null` or `y = x or 5` | a rule that reads a null gives null | `y = x ?? 5` |
| `hall = hall.temp + 1` | `hall` becomes a number and no longer names the room | `hall.temp := hall.temp + 1` |

These fail with an error:

- An arrow, a comprehension or a function cannot pass its parameter into another arrow or comprehension: `def warm(t): return Room.filter(r => r.temp > t)` does not know `t`. Descriptions and quantifiers can read it: `def warm(t): return those r in Room: r.temp > t`.
- `len(r for r in Room)`: only `any`, `all`, `sum`, `min`, `max` and `", ".join` take a generator, as in `sum(r.temp for r in Room if r.floor == 1)`. Everywhere else write a list: `[r.temp for r in Room].length`.
- `Room.filter(.temp > 20)`: a leading dot in a call only names a property, as in `.map(.name)`. Write `Room.filter(r => r.temp > 20)`.
- Braces around a block, parentheses after `for`, `x++`, `break`, `let`, `print`, `len`, `range`, `import`, `?.`, `1..5` and assigning to `xs[0]` or `o["key"]`. A block is a colon and an indented body. A range leaves its end out: `1..<6`. Keep keyed records as instances of a class.
- An object on a line of its own needs parentheses: `({a: 1})`. Write objects, chains of calls and long expressions on one line.

Look up anything else with nucleoid_docs, for example `sort by a key`, `previous value` or `string methods`.
