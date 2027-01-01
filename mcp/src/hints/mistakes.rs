pub(super) struct Mistake {
    pub(super) message: &'static str,
    pub(super) line: &'static str,
    pub(super) hint: &'static str,
}

const ANY: &str = "";
const SEARCH: &str = r"^(solve|maximize|minimize)\b";

const fn mistake(message: &'static str, line: &'static str, hint: &'static str) -> Mistake {
    Mistake {
        message,
        line,
        hint,
    }
}

pub(super) const CAPTURE: &str = "This is a parameter, and an arrow or a comprehension cannot read a parameter of the function or arrow around it. A description or quantifier can: `those r in Room: r.temp > limit`, `any w in Worker: w.skill == t.skill`. So can a rule, where a leading dot reads the instance at hand: `every Task.helpers = Worker.filter(w => w.skill == .skill)`.";

pub(super) const MISTAKES: &[Mistake] = &[
    mistake(
        r"^(let|const|var|val|mut) is not defined",
        ANY,
        "Names need no keyword. Write `x = 1`.",
    ),
    mistake(
        r"^(def|fn|func|fun|async|await) is not defined",
        ANY,
        "Write `def f(x): return x + 1`. Everything runs in order, so there is nothing to await.",
    ),
    mistake(
        r"^(print|println|printf|console|log|System|echo) is not defined",
        ANY,
        "There is no output. The value of the last line is the result, and `[a, b]` returns several.",
    ),
    mistake(
        r"^(while|repeat|suppose|together|if|when|switch|match|class) is not defined",
        ANY,
        "A block is a colon and an indented body: `while x < 3: x := x + 1`.",
    ),
    mistake(r"^len is not defined", ANY, "Write `xs.length`."),
    mistake(
        r"^(range|enumerate|zip) is not defined",
        ANY,
        "Write `0..<3` for the list 0, 1, 2 and `repeat 3 as i:` for a loop. Lists have `xs.zip(ys)`.",
    ),
    mistake(
        r"^(sum|sorted|reversed|filter|map|list|reduce) is not defined",
        ANY,
        "These are methods: `xs.sum()`, `xs.sortBy(x => x)`, `xs.filter(x => x > 1)`, `xs.map(x => x + 1)`.",
    ),
    mistake(
        r"^(max|min|abs|round|floor|ceil|sqrt|pow|math) is not defined",
        ANY,
        "Write `Math.max(a, b)` for numbers, `xs.max()` for a list and `Room.maxBy(.temp)` for the item with the largest value.",
    ),
    mistake(
        r"^(str|int|float|bool|parseInt|parseFloat) is not defined",
        ANY,
        "Write `String(x)`, `Number(x)` or `Boolean(x)`.",
    ),
    mistake(
        r"^(dict|set|Set|Map|tuple) is not defined",
        ANY,
        "There are lists and objects. Write `xs.distinct()` for unique values, and keep keyed records as instances of a class.",
    ),
    mistake(
        r"^(import|from|require|include|using) is not defined",
        ANY,
        "There are no modules. Everything is built in, such as `Math.sqrt(16)`.",
    ),
    mistake(
        r"^JSON is not defined",
        ANY,
        "Results are JSON already. Return the value itself.",
    ),
    mistake(r"^del is not defined", ANY, "Write `delete x`."),
    mistake(r"^raise is not defined", ANY, "Write `throw \"reason\"`."),
    mistake(
        r"^assert is not defined",
        ANY,
        "Write `assert: total, 60` to check that two values are equal.",
    ),
    mistake(
        r"^(isinstance|instanceof|type) is not defined",
        ANY,
        "Write `hall in Room` to ask whether an instance belongs to a class.",
    ),
    mistake(
        r"^is is not defined",
        ANY,
        "Compare with `==`, also with `null`: `y = x == null`.",
    ),
    mistake(
        r"^(break|continue) is not defined",
        ANY,
        "A loop has no `break` or `continue`. Put the condition into it, as in `while x < 3: x := x + 1`, or search with `solve x in 0..<10: x * 5 >= 24`.",
    ),
    mistake(
        r"^this is not defined",
        ANY,
        "Only a rule can read `this` or a leading dot. In the body of a class every property starts with `this.`, as in `class Box(this.w): this.area = .w * 2`. After the class it is `every Room.hot = .temp > 30`.",
    ),
    mistake(
        r"^(it|_) is not defined",
        ANY,
        "Name the parameter: `Room.filter(r => r.temp > 20)`.",
    ),
    mistake(
        r"^(any|all|some|forall|exists|always|never) is not defined",
        ANY,
        "The quantifiers are `all`, `any`, `none`, `at least 2` and `exactly 1`: `all r in Room: r.temp > 10`.",
    ),
    mistake(
        r"(found '\{'|'then')",
        ANY,
        "A block is a colon and an indented body: `if x > 3:`. Braces are only for the body of a function and for objects.",
    ),
    mistake(
        r"^Expected a name but found '\('",
        r"^for\b",
        "Write `for room in Room:`, without parentheses, or `repeat 3 as i:` to count 0, 1, 2.",
    ),
    mistake(
        r"^Expected a property but found '\.'",
        r"^for\b",
        "`for` visits instances. Count with `repeat 3 as i:`, which gives 0, 1, 2.",
    ),
    mistake(
        r"^Expected a property but found number",
        r"\d\s*\.\.\s*\d",
        "A range leaves its end out: `1..<6` is 1 to 5.",
    ),
    mistake(
        r"^Unexpected ('\.'|end of)",
        SEARCH,
        "The goal is one condition on the same line: `solve a in 0..<21: b > 8`. The rules of the world compute everything it needs.",
    ),
    mistake(
        r"^(Unexpected end of|Unexpected keyword 'throw'|Expected ':' but found)",
        r"^(if|elif)\s+(any|all|no|none)\b",
        "The condition stands between the instances and the action: `if any r in Room: r.temp > 40: throw \"too hot\"`, or for two `if any a in Room, b in Room: a != b and a.name == b.name: throw \"twice\"`.",
    ),
    mistake(
        r"^Unexpected end of",
        r"^(every|each|all|any)\b.*:$",
        "`every` takes no block. Go through the instances with `for room in Room: room.hot := true`, or state a rule for all of them: `every Room.hot = .temp > 30`.",
    ),
    mistake(
        r"^Unexpected '\.'",
        r"^\.\w+\s*([:+*/-]?=)[^=]",
        "Write `every Room.hot = .temp > 30`. In the body of a class it is `this.hot = .temp > 30`.",
    ),
    mistake(
        r"^Unexpected '\.'",
        r"^\.",
        "Keep a chain of calls on one line.",
    ),
    mistake(
        r"^Unexpected '\.'",
        r"\?\.",
        "Write `a.b`, which is null when `a` is null, and `a.b ?? 0` for another default.",
    ),
    mistake(
        r"^Unexpected '\.'",
        r"\.\.\.",
        "Only an object takes a spread: `q = {...o, b: 2}`. For lists write `xs.concat([4])`.",
    ),
    mistake(
        r"^Unexpected '\.'",
        r"[(,]\s*[!-]?\.\w+",
        "In a call, a leading dot only names a property, as in `Room.map(.name)`. Compute in an arrow: `Room.filter(r => r.temp > 20)`.",
    ),
    mistake(
        r"^Unexpected '\.'",
        r"(^|[^\w)\]])\.[a-z_]",
        "A leading dot reads the instance that a rule is about, as in `every Room.hot = .temp > 30`. Elsewhere name the instance: `y = hall.temp * 2`.",
    ),
    mistake(r"^Unexpected end of", r"(\+\+|--);?$", "Write `x += 1`."),
    mistake(
        r"^Unexpected end of",
        r"([-+*/<>=&|]|\band|\bor)$",
        "Keep an expression on one line. Only a list or the arguments of a call can run over several.",
    ),
    mistake(
        r"^Expected a key but found an indented block",
        ANY,
        "Write the object on one line: `x = {a: 1, b: 2}`.",
    ),
    mistake(
        r"^(Unexpected ':'|Expected ':' but found '\.')",
        r"\{[^}]*:[^}]*\bfor\b",
        "There is no comprehension for objects. Make a list of pairs: `[[r.name, r.temp] for r in Room]`.",
    ),
    mistake(
        r"^Unexpected ':'",
        r"\bobj:\d",
        "An id such as obj:4 is no name. Reach an instance through its class: `Room.find(r => r.name == \"hall\")`, or by its position: `Room[0]`.",
    ),
    mistake(
        r"^Unexpected ':'",
        r"^suppose\b[^:]*:=",
        "`suppose` takes `=`: `suppose hall.temp = 30: hall.temp > 20`.",
    ),
    mistake(
        r"^Unexpected ':'",
        r"^\{",
        "On a line of its own an object needs parentheses: `({a: 1})`.",
    ),
    mistake(
        r"^(Unexpected ':'|Expected '\)' but found ':')",
        r"\b[A-Z]\w*\s*[({]\s*\w+\s*:",
        "Name the arguments with `=`: `Room(name=\"attic\", temp=18)`.",
    ),
    mistake(
        r"^Unexpected (':'|keyword 'else')",
        r"^when\b",
        "An event rule has one condition: `when x > 3: a += 1`. For several cases write `if`, `elif` and `else`.",
    ),
    mistake(
        r"^Unexpected keyword 'else'",
        r"^(else|elif)\b",
        "An `else` or `elif` follows its `if` directly. No other statement has one: `if x > 3: a := 5 else: a := 6`.",
    ),
    mistake(
        r"^Unexpected ':'",
        r#"^("[^"]*"|'[^']*'|-?\d[\d.]*)\s*:"#,
        "A statement cannot start with a value and a colon. For several cases write `if`, `elif` and `else`. An object on lines of its own needs parentheses: `({a: 1})`.",
    ),
    mistake(
        r"^An event rule can stand only at the top level",
        ANY,
        "State it once, outside every block. With a class in its condition it stands for each instance: `when any Room.temp > 30: .hot := true`.",
    ),
    mistake(
        r"^Unexpected ':'",
        r"^(def\b.*->|\w+\s*:\s*\w+\s*=)",
        "Leave out the type. Write `def f(x):` and `x = 5`.",
    ),
    mistake(
        r"^Unexpected ':'",
        r"^(match|switch|case)\b",
        "Write `if`, `elif` and `else`.",
    ),
    mistake(
        r"^Unexpected ':'",
        r"^(rule|constraint|require|invariant|every)\b",
        "A rule is `every Room.hot = .temp > 30`, and one with a condition `every Room.fee = .temp * 2 if .temp > 30 else 0`. A constraint is `if any Room.temp > 40: throw \"too hot\"`.",
    ),
    mistake(
        r"^Expected '\]' but found (':'|identifier 'where')",
        r"\bfor\b",
        "A comprehension filters with `if`, and not with `:` or `where`: `[r.name for r in Room if r.temp > 20]`.",
    ),
    mistake(
        r"^Expected ':' but found",
        r"\{[^:]*\}",
        "There are no sets. Write a list: `xs = [1, 2]`, and `xs.distinct()` to drop the repeats.",
    ),
    mistake(
        r"^Expected ':' but found end of",
        r"^(all|any|every|each|no|none|some)\b",
        "The condition comes after a colon: `all r in Room: r.temp > 10`. That every value is different is `Room.map(.name).distinct().length == Room.length`.",
    ),
    mistake(
        r"^Expected ':' but found end of",
        r"^class\b",
        "A class with a body needs a colon: `class Box(this.w): this.area = .w * 2`. A class without a body is easier. Its rules follow on lines of their own: `every Room.hot = .temp > 30`.",
    ),
    mistake(
        r"^Expected ':' but found end of",
        ANY,
        "The line before an indented block ends with a colon: `if x > 3:`.",
    ),
    mistake(
        r"^Unexpected keyword 'if'",
        ANY,
        "A value that depends on a condition is `y = 1 if x > 3 else 2` or `y = x > 3 ? 1 : 2`.",
    ),
    mistake(
        r"^(Unexpected ','|Expected a property but found '\.')",
        r"=\s*(solve|maximize|minimize)\b",
        "A search stands on a line of its own and sets its variable: `solve a in 0..<21: b > 8`. Read `a` on the next line.",
    ),
    mistake(
        r"^Unexpected ','",
        ANY,
        "Put several values into a list: `[x, total]`.",
    ),
    mistake(
        r"^Unexpected ':' in f-string",
        ANY,
        "An f-string takes no format. Write `f\"{x.toFixed(2)}\"` for two decimals.",
    ),
    mistake(
        r"^Expected '\]' but found keyword 'for'",
        ANY,
        "A comprehension takes one `for`. Describe the inner items instead: `[(those w in Worker: w.skill == t.skill) for t in Task]`.",
    ),
    mistake(
        r"^Expected '\)' but found keyword 'for'",
        ANY,
        "Only `any`, `all`, `sum`, `min`, `max` and `join` take a generator, and it needs no parentheses of its own: `sum(r.temp for r in Room)`. Everywhere else write a list: `[r.temp for r in Room].length`, `[r.temp for r in Room].sortBy(x => x)`.",
    ),
    mistake(
        r"^Expected '\)' but found (':'|identifier 'where')",
        r"\([^()]*\bfor\b",
        "A generator filters with `if`, and not with `:` or `where`: `any(r.temp > 20 for r in Room if r.floor == 1)`.",
    ),
    mistake(
        r"^(Expected 'in' or 'of' but found ','|Expected a name but found '\(')",
        r"[(\[].*\bfor\b",
        "One name stands for each item: `sum(p[0] * p[1] for p in xs.zip(ys))`.",
    ),
    mistake(
        r"^Expected '\)' but found ','",
        r"\(([^(),]|\([^(),]*\))*\bfor\b([^(),]|\([^()]*\))*,",
        "A generator is the only argument of its call, so `min` and `max` take no `default` and no `key`. Write `max(r.temp for r in Room) if Room.length > 0 else 0`, or `Room.maxBy(.temp)` for the item with the largest value.",
    ),
    mistake(
        r"^Expected '\)' but found ','",
        ANY,
        "Parentheses hold one value. Several make a list, as in `xs = [1, 2]`, and an instance is created by its class: `attic = Room(\"attic\", 12)`.",
    ),
    mistake(
        r"^Unexpected keyword 'in'",
        ANY,
        "The quantifiers are `all`, `any`, `none`, `at least 2` and `exactly 1`, and `count r in Room: r.temp > 20` counts. Sums are methods: `Room.sum(.temp)`.",
    ),
    mistake(
        r"^Cannot assign to \[",
        ANY,
        "Assign one name a line: `y = 1`.",
    ),
    mistake(
        r"^Cannot assign to .*\[",
        ANY,
        "An item cannot be assigned. Make a new list: `xs := [9 if i == 0 else xs[i] for i in 0..<xs.length]`. Keep keyed records as instances of a class.",
    ),
    mistake(
        r"^Expected a scalar literal parameter default",
        r"=\s*[\[{]",
        "A default is a number, a text, `true`, `false` or `null`. Give every instance its list in the call, an empty one too: `Task(\"a\", needs=[])`. A rule that reads null gives null.",
    ),
    mistake(
        r"^Expected a scalar literal parameter default",
        ANY,
        "A default is a number, a text, `true`, `false` or `null`. A computed property is a rule: `every Room.fee = .temp * 2`.",
    ),
    mistake(
        r"\.toFixed is not a function",
        ANY,
        "Only numbers have `toFixed`, and its result is a text. Turn a text into a number first: `Number(\"2.5\").toFixed(2)`.",
    ),
    mistake(
        r"\.format is not a function",
        ANY,
        "Write an f-string: `f\"{hall.name} is {x}\"`.",
    ),
    mistake(
        r"^number\.\w+ is not a function",
        ANY,
        "This is a number. `+` does not join lists: write `xs.push(4)` for one item and `xs := xs.concat([4, 5])` for several.",
    ),
    mistake(
        r"\.(add|insert|extend|update|union) is not a function",
        ANY,
        "Write `xs.push(4)` for one item and `xs := xs.concat([4, 5])` for several.",
    ),
    mistake(
        r"\.(remove|removeWhere|discard|erase) is not a function",
        ANY,
        "Write `xs := xs.filter(x => x != 4)`. Only a class has `Room.remove(hall)`.",
    ),
    mistake(
        r" is not a function$",
        ANY,
        "Look at the value first, because it may be null. Lists and classes have `filter`, `map`, `sortBy`, `every`, `some`, `sum`, `average`, `max`, `maxBy`, `distinct` and `reverse`, lists also `concat`, `flat`, `indexOf`, `slice` and `join`. Find the rest with nucleoid_docs.",
    ),
    mistake(
        r"^count expects a function",
        ANY,
        "Count all with `Room.length`, and some with `count r in Room: r.temp > 20`.",
    ),
    mistake(
        r" is not a collection$",
        ANY,
        "`+` does not join lists: write `xs.push(4)` for one item and `xs := xs.concat([4, 5])` for several. The keys of an object are `Object.keys(o)`.",
    ),
    mistake(
        r"^Invalid value assignment target",
        ANY,
        "`:=` needs a name in front, as in `hall.temp := 19`. An instance without a name is changed through a search: `Room.find(r => r.name == \"hall\").temp = 19`. A call such as `Room(\"hall\", 18)` creates another instance.",
    ),
    mistake(
        r"^Cannot use ':=' on a class-level property",
        ANY,
        "A rule for all instances is `every Room.hot = .temp > 30`. To set each of them once, write `for room in Room: room.hot := true`.",
    ),
    mistake(
        r"^Cannot delete object",
        ANY,
        "Remove an instance through its class: `Room.remove(hall)`.",
    ),
    mistake(
        r"^(Step limit exceeded|Loop did not terminate|Repeat count is too large)",
        ANY,
        "This is too much work for one run. Check that the loop ends, state a rule or a sum such as `Room.sum(.temp)` instead of looping, or spread the work over several runs.",
    ),
    mistake(
        r"^Maximum expression depth exceeded",
        ANY,
        "Recursion can only go some dozens of calls deep. Use `repeat 3 as i:`, a `while` loop, or follow a link with `.parents+`.",
    ),
    mistake(
        r"^Circular Dependency",
        ANY,
        "`=` states a rule, and a rule cannot depend on itself. Compute the next value once with `:=`, as in `a := b + 1`. What can be reached through links has a plus sign: `every Task.before = (.needs+)`, where `needs` is a list of tasks.",
    ),
];
