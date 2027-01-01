# Nucleoid Language Reference - Documented Behaviours

Executable form of the behaviours stated in `docs/README.md`, in the same
case format as `nucleoid.spec.md`. Where this file and the specification
disagree, the specification wins.

Named arrows may optionally omit parentheses around one untyped ordinary
identifier, one ordinary identifier with its existing single-identifier
annotation, or NUC27's complete comma-separated list of two or more untyped
ordinary identifiers immediately followed by `=>` on the same logical line.
Parenthesized alternatives, class/anonymous parameter lists and typed/untyped
single-parameter indented blocks stay valid. Multiple-parameter bare blocks and
typed/mixed multiple-parameter bare arrows are not added. Annotations remain
metadata with the existing binding and runtime behavior.

```

# Nucleoid tracks dependencies through a template literal

# host is "localhost"
host = "localhost"

# port is 8080
port = 8080

# url is the host and port in a template
url = `http://${host}:${port}`

assert(url, "http://localhost:8080")

# port is 9090
port = 9090

assert(url, "http://localhost:9090")

---

# Nucleoid clears transitive dependents when a variable is deleted

# base is 10
base = 10

# tax is base times 0.1
tax = base * 0.1

# total is base plus tax
total = base + tax

assert(total, 11)

# base is deleted
delete base

assert(tax, null)
assert(total, null)

try:
    # base
    base
catch error:
    assert(error, ReferenceError("base is not defined"))

---

# Nucleoid clears a chain of dependents when the head is deleted

# first is 2
first = 2

# second is first times 2
second = first * 2

# third is second times 2
third = second * 2

assert(third, 8)

# first is deleted
delete first

assert(second, null)
assert(third, null)

---

# Nucleoid re-points a dependency when the reference it reads through changes

# There is a Plan type, which has a rate as a number
class Plan(rate: int):
    this.rate = rate

# There is a User type
class User

# basic is a Plan whose rate is 10
basic = Plan(10)

# pro is a Plan whose rate is 30
pro = Plan(30)

# user1 is a User whose plan is basic
user1 = User()
user1.plan = basic

# user1's bill is user1's plan's rate times 12
user1.bill = user1.plan.rate * 12

assert(user1.bill, 120)

# user1's plan is pro
user1.plan = pro

assert(user1.bill, 360)

# pro's rate is 40
pro.rate = 40

assert(user1.bill, 480)

---

# Nucleoid applies a supertype's class-level rule to a subtype instance

# There is a Vehicle type, which has a make as a string
class Vehicle(make: str):
    this.make = make

# Every vehicle is registered
$Vehicle.registered = true

# There is a Truck type, which is a subtype of Vehicle
class Truck: Vehicle
    def init make payload:
        super(make)
        this.payload = payload

# truck1 is a Truck whose make is "Ford" and whose payload is 2000
truck1 = Truck("Ford", 2000)

assert(truck1.make, "Ford")
assert(truck1.payload, 2000)
assert(truck1.registered, true)

---

# Nucleoid runs a recursive function with several return statements

# factorial returns n times the factorial of n minus 1
def factorial(n):
    if n <= 1:
        return 1
    return n * factorial(n - 1)

# result is the factorial of 5
result = factorial(5)

assert(result, 120)

---

# Nucleoid keeps named callbacks and aliases live while freezing function values

# def name(params) => expression is a named block containing return expression
# Named arrow braces are object literals; blocks without return still yield null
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

---

# Nucleoid restores callable properties after null replacement and deletion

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

---

# Nucleoid shadows outer functions with null and non callable parameters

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

---

# Nucleoid nests for of statements as a cross product

# There is a Size type
class Size

# There is a Color type
class Color

# There is a Variant type, which has a size and a color
class Variant(size, color):
    this.size = size
    this.color = color

# There are two Sizes and two Colors
Size(); Size(); Color(); Color()

# For each size and each color, there is a Variant
for size of Size:
    for color of Color:
        Variant(size, color)

assert(Variant.length, 4)

---

# Nucleoid updates a mapped list when its source or a variable changes

# prices is a list of 10, 20 and 30
prices = [10, 20, 30]

# rate is 2
rate = 2

# doubled is each price times rate
doubled = prices.map(p => p * rate)

assert(doubled[2], 60)

# rate is 3
rate = 3

assert(doubled[2], 90)

# Add 40 to prices
prices.push(40)

assert(doubled[3], 120)

---

# Nucleoid rolls back instances created earlier in a failing loop

# There is a Source type, which has a code as a string
class Source(code: str):
    this.code = code

# There is an Item type, which has a code as a string
class Item(code: str):
    this.code = code

# There are Sources whose codes are "A", "B" and "BAD"
Source("A"); Source("B"); Source("BAD")

# If any item's code is "BAD", then throw "INVALID_CODE"
if $Item.code == "BAD":
    throw "INVALID_CODE"

try:
    # For each source, there is an Item whose code is the source's code
    for source of Source:
        Item(source.code)
catch error:
    assert(error, "INVALID_CODE")

assert(Item.length, 0)

---

# Nucleoid does not install a class-level rule that throws for an existing instance

# There is a Reading type
class Reading

# reading1 is a Reading whose celsius is 200
reading1 = Reading()
reading1.celsius = 200

try:
    # If any reading's celsius is greater than 100, then throw "OUT_OF_RANGE"
    if $Reading.celsius > 100:
        throw "OUT_OF_RANGE"
catch error:
    assert(error, "OUT_OF_RANGE")

# reading1's celsius is 150
reading1.celsius = 150

assert(reading1.celsius, 150)

---

# Nucleoid reuses a variable name after its instance is deleted

# There is a Node type
class Node

# node1 is a Node
node1 = Node()

# node1 is deleted
delete node1

# node1 is a Node
node1 = Node()

assert(Node.length, 1)
assert(node1.id, "node1")

---

# Nucleoid assigns a comparison directly

# reading is 5
reading = 5

# threshold is 10
threshold = 10

# alarm is whether reading is greater than threshold
alarm = reading > threshold

assert(alarm, false)

# reading is 15
reading = 15

assert(alarm, true)

---

# Nucleoid supports the list functions of the reference

# values is a list of 3, 1 and 2
values = [3, 1, 2]

assert(values.join("-"), "3-1-2")
assert(values.some(v => v > 2), true)
assert(values.every(v => v > 0), true)
assert(values.slice(1).length, 2)
assert(values.reduce((sum, v) => sum + v, 0), 6)

---

# Nucleoid evaluates a class-level conditional chain per instance

# There is a Grade type
class Grade

# grade1 is a Grade whose score is 95
grade1 = Grade()
grade1.score = 95

# grade2 is a Grade whose score is 72
grade2 = Grade()
grade2.score = 72

# If any grade's score is greater than 89, then the grade's letter is "A",
# else if the score is greater than 79, then "B", else "C"
if $Grade.score > 89:
    $Grade.letter = "A"
else if $Grade.score > 79:
    $Grade.letter = "B"
else
    $Grade.letter = "C"

assert(grade1.letter, "A")
assert(grade2.letter, "C")

# grade1's score is 85
grade1.score = 85

assert(grade1.letter, "B")
assert(grade2.letter, "C")

---

# Nucleoid aggregates another type's list in a class-level rule

# There is a Category type
class Category

# There is a Product type
class Product

# category1 is a Category
category1 = Category()

# Any category's revenue is the total price of its products
$Category.revenue = Product.filter(p => p.category == $Category).reduce((sum, p) => sum + p.price, 0)

assert(category1.revenue, 0)

# product1 is a Product in category1 whose price is 30
product1 = Product()
product1.category = category1
product1.price = 30

assert(category1.revenue, 30)

# product2 is a Product in category1 whose price is 12
product2 = Product()
product2.category = category1
product2.price = 12

assert(category1.revenue, 42)

---

# Nucleoid keeps a false condition from clearing its target

# There is a Toy type
class Toy

# toy1 is a Toy whose shape is "SQUARE"
toy1 = Toy()
toy1.shape = "SQUARE"

# color is "BLUE"
color = "BLUE"

# if color is "RED", then toy1's shape is "CIRCLE"
if color == "RED":
    toy1.shape = "CIRCLE"

assert(toy1.shape, "SQUARE")

# color is "RED"
color = "RED"

assert(toy1.shape, "CIRCLE")

---

# Nucleoid reports an unknown function of a built-in

try:
    # date is the wrong date
    date = Date.wrong()
catch error:
    assert(error, TypeError("Date.wrong is not a function"))

# list is a list of 1 and 2
list = [1, 2]

try:
    # result is the wrong list function
    result = list.wrong()
catch error:
    assert(error, TypeError("list.wrong is not a function"))

---

# Nucleoid discards the previous dependencies when a variable is reassigned

# a is 1, b is 2
a = 1
b = 2

# c is a plus 3
c = a + 3

assert(c, 4)

# c is b plus 3
c = b + 3

assert(c, 5)

# b is 4
b = 4

assert(c, 7)

# a is 100, which c no longer reads
a = 100

assert(c, 7)

---

# Nucleoid clears only the dependents of a deleted property

# There is a Report type
class Report

# report1 is a Report of April 2019
report1 = Report()
report1.year = 2019
report1.month = 4

# report1's period is its year and month, and its label is its year
report1.period = report1.year + "-" + report1.month
report1.label = "P" + report1.year

assert(report1.period, "2019-4")
assert(report1.label, "P2019")

# report1's month is deleted
assert(delete report1.month, true)

assert(report1.period, null)
assert(report1.label, "P2019")

# Deleting it again removes nothing
assert(delete report1.month, false)

---

# Nucleoid does not apply a class-level rule to a plain object

# There is a Tag type
class Tag

# Any tag's kind is "TAG"
$Tag.kind = "TAG"

# tag1 is a Tag
tag1 = Tag()

# plain is an Object, which belongs to no type
plain = Object()

assert(tag1.kind, "TAG")
assert(plain.kind, null)

---

# Nucleoid applies class-level rules in the order received

# There is an Alert type
class Alert

# If any alert's level is greater than 1, then its tone is "LOW"
if $Alert.level > 1:
    $Alert.tone = "LOW"

# If any alert's level is greater than 2, then its tone is "HIGH"
if $Alert.level > 2:
    $Alert.tone = "HIGH"

# If any alert's level is greater than 1, then its tone is "FINAL"
if $Alert.level > 1:
    $Alert.tone = "FINAL"

# alert1 is an Alert whose level is 5
alert1 = Alert()
alert1.level = 5

assert(alert1.tone, "FINAL")

# alert2 is an Alert whose level is 0
alert2 = Alert()
alert2.level = 0

assert(alert2.tone, null)

---

# Nucleoid lets an instance assignment override the rule for that instance only

# There is a Node type
class Node

# Any node's status is "IDLE"
$Node.status = "IDLE"

# node1 and node2 are Nodes
node1 = Node()
node2 = Node()

assert(node1.status, "IDLE")
assert(node2.status, "IDLE")

# node1's status is "ACTIVE"
node1.status = "ACTIVE"

assert(node1.status, "ACTIVE")
assert(node2.status, "IDLE")

---

# Nucleoid lets a subtype rule override the supertype rule

# There is a Payment type
class Payment

# Any payment's method is "CARD"
$Payment.method = "CARD"

# There is a Wire type, which is a subtype of Payment
class Wire: Payment
    pass

# Any wire's method is "TRANSFER"
$Wire.method = "TRANSFER"

# payment1 is a Payment and wire1 is a Wire
payment1 = Payment()
wire1 = Wire()

assert(payment1.method, "CARD")
assert(wire1.method, "TRANSFER")

---

# Nucleoid follows a class-level rule through a reference into another type

# There is a Country type
class Country

# There is a City type
class City

# There is a Store type
class Store

# country1 is a Country whose code is "US"
country1 = Country()
country1.code = "US"

# city1 is a City named "NY" in country1
city1 = City()
city1.name = "NY"
city1.country = country1

# Any store's label is its city's country code and its city's name
$Store.label = $Store.city.country.code + "-" + $Store.city.name

# store1 is a Store in city1
store1 = Store()
store1.city = city1

assert(store1.label, "US-NY")

# country1's code is "CA"
country1.code = "CA"

assert(store1.label, "CA-NY")

---

# Nucleoid reads zero as false in a condition

# count is 0
count = 0

# flag is "NO"
flag = "NO"

# if there is a count, then flag is "YES"
if count:
    flag = "YES"

assert(flag, "NO")

# count is 3
count = 3

assert(flag, "YES")

---

# Nucleoid registers a subtype instance in the subtype list

# There is a Vehicle type, which has a make as a string
class Vehicle(make: str):
    this.make = make

# There is a Truck type, which is a subtype of Vehicle
class Truck: Vehicle
    def init make payload:
        super(make)
        this.payload = payload

# truck1 is a Truck whose make is "Volvo" and whose payload is 12000
truck1 = Truck("Volvo", 12000)

assert(truck1, { "id": "truck1", "make": "Volvo", "payload": 12000 })
assert(Truck.length, 1)

---

# Nucleoid provides the built-in members the reference lists

# Math
assert(Math.pow(2, 10), 1024)
assert(Math.sqrt(144), 12)
assert(Math.floor(2.9), 2)
assert(Math.round(2.5), 3)
assert(Math.round(0.49999999999999994), 0)
assert(Math.round(-0.49999999999999994), 0)
assert(Math.round(-0.5000000000000001), -1)
assert(Math.round(1.4999999999999998), 1)
assert(Math.round(1.5), 2)
assert(Math.round(-1.5), -1)
assert(1 / Math.round(-0.49999999999999994), Number.NEGATIVE_INFINITY)
assert(Math.round(4503599627370495.5), 4503599627370496)
assert(Math.round(4503599627370497), 4503599627370497)
assert(Math.max(1, 5, 3), 5)
assert(Math.min(1, 5, 3), 1)
assert(String(Math.max(1, Number.NaN)), "NaN")
assert(String(Math.min(1, "invalid")), "NaN")

# Number
assert(Number.MAX_INTEGER, 9007199254740991)

# String, as a namespace and on an instance
assert(String.fromCharCode(65), "A")
assert("ABC".lower(), "abc")
assert("abc".charAt(1), "b")
assert("abc".length, 3)
assert("abc".replace("b", "x"), "axc")
assert("ab".repeat(3), "ababab")
assert("a,b,c".split(",").length, 3)

# Date
assert(Date.parse("04 Dec 1995 00:12:00 GMT"), 818035920000)
assert(Date("2019-7-24").getYear(), 119)
assert(Date("2020-1-1").toDateString(), "Wed Jan 01 2020")
assert(Date(818035920000).getTime(), 818035920000)

# Boolean and Object
assert(Boolean(0), false)
assert(Object(), {})

# List
assert([1, 2, 3].length, 3)
assert([3, 1, 2].sort()[0], 1)
assert([1, 2, 3].slice(1).length, 2)
assert([1, 2, 3].join("-"), "1-2-3")
assert([1, 2, 3].map(n => n * 2)[2], 6)
assert([1, 2, 3].filter(n => n > 1).length, 2)
assert([1, 2, 3].find(n => n == 2), 2)
assert([1, 2, 3].reduce((sum, n) => sum + n, 0), 6)
assert([1, 2, 3].some(n => n > 2), true)
assert([1, 2, 3].every(n => n > 0), true)

# Class
assert(Class.length, 0)

count = Class.length

class Entity

assert(count, 1)

---

# Nucleoid keeps compound snapshots fixed in the reference

seed = 1
live = 10
values = [seed.value, live]
label = `${seed.value}-${live}`
record = { "seed": seed.value, live }
start = 1
end = 3
part = "abcd"[start.value:end]

seed = 2
live = 20
start = 2
end = 4

assert(values, [1, 20])
assert(label, "1-20")
assert(record, { "seed": 1, "live": 20 })
assert(part, "bcd")

---

# Nucleoid updates inherited rules and respects subtype precedence in the reference

class Parent(amount):
    this.amount = amount

class Child: Parent
    def init amount:
        super(amount + 1)

class Leaf: Child
    def init amount:
        super(amount * 2)

leaf = Leaf(3)

assert(leaf.amount, 7)

$Parent.flag = 1

assert(leaf.flag, 1)

$Leaf.flag = 7
$Parent.flag = 2

assert(leaf.flag, 7)

---

# Nucleoid validates inherited classes and indexed reads in the reference

class Parent

class Child: Parent
    pass

try:
    class Parent: Child
        pass
catch error:
    assert(error, TypeError("Circular Inheritance"))

try:
    $Child.part = "abcd"[:missing]
catch error:
    assert(error, ReferenceError("missing is not defined"))

$Child.list = [$Child.amount]

try:
    $Child.amount = $Child.list[0]
catch error:
    assert(error, TypeError("Circular Dependency"))

child = Child()
child.amount = null
total = child["amount"] + 1

assert(total, null)

child.amount = 4

assert(total, 5)

---

# Nucleoid settles the whole queued chain before its dependent in the reference

source = 1
middle = source + 1
last = middle + 1
total = source + last

middle = source + 2
source = 2

assert(middle, 4)
assert(last, 5)
assert(total, 7)

---

# Nucleoid preserves conditional priority after selective updates in the reference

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

---

# Nucleoid revisits later changes during propagation in the reference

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

---

# Nucleoid keeps conditional loop bodies one-shot in the reference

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

---

# Nucleoid cancels only an aborted body's queued work in the reference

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

---

# Nucleoid finishes temporary deletion reads before continuing in the reference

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

---

# Nucleoid keeps live reasoning impact selections current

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

---

# Nucleoid keeps live reasoning current through equal valued reference changes

class Plan(rate):
    this.rate = rate

class User

basic = Plan(10)
pro = Plan(10)
user = User()
user.plan = basic
user.bill = user.plan.rate * 2
trace = why user.bill

user.plan = pro

assert(trace[0].holds, 20)
assert(trace[0].from, ["user", "user.plan", "pro.rate"])
assert(trace.some(step => step.node == "pro.rate"), true)
assert(trace.some(step => step.node == "basic.rate"), false)

pro.rate = 15

assert(trace[0].holds, 30)

---

# Nucleoid keeps live reasoning model selections current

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

---

# Nucleoid keeps live reasoning subscribed to an absent property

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

---

# Nucleoid keeps live reasoning observers outside impact walks

a = 1
b = a + 1
trace = why b
size = trace.length
exposure = affects a

assert(exposure.map(step => step.node), ["b"])

secondTrace = why b
secondSize = secondTrace.length

assert(exposure.map(step => step.node), ["b"])

---

# Nucleoid keeps live reasoning snapshots fixed

a = 1
exposure = affects a
frozen = exposure.value

b = a + 1

assert(exposure.map(step => step.node), ["b"])
assert(frozen, [])

a = 2

assert(exposure[0].holds, 3)
assert(frozen, [])

---

# Nucleoid restores live reasoning subscriptions after a caught failure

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

---

# Nucleoid keeps live reasoning current through function calls

a = 1

def explain() => affects a

exposure = explain()
b = a + 1

assert(exposure.map(step => step.node), ["b"])
assert((affects a).map(step => step.node), ["b"])

b = 0

assert(exposure, [])

---

# Nucleoid enforces live reasoning guards on structural changes

source = 1
limit = 1

if (affects source).length > limit:
    throw "TOO_MANY_DEPENDENTS"

first = source + 1

try:
    second = source + 2
catch error:
    assert(error, "TOO_MANY_DEPENDENTS")

assert((affects source).map(step => step.node), ["first"])

limit = 2
second = source + 2

assert((affects source).map(step => step.node), ["first", "second"])

---

# Nucleoid preserves queued live reasoning across a caught structural failure

trigger = 0
inventory = model |> why

if trigger > 0:
    try:
        class Temporary
        throw "ABORT"
    catch error:
        if error != "ABORT":
            throw error

remaining = trigger + 10
trigger = 1

assert(inventory.some(step => step.node == "\$Temporary"), false)
assert(inventory.find(step => step.node == "trigger").holds, 1)
assert(inventory.find(step => step.node == "remaining").holds, 11)

---

# Nucleoid uses this and self for the same instance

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

---

# Nucleoid preserves compound assignment relationships
amount = 10
step = 2
amount += step
assert(amount, 12)
step = 3
assert(amount, 15)
amount += step.value
assert(amount, 18)
step = 5
assert(amount, 18)

---

# Nucleoid keeps bodyless types in the reference
class Gate
gate1 = Gate()
$Gate.ready = true
assert(gate1.ready, true)
assert(Class.length, 1)
assert(Gate.length, 1)

---

# Bare zero argument super calls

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

---

# Object property shorthand

amount = 4
unit = "C"
reading = { amount, unit }

assert(reading.amount, 4)
assert(reading.unit, "C")

amount = 6

assert(reading.amount, 6)

---

# Bare single parameter named arrows

def double amount => amount * 2

assert(double(3), 6)
assert(double(5), 10)

---

# Bare single parameter indented block definitions

def double amount:
    offset = 1
    return amount * 2 + offset

assert(double(3), 7)
assert(double(5), 11)

---

# Bare typed single parameter named arrows

def increment amount: int => amount + 1
def text value: str => value

assert(increment(4), 5)
assert(text("ok"), "ok")

---

# Numeric clamping keeps bounds live

reading = -3
floor = 0
ceiling = 10

bounded = Math.clamp(reading, floor, ceiling)

assert(bounded, 0)

reading = 12

assert(bounded, 10)

ceiling = 8

assert(bounded, 8)

---

# Numeric interpolation keeps endpoints and weights live

start = 0
end = 20
weight = 0.25

position = Math.lerp(start, end, weight)

assert(position, 5)

end = 40

assert(position, 10)

weight = 0.5

assert(position, 20)

---

# Unit-interval saturation keeps live fractions bounded

reading = -0.2
fraction = Math.saturate(reading)

assert(fraction, 0)

reading = 0.6

assert(fraction, 0.6)

reading = 1.4

assert(fraction, 1)

---

# Bare typed single parameter indented block definitions

def double amount: int:
    offset = 1
    return amount * 2 + offset

assert(double(3), 7)
assert(double(5), 11)

---

# Nucleoid preserves logical compound assignment relationships

available = false
fallback = false
available ||= fallback
fallback = true
assert(available, true)
allowed = true
allowed &&= available
assert(allowed, true)
available = false
assert(allowed, false)

---

# Nucleoid preserves bare multiple parameter arrow relationships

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

---

# Nucleoid preserves bare multiple parameter block relationships

scale = 2
def area width height =>
    width * height * scale
result = area(3, 4)
assert(result, 24)
scale = 3
assert(result, 36)

---

# Nucleoid preserves bare typed multiple parameter arrow relationships

scale = 2
def area width: number, height: number => width * height * scale
result = area(3, 4)
assert(result, 24)
scale = 3
assert(result, 36)

---

# Nucleoid preserves bare typed multiple parameter block relationships

scale = 2
def area width: number, height: number =>
    width * height * scale
result = area(3, 4)
assert(result, 24)
scale = 3
assert(result, 36)

---

# Nucleoid preserves implicit iterator loop class populations

class Task
first = Task()
first.done = false
second = Task()
second.done = false
for Task:
    it.done = true
assert(first.done, true)
assert(second.done, true)

---

# Nucleoid preserves indented named arrow relationships

scale = 2
def area width: number, height: number =>
    width * height * scale
result = area(3, 4)
assert(result, 24)
scale = 3
assert(result, 36)

---

# Nucleoid preserves cubic smoothstep relationships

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

---

# Nucleoid preserves live property relationships in indented else suites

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

---

# Nucleoid preserves quintic smootherstep relationships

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

---

# Nucleoid preserves floor fractional part relationships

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

---

# Nucleoid preserves comma-free named arrow relationships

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
---

# Nucleoid preserves inverse interpolation relationships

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

---

# Nucleoid preserves range remapping relationships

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
---
# Nucleoid preserves comma-free block relationships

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

---
# Nucleoid flat maps live related collections

class Team(tags):
    this.tags = tags
team1 = Team(["red", "blue"])
team2 = Team(["green"])
tags = Team.flatMap(team => team.tags)
assert(tags, ["red", "blue", "green"])
team1.tags = ["gold"]
assert(tags, ["gold", "green"])
team2.tags.push("silver")
assert(tags, ["gold", "green", "silver"])
---
# Nucleoid normalizes live text records

labels = ["first name", "last name", "first name"]
normalized = labels.map(label => label.replaceAll(" ", "_"))
assert(normalized, ["first_name", "last_name", "first_name"])
labels.push("display name")
assert(normalized, ["first_name", "last_name", "first_name", "display_name"])
labels = ["given name", "last name"]
assert(normalized, ["given_name", "last_name"])
---
# Nucleoid routes records through direct alternatives

class Job
urgent = Job()
urgent.state = "ready"
urgent.force = true
normal = Job()
normal.state = "queued"
normal.force = false
if $Job.state == "blocked"
    $Job.lane = "hold"
else $Job.force
    $Job.lane = "fast"
elif $Job.state == "ready"
    $Job.lane = "send"
else:
    $Job.lane = "wait"
assert(urgent.lane, "fast")
assert(normal.lane, "wait")
normal.state = "ready"
assert(normal.lane, "send")
urgent.state = "blocked"
assert(urgent.lane, "hold")
normal.force = true
assert(normal.lane, "fast")
---
# Nucleoid builds compact routing records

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
---
# Nucleoid preserves assert names and declarations beside compact checks

assert = 12
def identity(assert) => assert
result = identity(4)
record = {assert: "field", reading: 4}
assert: result, 4
assert: record.assert, "field"
assert: record.reading, 4
---
# Nucleoid preserves catch bindings and mixed exception suite forms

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
---
# Nucleoid constructs an object with named parameters

class Point(x, y):
    this.x = x
    this.y = y
point = Point(y=4, x=3)
assert(point, {"id": "point", "x": 3, "y": 4})
---
# Reasoning state filters distinguish facts from conclusions

price = 10
total = price * 2
facts = total |> why |> stated
conclusions = total |> why |> derived
assert(facts.map(step => step.node), ["price"])
assert(conclusions.map(step => step.node), ["total"])
price = 15
assert(facts[0].holds, 15)
assert(conclusions[0].holds, 30)

---
# Degree to radian conversion keeps angles live

degrees = 90
radians = Math.toRadians(degrees)
assert(radians, Math.PI / 2)
degrees = 180
assert(radians, Math.PI)
degrees = -90
assert(radians, -Math.PI / 2)
---
# String iteration collects a snapshot of text

text = "nuc"
letters = []
for letter in text:
    letters.push(letter)
assert(letters, ["n", "u", "c"])
text = "new"
assert(letters, ["n", "u", "c"])
---
# State versions expose zero based variable history

score = 10
score = 20
firstScore = score@first
lastScore = score@last
previousScore = score@previous
assert(firstScore, 10)
assert(lastScore, 20)
assert(previousScore, 10)
score = 20
version1 = score@1
version2 = score@2
assert(version1, 20)
assert(version2, null)
---
# Literal parameter defaults preserve supplied names

def describe(name, suffix = "!") => name + suffix
one = describe("Can")
two = describe("Daphne")
three = describe("Merve")
assert(one, "Can!")
assert(two, "Daphne!")
assert(three, "Merve!")
[one, two, three]
# return: ["Can!","Daphne!","Merve!"]
---
# Class state anchors preserve independent first recorded values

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
class Moving(seed):
    this.x = seed
    this.enabled = false
if $Moving.enabled:
    $Moving.x = $Moving.x@last - 1
item = Moving(10)
item.enabled = true
assert(item.x, 9)
item.enabled = false
item.enabled = true
assert(item.x, 8)
assert(item.x@first, 10)
assert(item.x@previous, 9)
[first.x, second.x]
# return: [8,28]
---
# Nucleoid names reactive base two powers

def scale power => Math.exp2(power)
power = 3
ratio = scale(power)
assert(ratio, 8)
power = -2
assert(ratio, 0.25)
power = 0
assert(ratio, 1)
ratio
# return: 1
---
# Nucleoid accepts thin arrows and lambdas as arrow spellings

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
# return: [10,20,30]
---
# Nucleoid passes binary operators in parentheses as two-parameter functions

add = (+)
budget = [500, 120, 80]
left = budget.reduce((-))
prices = [12, 9, 100]
assert(prices.sort((-)), [9, 12, 100])
assert([add(2, 3), (-)(10, 4), left], [5, 6, 300])
budget.push(50)
left
# return: 250
---
# Nucleoid sorts lists in place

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
# return: [40,30,20,10]
---
# Nucleoid chooses values with conditional expressions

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
# return: "available"
---
# Nucleoid includes list items and object entries only while their conditions hold

stock = 0
labels = ["low" if stock < 5, "sold out" if stock == 0]
item = {stock, sale: 20 if stock > 10}
assert: labels, ["low", "sold out"]
assert: item, {stock: 0}
stock = 3
assert: labels, ["low"]
stock = 12
[labels, item]
# return: [[],{"sale":20,"stock":12}]
---
# Nucleoid supplies defaults with nullish coalescing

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
# return: 4
---
# Nucleoid reads nil as null until a binding takes the name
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
# return: [null, "null"]
---
# Nucleoid abbreviates combined comparisons

class Room
den = Room(temp=21.5)
hall = Room(temp=18.5)
comfy = all room in Room: room.temp >= 18 and <= 24
alert = any room in Room: room.temp < 12 || > 30
assert: [comfy, alert], [true, false]
den.temp = 31.5
[comfy, alert]
# return: [false,true]
---
# Nucleoid reads instance lists with ranges and list queries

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
# return: ["plan","build","ship"]
---
# The last dot in each label follows edits to its text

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
# return: 1
---
# A topic's depth follows its literal separators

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
# return: [0,2]
---
# Nucleoid states live facts with all and any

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
# return: true
---
# Nucleoid raises values to live powers with exponentiation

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
# return: 8
---
# Nucleoid preserves member compound assignment relationships

train = {at: {name: "ford" next: {name: "mill" next: {name: "depot"}}}}
here = train.at.name
assert: here, "ford"
train.at .= next
assert: here, "mill"
train.at .= next
here
# return: "depot"
---
# Nucleoid keeps common multiples of gears live with Math.lcm

class Gear
$Gear.cycle = Math.lcm($Gear.teeth, 12)
small = Gear(teeth=8)
large = Gear(teeth=18)
train = Math.lcm(small.cycle, large.cycle)
assert: [small.cycle, large.cycle, train], [24, 36, 72]
large.teeth = 15
[large.cycle, train]
# return: [60,120]
---
# Nucleoid keeps the activation of every neuron live with Math.tanh

class Neuron
$Neuron.output = Math.tanh($Neuron.weight * $Neuron.input)
a = Neuron(weight=3, input=0)
b = Neuron(weight=-3, input=10)
out = Math.round(Math.tanh(a.output - b.output) * 100)
assert: [a.output, b.output, out], [0, -1, 76]
a.input = 10
[a.output, b.output, out]
# return: [1,-1,96]
---
# Nucleoid keeps the place of every dancer in a circle live with Math.floorMod

class Dancer
round = 5
$Dancer.spot = Math.floorMod($Dancer.start - round, Dancer.length)
lead = Dancer(start=0)
Dancer(start=1)
Dancer(start=2)
assert: lead.spot, 1
Dancer(start=3)
Dancer.map(d -> d.spot)
# return: [3,0,1,2]
---
# Math.log1p converts a changing rate to logarithmic basis points

rate = 0.1
points = Math.round(10000 * Math.log1p(rate))
assert(points, 953)
rate = -0.2
assert(points, -2231)
1
# return: 1
---
# Nucleoid answers what if questions with suppose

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
# return: 0
---
# Nucleoid separates one-shot actions from standing laws

class Product(price, stock):
    this.price = price
    this.stock = stock
$Product.low = $Product.stock < 5
class Order(product, qty):
    this.product = product
    this.qty = qty
    this.paid = false
    this.price := product.price
$Order.total = $Order.qty * $Order.price
if $Order.paid:
    $Order.product.stock := $Order.product.stock - $Order.qty
bolt = Product(2, 12)
first = Order(bolt, 4)
bolt.price = 3
second = Order(bolt, 5)
first.paid = true
second.paid = true
assert: first.total, 8
assert: second.total, 15
assert: bolt.stock, 3
assert: bolt.low, true
bolt.stock = 20
first.qty = 6
assert: bolt.stock, 20
assert: first.total, 12
assert: bolt.low, false
bolt.stock
# return: 20
---
# Nucleoid solves again whenever a standing condition turns true

cost = 4
price = 7
profit = (price - cost) * (100 - price * 2)
if profit < 700: solve price in [19, 22, 28]: profit >= 750
cost = 10
assert: price@previous, 19
cost = 12
[price, profit]
# return: [28,704]
---
# Nucleoid minimizes again whenever a standing condition turns true

shot = 9
keeper = 5
gap = Math.abs(shot - keeper)
if gap > 1: minimize keeper in [4.5, 4.75, 9.5]: gap
maximize shot in [8, 5, 7, 6]: gap
assert: shot@1, 7
shot = 4
[shot, keeper, gap]
# return: [4,4.75,0.75]
---
# Nucleoid asks its rules backwards and confirms a way in another world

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
# return: [true,false]
---
# Nucleoid decides a theorem again whenever a standing branch runs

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
# return: [2,[1,2]]
---
# Nucleoid checks worked examples of a function without naming them

def shipping(weight):
    return weight > 10 ? 15 : 5
example: all w in [1, 5, 10]: shipping(w) == 5
try: example: all w in [8, 10, 12]: shipping(w) < 10
catch: assert: error, "TypeError: example is false for w = 12.0"
shipping(11)
# return: 15
---
# Nucleoid moves a robot diagonally past a wall and records each event once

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
# return: [[1,1],[2,2],[3,2]]
---
# Intermediate impact steps retain their original distances

price = 4
net = price * 3
fee = net / 2
bill = fee + 5
steps = affects price |> intermediates |> distances
assert(steps, [2])
bill = net + 5
assert(steps, [])
1
# return: 1
---
# Input junctions count dependencies beyond a depth limit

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
# return: 1
---
# Input frontiers move with the depth of an explanation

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
# return: 1
---
# Farthest steps use the shortest paths through an explanation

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
# return: 1
---
# Sibling steps can share inputs outside a depth limit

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
# return: 1
---
# Nucleoid totals lists and populations with sum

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
# return: 35
---
# Nucleoid finds extremes of lists and populations with max and min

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
# return: 65
---
# Nucleoid lists the distinct values of lists and populations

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
# return: 3
---
# Nucleoid loops over the keys and values of an object

class Sale(site, item, units):
    this.site = site
    this.item = item
    this.units = units
sales = {north: {bolts: 4, nuts: 2, gears: 1}, south: {bolts: 5, belts: 3, nuts: 6}}
sold = []
for site, items of sales:
    for item, units of items: Sale(site, item, units)
    sold.push(site + ":" + Sale.length)
sales.north.nuts = 9
assert(sold, ["north:3", "south:6"])
assert(Sale.filter(sale -> sale.item == "nuts").sum(sale -> sale.units), 8)
sales.north.nuts
# return: 9
---
# Nucleoid repeats statements with a while loop

class Account(balance):
    this.balance = balance
savings = Account(100)
goal = 150
years = 0
while savings.balance < goal:
    savings.balance = savings.balance * 1.1
    years = years + 1
assert(years, 5)
years
# return: 5
---
# Nucleoid destructures records and pairs into live names

class Box(width, depth, height):
    this.width = width
    this.depth = depth
    this.height = height
$Box.base = $Box.width * $Box.depth
crate = Box(2, 3, 4)
{base, height: tall} = crate
volume = base * tall
route = ["Oslo", "Rome"]
origin, destination = route
assert: volume, 24
crate.depth = 5
crate.height = 2
route = ["Lima", "Cusco"]
assert: [base, tall, volume], [10, 2, 20]
assert: [origin, destination], ["Lima", "Cusco"]
volume
# return: 20
---
# Nucleoid counts matching items and instances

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
---
# Final rest parameters collect ordered surplus arguments

def collect(head = 1, ...tail) => [head, tail]
assert(collect(), [1, []])
assert(collect(2, 3, 4), [2, [3, 4]])
class Packet(head = 1, ...tail):
    this.head = head
    this.tail = tail
packet = Packet(head=5)
assert(packet.head, 5)
assert(packet.tail, [])
packet = Packet(6, 7, 8)
assert(packet.tail, [7, 8])
packet.tail
# return: [7,8]
---
# Nucleoid finds the most frequent items of lists and populations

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
# return: "tea"
---
# Nucleoid reads list and population queries named by nouns with of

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
# return: 80
---
# Nucleoid finds the extreme items of lists and populations with maxBy and minBy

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
# return: "bo"
---
# Nucleoid accepts extends as the subclass spelling

class Vehicle(wheels):
    this.wheels = wheels
$Vehicle.road = $Vehicle.wheels > 2
class Truck(wheels, payload) extends Vehicle:
    this.wheels = wheels
    this.payload = payload
class Bike extends Vehicle
truck = Truck(6, 900)
bike = Bike(2)
assert(truck.road, true)
assert(bike.road, false)
assert(Vehicle.length, 0)
truck.wheels = 2
assert(truck.road, false)
[Truck.length, Bike.length, truck.payload]
# return: [1,1,900]
---
# Nucleoid reads properties with selector arguments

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
# return: ["pen","ink","cap"]
---
# Nucleoid reads items by position with subscript selectors

scores = [["ada", 80, 75], ["bo", 95, 90], ["cy", 77, 84]]
best = scores.maxBy(.[1])
mean = scores.average(.[-1])
assert(best, ["bo", 95, 90])
assert(mean, 83)
scores.push(["dee", 100, 91])
assert(best, ["dee", 100, 91])
[best[0], mean]
# return: ["dee",85]
---
# Nucleoid averages lists and populations with average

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
# return: 73.33333333333333
---
# Nucleoid derives records with spread entries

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
# return: 12
---
# Nucleoid limits explanations to direct causes with depth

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
# return: [41,36,5]
---
# Nucleoid lists what a hypothetical changes with diff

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
# return: ["qty","subtotal","total","free"]
---
# Nucleoid finds the medians of lists and populations with median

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
# return: 64
---
# Class state anchors exchange properties through fixed cross anchors

class Point(x, y):
    this.x = x
    this.y = y
$Point.x = $Point.y@first
$Point.y = $Point.x@first
p = Point(1, 5)
q = Point(-2, 4)
assert([p.x, p.y, q.x, q.y], [5, 1, 4, -2])
delete p.y
assert(p.x, null)
p.y = 7
assert([p.x, p.y], [7, 7])
assert([p.x@first, p.x@1, p.x@2, p.x@3], [1, 5, null, 7])
[p.x, q.x]
# return: [7,4]
---
# Nucleoid compares values with is and is not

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
# return: true
---
# Nucleoid keeps a login check live with equals and Equals

user = "guest"
roles = ["viewer"]
admin = user.equals("admin")
editor = roles.Equals(["viewer", "editor"])
assert: [admin, editor], [false, false]
user = "admin"
roles.push("editor")
[admin, editor, roles.length.equals(2)]
# return: [true,true,true]
---
# Nucleoid compares values with the Lua inequality ~=

stock = 4
wanted = 4
short = stock ~= wanted
assert: [short, 1 ~= "1", "a" ~= "b"], [stock != wanted, 1 != "1", "a" != "b"]
stock = 3
[short, 1 ~= "1", "a" ~= "b"]
# return: [true,false,true]
---
# Nucleoid keeps a thermostat setpoint within live limits with coerceIn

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
# return: [16,20,16]
---
# Nucleoid re-raises a caught error unchanged with a bare throw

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
# return: ["TypeError: none.reduce is not a function",2]
---
# Nucleoid lists ingredient swaps with Object keys, values, and entries

swaps = {flour: null, butter: "oil"}
names = Object.keys(swaps)
assert: names, ["flour", "butter"]
swaps.oil = "lard"
delete swaps.butter
assert: names, ["flour", "oil"]
names = null
[names, Object.values(swaps), Object.entries(swaps)]
# return: [null,[null,"lard"],[["flour",null],["oil","lard"]]]
---
# Nucleoid compares the visitors then and now with an if then else rule

visitors = {then: 980, now: 1250}
if visitors.now > visitors.then then trend = "up" else trend = "down"
assert: trend, "up"
visitors.then = 1400
trend
# return: "down"
---
# Nucleoid shows the speed of a sprint to one decimal with toFixed

seconds = 9.58
speed = `${(360 / seconds).toFixed(1)} km/h`
assert: speed, "37.6 km/h"
seconds = 60
speed
# return: "6.0 km/h"
---
# Nucleoid sends one reminder each time a loan runs late

class Loan
reminders = []
when $Loan.left < 0: $Loan.left += 7; reminders.push($Loan.id)
novel = Loan(left=0)
atlas = Loan(left=-10)
for loan in Loan: loan.left -= 7
[reminders, novel.left]
# return: [["atlas","novel"],0]
---
# Nucleoid lifts one of two limits that look alike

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
# return: [95,["too full","too empty"]]
---
# Nucleoid links people through parents and friends into circles with clusters

class Person
lea = Person() kim = Person() ada = Person(friend=kim)
tom = Person(parent=lea, friend=kim) sam = Person()
circles = Person.clusters((a, b) -> a.parent == b or a.friend == b)
assert: circles[1], [sam]
delete ada.friend assert: circles, [[lea, kim, tom], [ada], [sam]]
---
# Nucleoid keeps the versions of a list that a function changes

def tidy(names, extra):
    names.push(extra)
    names.shift()
    return [names, names@first, names@1]
team = ["ada", "bo"]
[tidy(team, "cy"), team]
# return: [[["bo","cy"],["ada","bo"],["ada","bo","cy"]],["ada","bo"]]
---
# Nucleoid checks and adds up the tasks of a class with generator arguments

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
# return: [8,[0,8],true,false]
---
# Nucleoid initializes properties from constructor parameters

class Point(this.x, this.y)
class Box(this.width, self.height):
    this.area = width * height
p = Point(3, 4)
b = Box(2, 5)
assert(p, {"id": "p", "x": 3, "y": 4})
assert([b.width, b.height, b.area, Box.length], [2, 5, 10, 1])
b.area
# return: 10
---
# Nucleoid explains how one value reaches another with path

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
# return: [41,36,12]
---
# Nucleoid accepts function as the named declaration spelling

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
# return: 9
---
# Nucleoid declares enums of named members

enum Size: SMALL, MEDIUM, LARGE
enum Fit: TIGHT = -1, REGULAR = 0, LOOSE = 1
shirt = {size: Size.MEDIUM, fit: Fit.REGULAR}
assert(shirt, {size: "MEDIUM", fit: 0})
assert([Size.LARGE, Fit.TIGHT, Size.HUGE], ["LARGE", -1, null])
enum Fit: TIGHT = -1, REGULAR = 1, LOOSE = 2
shirt.fit
# return: 1
---
# Nucleoid reads list comprehensions as map and filter

prices = [12, 30, 8]
limit = 10
picked = [price * 2 for price in prices if price > limit]
assert(picked, prices.filter(price => price > limit).map(price => price * 2))
assert(picked, [24, 60])
limit = 5
picked
# return: [24,60,16]
---
# Nucleoid preserves cotangent argument dependencies

class Probe
probe = Probe()
probe.angle = 1
probe.extra = 3
ratio = Math.cot(probe.angle, probe.extra)
assert(ratio, 1 / Math.tan(1))
probe.extra = null
assert(ratio, null)
probe.extra = Number.NaN
assert(ratio, 1 / Math.tan(1))
delete probe.angle
assert(ratio, null)
probe.angle = 0
assert(ratio, Number.POSITIVE_INFINITY)
delete probe.extra
assert(ratio, null)
probe.extra = [1, 2]
assert(ratio, Number.POSITIVE_INFINITY)
---
# Nucleoid reads properties of the assigned object with a leading dot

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
# return: "6 for 30"
---
# Nucleoid writes class conditions with any and their rules with all

class Sensor(reading, limit):
    this.reading = reading
    this.limit = limit
all Sensor.alarm = all Sensor.reading > all Sensor.limit
if any Sensor.alarm:
    all Sensor.status is critical
else:
    all Sensor.status is normal
boiler = Sensor(120, 100)
fridge = Sensor(3, 5)
assert([boiler.status, fridge.status], ["critical", "normal"])
fridge.reading = 9
assert(fridge.status, "critical")
assert(any s in Sensor: s.alarm, true)
boiler.reading = 80
[boiler.status, fridge.status]
# return: ["normal","critical"]
---
# Nucleoid reads Python's True and False as booleans until a binding takes the name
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
# return: [true, "boolean"]
---
# Nucleoid sorts lists and populations by key with sortBy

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
# return: "col"
---
# Nucleoid compares two explanations with intersect and except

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
# return: ["price","quantity"]
---
# Nucleoid accepts self parameters in methods and constructors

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
# return: 14
---
# Nucleoid partitions lists and populations with partition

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
# return: "col"
---
# Nucleoid writes one-parameter functions as operator sections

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
# return: [4,0,7]
---
# Nucleoid spells startswith, endswith and join as Python does

files = ["main.py", "test_main.py", "notes.md"]
tests = files.filter(name -> name.startswith("test_"))
scripts = files.filter(name -> name.endswith(".py"))
listing = ", ".join(scripts)
assert(tests, ["test_main.py"])
assert(listing, "main.py, test_main.py")
files.push("setup.py")
assert(listing, "main.py, test_main.py, setup.py")
listing == scripts.join(", ")
# return: true
---
# Nucleoid pads strings with padStart and padEnd

ids = ["7", "42"]
codes = ids.map(id -> id.padStart(3, "0"))
rows = ids.map(id -> id.padEnd(4, ".") + "|")
assert(codes, ["007", "042"])
assert(rows, ["7...|", "42..|"])
ids.push("123")
assert(codes, ["007", "042", "123"])
rows[2]
# return: "123.|"
---
# Nucleoid names the nodes of selections with nodes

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
# return: ["base","price","qty"]
---
# Nucleoid multiplies lists and populations with product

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
# return: 1
---
# Nucleoid repeats statements a counted number of times

class Account(balance):
    this.balance = balance
savings = Account(100)
years = 3
repeat years:
    savings.balance = savings.balance * 1.5
assert(savings.balance, 337.5)
years = 10
savings.balance
# return: 337.5
---
# Nucleoid spells size, len and isEmpty as Java, Kotlin and Rust do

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
# return: true
---
# Nucleoid reads first and last elements as Kotlin and Rust do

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
# return: [null,null]
---
# Nucleoid converts case as Kotlin, Rust and Swift do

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
# return: ["STRASSE","école","OK"]
---
# Nucleoid runs finally clauses as Python, JavaScript and Java do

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
# return: 2
---
# Nucleoid joins two explanations with union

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
# return: ["rate","price","quantity","fee"]
---
# Nucleoid gives the values of selections with holds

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
# return: [[4,20,3],[60,65]]
---
# Nucleoid reads Python except clauses as catch clauses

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
# return: 0
---
# Nucleoid measures the spread of lists and populations with variance and stdev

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
# return: 2.6666666666666665
---
# Nucleoid finds the quantiles of lists and populations with quantile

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
# return: 4.75
---
# Nucleoid walks lists from a position with stepped slices

route = ["Harbor", "Mill", "Oak", "Central", "Park", "Airport"]
here = 2
ahead = route[here::2]
back = route[here::-1]
assert([ahead, back], [["Oak", "Park"], ["Oak", "Mill", "Harbor"]])
here = 3
assert([ahead, back], [["Central", "Airport"], ["Central", "Oak", "Mill", "Harbor"]])
route.shift()
[ahead, back]
# return: [["Park"],["Park","Central","Oak","Mill"]]
---
# Nucleoid repeats statements until a condition holds

days = [1, 2, 4, 5]
today = 2
open = days.includes(today)
repeat: today += 1
until open
assert([today, open], [4, true])
days.push(3)
today
# return: 4
---
# Nucleoid keeps the ends of selections with origins and outcomes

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
# return: [["subtotal","fee"],["unit","fee"]]
---
# Nucleoid zips lists and populations with zip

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
# return: [2,-2,1]
---
# Nucleoid reverses lists, populations and strings as Kotlin, Swift and JavaScript do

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
# return: ["desserts","éfac","b😀a"]
---
# Nucleoid lists the edges of selections with edges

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
# return: [[["subtotal","total"],["shipping","total"],["price","subtotal"],["qty","subtotal"],["price","shipping"]],[["price","subtotal"],["qty","subtotal"],["price","shipping"],["subtotal","total"],["shipping","total"]]]
---
# Nucleoid flattens nested lists with flat

pallets = [[["bolt", "nut"], ["gear"]], [["cog"]]]
crates = pallets.flat()
parts = pallets.flat(2)
assert(crates, [["bolt", "nut"], ["gear"], ["cog"]])
assert(parts, ["bolt", "nut", "gear", "cog"])
pallets.push([["pin"], ["rod", "nib"]])
assert(parts, ["bolt", "nut", "gear", "cog", "pin", "rod", "nib"])
crates.length
# return: 5
---
# Nucleoid tests membership with in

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
# return: false
---
# Nucleoid states universal claims with every and is

class Human(name: str):
    this.name = name
every Human is mortal
socrates = Human("Socrates")
every Human.legs is 2
assert([socrates.mortal, socrates.legs], [true, 2])
assert(every h in Human: h.mortal, true)
plato = Human("Plato")
plato.mortal = false
assert(every h in Human: h.mortal, false)
socrates.mortal
# return: true
---
# Nucleoid abbreviates membership tests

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
# return: true
---
# Nucleoid iterates named strings without a suite colon

text = "cab"
letters = []
for text
    letters.push(it)
assert(letters, ["c", "a", "b"])
assert(letters.join(""), text)
---
# Nucleoid classifies live strings with Rust boundary names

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
# return: [true,true]

---

# Nucleoid keeps a portfolio's mean return growth and return levels live with the NumPy and pandas names mean prod and unique

returns = [0.5, 0.25, 0.5]
typical = returns.mean()
growth = returns.prod(r -> 1 + r)
levels = returns.unique()
assert([typical, growth, levels], [0.4166666666666667, 2.8125, [0.5, 0.25]])
returns.push(1)
[typical, growth, levels]
# return: [0.5625,5.625,[0.5,0.25,1]]

---

# Nucleoid collects and selects live collections with Ruby spellings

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
# return: ["ada","bo"]

---

# Nucleoid keeps a leaderboard live with the Ruby names sort_by max_by min_by flat_map uniq find_index and detect

scores = [{who: "ana", pts: 7, teams: ["red"]}, {who: "bo", pts: 9, teams: ["blue", "red"]}, {who: "cy", pts: 7, teams: ["blue"]}]
board = scores.sort_by(s -> -s.pts).map(s -> s.who)
leader = scores.max_by(s -> s.pts).who
trailer = scores.min_by(s -> s.pts).who
teams = scores.flat_map(s -> s.teams).uniq()
assert: [board, leader, trailer, teams], [["bo", "ana", "cy"], "bo", "ana", ["red", "blue"]]
scores.push({who: "di", pts: 12, teams: ["green"]})
[board, leader, trailer, teams, scores.find_index(s -> s.pts > 8), scores.detect(s -> s.pts == 7).who]
# return: [["di","bo","ana","cy"],"di","ana",["red","blue","green"],1,"ana"]

---

# Nucleoid keeps a word's letters live with chars toCharArray and ToCharArray

word = "rust"
letters = word.chars()
spaced = word.toCharArray().join(" ")
backwards = word.ToCharArray().reverse().join("")
assert: [letters, spaced, backwards], [["r", "u", "s", "t"], "r u s t", "tsur"]
word = "kotlin"
[letters.length, spaced, backwards]
# return: [6,"k o t l i n","niltok"]

---

# Nucleoid keeps fabs absolute values live

reading = -3.5
def magnitude(value) => Math.fabs(value)
absolute = magnitude(reading)
assert(absolute, 3.5)
reading = -0
assert(1 / absolute, Number.POSITIVE_INFINITY)
reading = 4
assert(absolute, Math.abs(reading))
absolute
# return: 4
---
# Nucleoid builds an instance from unknown constructor arguments

class Shape(type):
    this.type = type
shape1 = Shape(type="SQUARE", color="RED")
assert(shape1, {"id": "shape1", "type": "SQUARE", "color": "RED"})
shape1.color
# return: "RED"
---
# Nucleoid writes consecutive integers as range literals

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
# return: [-1,0,1,2,3]
---
# Nucleoid removes an instance with every property it holds through its class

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
# return: 2
---
# Nucleoid keeps reasoning distances live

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
# return: 3
---
# Nucleoid clears every instance of a class with the properties they hold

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
# return: ["yard"]
---
# Nucleoid keeps reasoning entries live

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
# return: [["total",8],["fee",4]]
---
# Nucleoid removes the instances of a class that meet a condition with the properties they hold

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
# return: ["bo","di"]
---
# Nucleoid runs a guarded loop over the instances that meet its guard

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
# return: 10
---
# Nucleoid creates an instance from the entries of the object a query finds

class Order
$Order.total = $Order.qty * $Order.price
quotes = [{sku: "pen" qty: 3 price: 2}, {sku: "ink" qty: 1 price: 9}]
order = Order.from(quotes.find(q -> q.price > 5))
quotes[1].qty = 4
[order, quotes[1]]
# return: [{"id":"order","price":9,"qty":1,"sku":"ink","total":9},{"price":9,"qty":4,"sku":"ink"}]
---
# Nucleoid gives the orders of one buyer the one customer that it finds or creates

class Customer
class Order
$Order.customer = Customer.findOrCreate({name: $Order.buyer})
Order(buyer="Bo Chen").buyer = "Ann Lee"
[Order[0].customer == Order(buyer="Ann Lee").customer, Customer.length]
# return: [true,2]
---
# Nucleoid separates named arguments by spaces or line breaks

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
# return: 17
---
# Nucleoid separates the argument rows of a call with semicolons

class Room
Room(
    beds=2, rate=40;
    beds=1, rate=30
).sum(room -> room.beds * room.rate)
# return: 110
---
# Nucleoid follows a ring of references around to its start with transitive paths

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
# return: [4,4]
---
# Nucleoid follows doors and stairs around a ring of rooms back to its start with a multi-property path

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
# return: 4
---
# Nucleoid reads a column that a function parameter chooses with a multi-axis subscript

grid = [[1, 2, 3], [4, 5, 6]]
def column(c) => grid[:, c]
assert: [column(0), column(2)], [[1, 4], [3, 6]]
grid.push([7, 8, 9])
column(1)
# return: [2,5,8]
---
# Nucleoid adds fractions with destructured list parameters

cups = [[1, 2], [1, 3]]
total = cups.reduce(([a, b], [c, d]) -> [a * d + c * b, b * d])
assert: total, [5, 6]
cups.push([1, 4])
total
# return: [26,24]
---
# Nucleoid totals a cart and bounds bids with the Kotlin names sumOf maxOf and minOf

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
# return: [20,65,25]
---
# Nucleoid totals readings in batches with chunk

readings = [4, 8, 4, 16, 23]
totals = readings.chunk(2).map(b -> b.sum())
assert: totals, [12, 20, 23]
readings.push(42, 7)
totals
# return: [12,20,65,7]
---
# Nucleoid checks an image name and readings with the Swift names hasPrefix hasSuffix and allSatisfy

image = "img_042.png"
kind = [image.hasPrefix("img_"), image.hasSuffix(".png")]
readings = [21, 19]
steady = readings.allSatisfy(r -> r > 20)
assert: [kind, steady], [[true, true], false]
image = "img_042.jpg"
readings = []
[kind, steady]
# return: [[true,false],true]
---
# Nucleoid writes the properties a class level conditional sets with a leading dot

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
# return: ["gray",12]
---
# Nucleoid states that no open team lacks a lead with nested none quantifiers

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
# return: false
---
# Nucleoid states that every team has exactly one lead with nested one quantifiers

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
# return: false
---
# Nucleoid turns a grid a quarter clockwise with reverse and transpose

grid = [[1, 2, 3], [4, 5, 6], [7, 8, 9]]
turned = grid.reverse().transpose()
assert: turned, [[7, 4, 1], [8, 5, 2], [9, 6, 3]]
grid.push([0, 0, 0])
turned
# return: [[0,7,4,1],[0,8,5,2],[0,9,6,3]]
---
# Nucleoid finds the summits among consecutive heights with windows

heights = [2, 5, 3, 4]
summits = heights.windows(3).filter(w -> w[1] == w.max())
assert: summits, [[2, 5, 3]]
heights.push(1)
summits
# return: [[2,5,3],[3,4,1]]
---
# Nucleoid keeps a live copy and a snapshot of readings with copy and toList

readings = [21, 19, 24]
live = readings.copy()
before = readings.value.toList()
readings.push(18)
assert: [live, before], [[21, 19, 24, 18], [21, 19, 24]]
live.sort((a, b) -> a - b)
[readings, live]
# return: [[21,19,24,18],[18,19,21,24]]
---
# Nucleoid keeps readings live with the LINQ names Where Any Count and Average

readings = [21, 19, 24, 18]
warm = readings.Where(r => r > 20)
hot = readings.Any(r => r > 25)
assert: [warm, hot, readings.Count(), readings.Count(r => r > 20)], [[21, 24], false, 4, 2]
readings.push(26)
[warm, hot, readings.Average()]
# return: [[21,24,26],true,21.6]
---
# Nucleoid keeps readings live with the C# List names FindAll Exists FindIndex IndexOf and LastIndexOf

readings = [21, 19, 24, 19]
warm = readings.FindAll(r => r > 20)
hot = readings.Exists(r => r > 25)
assert: [warm, hot, readings.FindIndex(r => r < 20), readings.IndexOf(19)], [[21, 24], false, 1, 1]
readings.push(26)
[warm, hot, readings.LastIndexOf(19)]
# return: [[21,24,26],true,3]
---
# Nucleoid keeps scores live with the Kotlin names subList joinToString indexOfFirst and indexOfLast

scores = [7, 12, 9, 15, 12]
middle = scores.subList(1, 4).joinToString(" ")
firstHigh = scores.indexOfFirst(s -> s > 10)
assert: [middle, firstHigh, scores.indexOfLast(s -> s > 10)], ["12 9 15", 1, 4]
scores = [11, 4, 8, 30]
[middle, firstHigh]
# return: ["4 8 30",0]
---
# Nucleoid keeps a scoreboard's text live with toString to_string and ToString

score = 3
lives = [1, 1, 0]
line = [score.toString(), lives.to_string()]
assert: line, ["3", "1,1,0"]
score = 10
lives.pop()
[line, (score > 5).ToString()]
# return: [["10","1,1"],"true"]
---
# Nucleoid builds linked steps with an indexed repeat loop and keeps the last index

class Step
repeat 3 as k: Step(n=k, prev=Step.at(-1))
assert: Step.at(-1).prev.prev.n, 0
k
# return: 2
---
# Nucleoid counts the instances that meet a condition with a count description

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
# return: 2
---
# Nucleoid tiles a grid across and down with repeat

k = 2
floor = [[1, 2], [3, 4]].repeat(k).map(row -> row.repeat(k))
assert: floor, [[1, 2, 1, 2], [3, 4, 3, 4], [1, 2, 1, 2], [3, 4, 3, 4]]
k = 3
floor
# return: [[1,2,1,2,1,2],[3,4,3,4,3,4],[1,2,1,2,1,2],[3,4,3,4,3,4],[1,2,1,2,1,2],[3,4,3,4,3,4]]
---
# Nucleoid refers to the one instance that meets a condition with a definite description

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
# return: null
---
# Nucleoid states how many instances meet a condition with at least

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
# return: false
---
# Nucleoid states what share of instances meet a condition with a percentage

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
# return: true
---
# Nucleoid writes a grid row by row with semicolons and keeps it live

a = 2
grid = [a, 0; 0, a]
assert: grid, [[2, 0], [0, 2]]
a = 5
grid
# return: [[5,0],[0,5]]
---
# Nucleoid refers to the first and last instances that meet a condition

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
# return: [{"id":"a","at":18},null]
---
# Nucleoid picks properties of an instance into a live record

class Person
ann = Person(name="Ann", age=36, city="Oslo")
card = ann.{name, age}
assert: card, {name: "Ann", age: 36}
ann.age = 37
card
# return: {"name":"Ann","age":37}
---
# Nucleoid lists the instances that meet a condition with a plural description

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
# return: 3
---
# Nucleoid states that most instances meet a condition with most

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
# return: true
---
# Nucleoid shifts every row of a grid a live number of places with rotateLeft

grid = [[1, 2, 3], [4, 5], []]
shift = 1
shifted = grid.map(row -> row.rotateLeft(shift))
assert: shifted, [[2, 3, 1], [5, 4], []]
shift = -4
shifted
# return: [[3,1,2],[4,5],[]]
---
# Nucleoid restricts a quantifier to the members that pass its guard

class Order
Order(paid=true, shipped=true)
late = Order(paid=false, shipped=false)
done = every o in Order if o.paid: o.shipped
assert: done, true
late.paid = true
assert: done, false
late.shipped = true
done
# return: true
---
# Nucleoid strips the leading zeros of every row of a grid with dropWhile

grid = [[0, 0, 3, 0], [5], [0, 0]]
trimmed = grid.map(row -> row.dropWhile(c -> c == 0))
assert: trimmed, [[3, 0], [5], []]
grid.push([0, 7])
trimmed
# return: [[3,0],[5],[],[7]]
---
# Nucleoid quantifies over several binder groups at once

slots = [{start: 9, end: 11}, {start: 13, end: 15}]
breaks = [{start: 11, end: 12}]
open = every s in slots, b in breaks: s.end <= b.start or b.end <= s.start
assert: open, true
breaks.push({start: 14, end: 16})
open
# return: false
---
# Nucleoid lists the running totals of every row of a grid with cumsum

grid = [[1, 2, 3], [4, 5, 6]]
rows = grid.map(row -> row.cumsum())
assert: rows, [[1, 3, 6], [4, 9, 15]]
grid.push([0, 1, 0])
rows
# return: [[1,3,6],[4,9,15],[0,1,1]]
---
# Nucleoid throws from the else branch of an expression bodied function

def inverse n => 1 / n if n else throw "no inverse of " + n
try: inverse(0) catch: [error, inverse(4)]
# return: ["no inverse of 0",0.25]
---
# Nucleoid assigns comma separated values as one list

width = 4
size = width, width * 2
assert: size, [4, 8]
width = 5
size
# return: [5,10]
---
# Nucleoid returns comma separated values as one list

stock = {pens: 5}
if stock.pens < 0: throw "out of pens"
def attempt(change): try: return change(), null catch: return null, error
sell = lambda: stock.pens -= 3
assert: attempt(sell), [2, null]
assert: attempt(sell), [null, "out of pens"]
stock.pens
# return: 2
---
# Nucleoid states that no two members share a key with all distinct

class Commit
Commit(id="4f2a")
Commit(id="4f9c")
Commit(id="7b1d")
unique = k -> all distinct c in Commit: c.id[:k]
assert: unique(2), false
assert: unique(3), true
Commit(id="7b14")
unique(3)
# return: false
---
# Nucleoid interpolates f-strings and string templates

first = "Ada"
count = 3
greeting = f"Hi {first}, you have {count} new messages"
note = "$first has ${count * 2} points"

assert(greeting, "Hi Ada, you have 3 new messages")
assert(note, "Ada has 6 points")

count = 4

assert(greeting, "Hi Ada, you have 4 new messages")
assert(note, "Ada has 8 points")
---
# Nucleoid states that every member gives the same key with all equal

words = ["prefix", "prefab", "press"]
shared = k -> all equal w in words: w[:k]
assert: [shared(3), shared(4)], [true, false]
words.pop()
assert: shared(4), true
words.push("pretty")
[shared(3), shared(4)]
# return: [true,false]
---
# Nucleoid states that every two neighbors meet a condition with all consecutive

temps = [12, 14, 13, 17]
steady = k -> all consecutive a, b in temps: Math.abs(b - a) <= k
crosses = k -> any consecutive a, b in temps: a < k and b >= k
assert: [steady(2), steady(4), crosses(15)], [false, true, true]
temps.pop()
assert: [steady(2), crosses(15)], [true, false]
temps.push(10)
[steady(2), steady(3), crosses(13)]
# return: [false,true,true]
---
# Nucleoid trims one side of a string with trimStart and trimEnd

line = "  total = 0 \n"
code = line.trimStart()
saved = line.trimEnd()
assert: code, "total = 0 \n"
assert: saved, "  total = 0"
line = "\t"
[code, saved]
# return: ["",""]
---
# Nucleoid interpolates lists and objects as JSON

scores = [[2, 2], [2, 3]]
item = {name: "pen", tags: ["blue"]}
message = f"Scores: {scores}"
summary = "Item: $item"

assert(message, "Scores: [[2,2],[2,3]]")
assert(summary, 'Item: {"name":"pen","tags":["blue"]}')

item.tags.push("red")

assert(summary, 'Item: {"name":"pen","tags":["blue","red"]}')
---
# Nucleoid interpolates double braces in quoted strings

scores = [[2, 2], [2, 3]]
name = "Lions"
message = 'Scores: {{scores}}'
label = "{{name}}: {{scores.length}} games"
json = '{"games":2}'

assert(message, "Scores: [[2,2],[2,3]]")
assert(label, "Lions: 2 games")
assert(json, '\{"games":2\}')

scores.push([3, 3])

assert(label, "Lions: 3 games")
assert(message, "Scores: [[2,2],[2,3],[3,3]]")
---
# Nucleoid pads strings with rjust, ljust, PadLeft and PadRight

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
# return: 11
---
# Nucleoid keeps Euclidean lengths live with Math.hypot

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
# return: 29
---
# Nucleoid separates two explanations with xor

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
# return: ["rate","price","fee"]
---
# Nucleoid negates membership tests with !in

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
# return: false
---
# Nucleoid preserves secant argument dependencies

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
# return: 1
---
# Nucleoid preserves cosecant argument dependencies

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
# return: 1
---
# Nucleoid preserves sign copying argument dependencies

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
# return: 1
---
# Nucleoid preserves squaring argument dependencies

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
# return: 1
---
# Nucleoid keeps nullish assignment guards isolated

paid = false
stock = 4
chosen = null
if paid:
    chosen ??:= stock
paid = true
assert(chosen, 4)
stock = 9
assert(chosen, 4)
chosen = null
assert(chosen, null)
paid = false
assert(chosen, null)
paid = true
assert(chosen, 9)
stock = 12
assert(chosen, 9)
1
# return: 1

---

# Nucleoid keeps reasoning input counts reactive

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
# return: 1
---
# Nucleoid preserves cubing argument dependencies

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
# return: 1
---
# Nucleoid unwinds deferred suites in reverse order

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
# return: 1
---
# Nucleoid nests newline separated lists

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
# return: 1
---
# Nucleoid keeps truthy assignment guards isolated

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
# return: 1
---
# Nucleoid keeps number led object values reactive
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
# return: 1
---
# Nucleoid keeps isolated selections live across dependency changes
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
# return: 1
```
