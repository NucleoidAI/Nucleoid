mod common;

use std::io::Write as _;
use std::num::NonZeroU64;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;

use nucleoid::graph::{NodeKey, ShapeKey};
use nucleoid::lang::ast::generator::generate_all;
use nucleoid::lang::ast::{Stmt, parse};
use nucleoid::{ErrorKind, Position, Runtime, Value};
use serde::Deserialize;
use serde_json::json;

const SPEC_TITLES: [&str; 3] = [
    "Nucleoid finds the instance whose entries an object matches or creates it with defaults",
    "Nucleoid matches each entry of the object when it finds or creates an instance",
    "Nucleoid rolls back the instance that a find or create made when its statement fails",
];
const REFERENCE_TITLE: &str =
    "Nucleoid gives the orders of one buyer the one customer that it finds or creates";
const FEATURES_TITLE: &str =
    "A visit that corrects the birth year moves to the record of the patient born then";
const EXAMPLES_TITLE: &str =
    "Posts share the tag that names their topic and each tag counts its posts";

const TWINS: [&str; 6] = [
    "class Team\nclass Player\n$Player.team = Team.find(x -> x.name == $Player.club) ?? Team.from({name: $Player.club, since: $Player.year})\nPlayer(club=\"Red Lions\", year=2019)\np = Player(club=\"Blue Owls\", year=2021)\np.club = \"Red Lions\"\n[p.team == Team[0], p.team.since, Team.length]",
    "class Stock\nclass Line\n$Line.stock = Stock.find(x -> x.sku == $Line.sku and x.size == $Line.size) ?? Stock.from({sku: $Line.sku size: $Line.size})\nLine(sku=\"T-01\", size=\"L\").size = \"M\"\n[Line[0].stock == Line(sku=\"T-01\", size=\"M\").stock, Stock.length]",
    "class City\n$City.code = $City.name.toUpperCase()\nclass Trip\n$Trip.city = City.find(x -> x.name == $Trip.to) ?? City.from({name: $Trip.to})\nTrip(to=\"rome\")\nb = Trip(to=\"oslo\")\ntry: b.to = 7 catch: assert: [error, City.length], [\"TypeError: number.toUpperCase is not a function\", 2]\nb.to = \"rome\"\n[b.city == City[0], City.length]",
    "class Customer\nclass Order\n$Order.customer = Customer.find(x -> x.name == $Order.buyer) ?? Customer.from({name: $Order.buyer})\nOrder(buyer=\"Bo Chen\").buyer = \"Ann Lee\"\n[Order[0].customer == Order(buyer=\"Ann Lee\").customer, Customer.length]",
    "class Patient\nclass Visit\n$Visit.patient = Patient.find(x -> x.name == $Visit.name and x.born == $Visit.born) ?? Patient.from({name: $Visit.name, born: $Visit.born, since: $Visit.day})\nVisit(name=\"Ann Lee\", born=1990, day=1)\nv = Visit(name=\"Ann Lee\", born=2001, day=2)\nv.born = 1990\n[v.patient == Visit[0].patient, v.patient.since, Patient.length]",
    "class Tag\nclass Post\n$Post.tag = Tag.find(x -> x.word == $Post.topic) ?? Tag.from({word: $Post.topic})\n$Tag.posts = Post.count(p -> p.tag == $Tag)\nPost(topic=\"home cooking\")\nPost(topic=\"road trips\").topic = \"home cooking\"\nTag.map(t -> [t.word, t.posts])",
];

const CLASSES: [&str; 5] = [
    "class C",
    "class C(this.name)",
    "class C\n$C.label = $C.name + \"!\"",
    "class C(name): this.name = name.toUpperCase()",
    "class B\nclass C extends B",
];

const SETUP: &str = "n = \"Ann\"\nt = 1\nm = {name: \"Ann\"}\nd = {tier: 3}\ne = null";

const FORMS: [(&str, &str, bool); 12] = [
    (
        "C.findOrCreate({name: n})",
        "C.find(x -> x.name == n) ?? C.from({name: n})",
        true,
    ),
    (
        "C.findOrCreate({name: \"Ann\"})",
        "C.find(x -> x.name == \"Ann\") ?? C.from({name: \"Ann\"})",
        true,
    ),
    (
        "C.findOrCreate({name: n, tier: t})",
        "C.find(x -> x.name == n and x.tier == t) ?? C.from({name: n, tier: t})",
        true,
    ),
    (
        "C.findOrCreate(m)",
        "C.find(x -> x.name == m.name) ?? C.from({...m})",
        true,
    ),
    (
        "C.findOrCreate({name: n}, {tier: 2})",
        "C.find(x -> x.name == n) ?? C.from({name: n, tier: 2})",
        true,
    ),
    (
        "C.findOrCreate({name: n}, d)",
        "C.find(x -> x.name == n) ?? C.from({name: n, ...d})",
        false,
    ),
    (
        "C.findOrCreate({name: n}, {name: \"Bob\"})",
        "C.find(x -> x.name == n) ?? C.from({...{name: n}, ...{name: \"Bob\"}})",
        true,
    ),
    (
        "C.findOrCreate({})",
        "C.find(x -> true) ?? C.from({})",
        true,
    ),
    (
        "C.findOrCreate({name: n}, null)",
        "C.find(x -> x.name == n) ?? C.from({name: n, ...null})",
        true,
    ),
    (
        "C.findOrCreate(m, d)",
        "C.find(x -> x.name == m.name) ?? C.from({...m, ...d})",
        false,
    ),
    (
        "C.findOrCreate({name: n}, e)",
        "C.find(x -> x.name == n) ?? C.from({name: n, ...e})",
        false,
    ),
    (
        "C.findOrCreate({tier: t, name: n})",
        "C.find(x -> x.tier == t and x.name == n) ?? C.from({tier: t, name: n})",
        true,
    ),
];

const POPULATIONS: [&str; 7] = [
    "",
    "C(name=\"Ann\", tier=1)",
    "C(name=\"Bob\", tier=1)",
    "C(name=\"Bob\")\nC(name=\"Ann\", tier=5)\nC(name=\"Ann\", tier=1)",
    "C(name=null)\nC(name=\"Ann\", tier=1)",
    "C(name=\"Ann\", tier=1)\nC(name=null)",
    "C(name=\"ann\", tier=1)",
];

const POSITIONS: [(&str, &str); 15] = [
    ("c = CALL", "[c == C[0], c.name, c.tier]"),
    ("CALL", "C.length"),
    ("o = {}\no.c = CALL", "[o.c.name, o.c.tier]"),
    ("flag = 0\nif CALL.name == \"Ann\": flag = 1", "flag"),
    ("def f() => CALL\nr = f()", "[r.name, r.tier]"),
    ("xs = [1, 2].map(k -> CALL)", "xs.map(x -> x.name)"),
    ("r = suppose c = CALL: [c.name, C.length]", "[r, C.length]"),
    ("try: c = CALL catch: c = error", "[typeof c, c.name, c]"),
    ("label = CALL.name", "label"),
    ("c = true ? CALL : 0", "[c.name, c.tier]"),
    ("xs = [CALL, CALL]", "[xs[0] == xs[1], xs[0].name]"),
    ("c := CALL", "[c.name, c.tier]"),
    ("v = (CALL).tier", "v"),
    ("w = [CALL].length", "w"),
    ("c is CALL", "[c.name, c.tier]"),
];

const CHANGES: [&str; 8] = [
    "C(name=\"Zed\")",
    "n = \"Bob\"",
    "t = 2",
    "m.name = \"Bob\"",
    "d.tier = 9",
    "C[0].name = \"Bob\"",
    "C.remove(C[0])",
    "C.clear()",
];

const POPULATION: &str = "[C.length, C.map(x -> [x.name, x.tier])]";

const RULE_FORMS: [(&str, &str, bool); 4] = [
    (
        "C.findOrCreate({name: $O.k})",
        "C.find(x -> x.name == $O.k) ?? C.from({name: $O.k})",
        true,
    ),
    (
        "C.findOrCreate({name: $O.k}, {tier: $O.t})",
        "C.find(x -> x.name == $O.k) ?? C.from({name: $O.k, tier: $O.t})",
        false,
    ),
    (
        "C.findOrCreate({name: $O.k, tier: $O.t})",
        "C.find(x -> x.name == $O.k and x.tier == $O.t) ?? C.from({name: $O.k, tier: $O.t})",
        true,
    ),
    (
        "C.findOrCreate({name: $O.k}, {label: $O.k + \"?\"})",
        "C.find(x -> x.name == $O.k) ?? C.from({name: $O.k, label: $O.k + \"?\"})",
        true,
    ),
];

const RULE_CHANGES: [&str; 7] = [
    "O[0].k = \"Bob\"",
    "O[2].k = \"Cy\"",
    "C(name=\"Cy\")",
    "C.remove(C[0])",
    "C[0].name = \"Zed\"",
    "O[1].t = 7",
    "O(k=\"Bob\", t=4)",
];

const OWNERS: &str = "O.map(o -> [o.c.name, o.c.tier, C.indexOf(o.c)])";

const KEPT: [(&str, &str); 118] = [
    (
        "p = {findOrCreate: x -> x * 2}\no = p.findOrCreate(4)\np = {findOrCreate: x -> x * 3}\no",
        "12",
    ),
    (
        "p = {find: x -> x * 2}\no = p.find(4)\np = {find: x -> x * 3}\no",
        "12",
    ),
    ("class Item\no = Item.findOrCreate\no", "null"),
    ("class Item\no = Item.find\no", "null"),
    (
        "class Item\no = Item.findOrCreate\nItem(sku=1)\n[o, Item.length]",
        "[null,1]",
    ),
    (
        "class Item\no = Item.find\nItem(sku=1)\n[o, Item.length]",
        "[null,1]",
    ),
    (
        "K = {findOrCreate: x -> x + 1}\no = K.findOrCreate(1)\nK = {findOrCreate: x -> x + 5}\no",
        "6",
    ),
    (
        "K = {find: x -> x + 1}\no = K.find(1)\nK = {find: x -> x + 5}\no",
        "6",
    ),
    (
        "class Item\ndef f(Item) => Item.findOrCreate(1)\nf({findOrCreate: x -> x + 1})",
        "2",
    ),
    (
        "class Item\ndef f(Item) => Item.find(1)\nf({find: x -> x + 1})",
        "2",
    ),
    (
        "class Item\nItem = [1, 2]\nItem.findOrCreate({sku: 1})",
        "TypeError: Item.findOrCreate is not a function (line 3, column 1)",
    ),
    (
        "class Item\nItem = [1, 2]\nItem.find({sku: 1})",
        "TypeError: find expects a function (line 3, column 1)",
    ),
    (
        "class Item\nItem = {findOrCreate: x -> x * 2}\no = Item.findOrCreate(4)\nItem = {findOrCreate: x -> x * 3}\no",
        "12",
    ),
    (
        "class Item\nItem = {find: x -> x * 2}\no = Item.find(4)\nItem = {find: x -> x * 3}\no",
        "12",
    ),
    (
        "class Math\no = Math.findOrCreate({a: 1})",
        "TypeError: Math.findOrCreate is not a function (line 2, column 1)",
    ),
    (
        "class Math\no = Math.find({a: 1})",
        "TypeError: Math.find is not a function (line 2, column 1)",
    ),
    (
        "class Math\nK = Math\nK.findOrCreate({a: 1})",
        "TypeError: Math.findOrCreate is not a function (line 3, column 1)",
    ),
    (
        "class Math\nK = Math\nK.find({a: 1})",
        "TypeError: Math.find is not a function (line 3, column 1)",
    ),
    (
        "class Number\nNumber.findOrCreate({a: 1})",
        "TypeError: Number.findOrCreate is not a function (line 2, column 1)",
    ),
    (
        "class Number\nNumber.find({a: 1})",
        "TypeError: Number.find is not a function (line 2, column 1)",
    ),
    (
        "class String\nString.findOrCreate({a: 1})",
        "TypeError: String.findOrCreate is not a function (line 2, column 1)",
    ),
    (
        "class String\nString.find({a: 1})",
        "TypeError: String.find is not a function (line 2, column 1)",
    ),
    (
        "class Date\nDate.findOrCreate({a: 1})",
        "TypeError: Date.findOrCreate is not a function (line 2, column 1)",
    ),
    (
        "class Date\nDate.find({a: 1})",
        "TypeError: Date.find is not a function (line 2, column 1)",
    ),
    (
        "Math.findOrCreate({a: 1})",
        "TypeError: Math.findOrCreate is not a function (line 1, column 1)",
    ),
    (
        "Math.find({a: 1})",
        "TypeError: Math.find is not a function (line 1, column 1)",
    ),
    (
        "Missing.findOrCreate(missing)",
        "ReferenceError: Missing is not defined (line 1, column 1)",
    ),
    (
        "Missing.find(missing)",
        "ReferenceError: Missing is not defined (line 1, column 1)",
    ),
    (
        "Object.findOrCreate({x: missing})",
        "ReferenceError: Object is not defined (line 1, column 1)",
    ),
    (
        "Object.find({x: missing})",
        "ReferenceError: Object is not defined (line 1, column 1)",
    ),
    (
        "Boolean.findOrCreate({x: 1})",
        "ReferenceError: Boolean is not defined (line 1, column 1)",
    ),
    (
        "Boolean.find({x: 1})",
        "ReferenceError: Boolean is not defined (line 1, column 1)",
    ),
    (
        "Class.findOrCreate({x: 1})",
        "ReferenceError: Class is not defined (line 1, column 1)",
    ),
    (
        "Class.find({x: 1})",
        "ReferenceError: Class is not defined (line 1, column 1)",
    ),
    (
        "List.findOrCreate([1, 2])",
        "ReferenceError: List is not defined (line 1, column 1)",
    ),
    (
        "List.find([1, 2])",
        "ReferenceError: List is not defined (line 1, column 1)",
    ),
    (
        "Function.findOrCreate({x: 1})",
        "ReferenceError: Function is not defined (line 1, column 1)",
    ),
    (
        "Function.find({x: 1})",
        "ReferenceError: Function is not defined (line 1, column 1)",
    ),
    (
        "JSON.findOrCreate({x: 1})",
        "ReferenceError: JSON is not defined (line 1, column 1)",
    ),
    (
        "JSON.find({x: 1})",
        "ReferenceError: JSON is not defined (line 1, column 1)",
    ),
    (
        "RegExp.findOrCreate({x: 1})",
        "ReferenceError: RegExp is not defined (line 1, column 1)",
    ),
    (
        "RegExp.find({x: 1})",
        "ReferenceError: RegExp is not defined (line 1, column 1)",
    ),
    (
        "Array.findOrCreate([1, 2])",
        "ReferenceError: Array is not defined (line 1, column 1)",
    ),
    (
        "Array.find([1, 2])",
        "ReferenceError: Array is not defined (line 1, column 1)",
    ),
    (
        "xs = [1, 2]\nxs.findOrCreate(1)",
        "TypeError: xs.findOrCreate is not a function (line 2, column 1)",
    ),
    (
        "xs = [1, 2]\nxs.find(1)",
        "TypeError: find expects a function (line 2, column 1)",
    ),
    (
        "[1, 2].findOrCreate(1)",
        "TypeError: [1,2].findOrCreate is not a function (line 1, column 1)",
    ),
    (
        "[1, 2].find(1)",
        "TypeError: find expects a function (line 1, column 1)",
    ),
    (
        "\"ab\".findOrCreate(1)",
        "TypeError: ab.findOrCreate is not a function (line 1, column 1)",
    ),
    ("\"ab\".find(1)", "-1"),
    ("d = {sku: 1}\nd.findOrCreate(1)", "null"),
    ("d = {sku: 1}\nd.find(1)", "null"),
    (
        "class Item:\n  def findOrCreate(x) => x * 2\ni = Item()\ni.findOrCreate(2)",
        "4",
    ),
    (
        "class Item:\n  def find(x) => x * 2\ni = Item()\ni.find(2)",
        "4",
    ),
    (
        "class Item\ni = Item()\n[i.findOrCreate, i.findOrCreate(1)]",
        "[null,null]",
    ),
    ("class Item\ni = Item()\n[i.find, i.find(1)]", "[null,null]"),
    ("findOrCreate = 5\nfindOrCreate", "5"),
    ("find = 5\nfind", "5"),
    ("def f(findOrCreate) => findOrCreate + 1\nf(2)", "3"),
    ("def f(find) => find + 1\nf(2)", "3"),
    ("class Item\ntypeof Item.findOrCreate", "\"undefined\""),
    ("class Item\ntypeof Item.find", "\"undefined\""),
    ("class Item\nItem[\"findOrCreate\"]({sku: 1})", "null"),
    ("class Item\nItem[\"find\"]({sku: 1})", "null"),
    ("o = {findOrCreate: 1}\no.findOrCreate", "1"),
    ("o = {find: 1}\no.find", "1"),
    (
        "class Order\nclass Item\nd = {sku: 1}\n$Order.item = Item.findOrCreate(d)\nItem.length",
        "0",
    ),
    (
        "class Order\nclass Item\nd = {sku: 1}\n$Order.item = Item.find(d)\nItem.length",
        "0",
    ),
    (
        "class Order\nclass Item\n$Order.item = Item.findOrCreate(missing)",
        "ReferenceError: missing is not defined (line 3, column 1)",
    ),
    (
        "class Order\nclass Item\n$Order.item = Item.find(missing)",
        "ReferenceError: missing is not defined (line 3, column 1)",
    ),
    (
        "class Item\nd = {sku: 1}\nmissing + Item.findOrCreate(d)",
        "ReferenceError: missing is not defined (line 3, column 1)",
    ),
    (
        "class Item\nd = {sku: 1}\nmissing + Item.find(d)",
        "ReferenceError: missing is not defined (line 3, column 1)",
    ),
    (
        "class Item\nf = Item.findOrCreate\ntry: f({sku: 1}) catch: error",
        "null",
    ),
    (
        "class Item\nf = Item.find\ntry: f({sku: 1}) catch: error",
        "null",
    ),
    (
        "class Item\nx = 1\nx.findOrCreate({sku: 1})",
        "TypeError: number.findOrCreate is not a function (line 3, column 1)",
    ),
    (
        "class Item\nx = 1\nx.find({sku: 1})",
        "TypeError: number.find is not a function (line 3, column 1)",
    ),
    (
        "class Item\nf = x -> x\nf.findOrCreate({sku: 1})",
        "TypeError: function.findOrCreate is not a function (line 3, column 1)",
    ),
    (
        "class Item\nf = x -> x\nf.find({sku: 1})",
        "TypeError: function.find is not a function (line 3, column 1)",
    ),
    (
        "o = Item.findOrCreate({sku: 1})\nclass Item",
        "ReferenceError: Item is not defined (line 1, column 1)",
    ),
    (
        "o = Item.find({sku: 1})\nclass Item",
        "ReferenceError: Item is not defined (line 1, column 1)",
    ),
    (
        "class Item\nItem.find({sku: 1})",
        "TypeError: find expects a function (line 2, column 1)",
    ),
    (
        "class Item\nK = Item\nK.find({sku: 1})",
        "TypeError: find expects a function (line 3, column 1)",
    ),
    (
        "class Item\n$Item.find({sku: 1})",
        "TypeError: find expects a function (line 2, column 1)",
    ),
    (
        "class Item\nbox = {k: Item}\nbox.k.find({sku: 1})",
        "TypeError: find expects a function (line 3, column 1)",
    ),
    (
        "class Item\ndef pick() => Item\npick().find({sku: 1})",
        "TypeError: find expects a function (line 3, column 1)",
    ),
    (
        "class Item\nItem.find()",
        "TypeError: find expects a function (line 2, column 1)",
    ),
    (
        "class Item\ntry: Item.find({sku: 1}) catch: error",
        "\"TypeError: find expects a function\"",
    ),
    (
        "class Order\nclass Item\n$Order.item = Item.findOrCreate({sku: 1})\nItem.length",
        "0",
    ),
    (
        "class Order\nclass Item\n$Order.item = Item.find({sku: 1})\nItem.length",
        "0",
    ),
    (
        "class Order\nclass Item\n$Order.item = Item.find({sku: 1})\nOrder()\nItem.length",
        "TypeError: find expects a function (line 4, column 1)",
    ),
    (
        "class Base\nclass Item extends Base\nItem.find({sku: 1})",
        "TypeError: find expects a function (line 3, column 1)",
    ),
    (
        "class Item\n(Item).find({sku: 1})",
        "TypeError: find expects a function (line 2, column 1)",
    ),
    (
        "class Item\nItem.find({sku: 1}, {qty: 2}, 3)",
        "TypeError: find expects a function (line 2, column 1)",
    ),
    (
        "class Item\nItem.findOrCreate(missing)",
        "ReferenceError: missing is not defined (line 2, column 1)",
    ),
    (
        "class Item\nItem.find(missing)",
        "ReferenceError: missing is not defined (line 2, column 1)",
    ),
    (
        "class Item\nItem.findOrCreate({sku: missing})",
        "ReferenceError: missing is not defined (line 2, column 1)",
    ),
    (
        "class Item\nItem.find({sku: missing})",
        "ReferenceError: missing is not defined (line 2, column 1)",
    ),
    (
        "class Item\nItem.find(5)",
        "TypeError: find expects a function (line 2, column 1)",
    ),
    (
        "class Item\no = new Item.find({sku: 1})",
        "TypeError: find expects a function (line 2, column 1)",
    ),
    (
        "class Item\nItem.find({sku: 1}).sku",
        "TypeError: find expects a function (line 2, column 1)",
    ),
    (
        "class Item\nItem(sku=1)\nItem.find({sku: 1}).sku",
        "TypeError: find expects a function (line 3, column 1)",
    ),
    (
        "class Item\nx = Item.find({sku: 1})\nx",
        "TypeError: find expects a function (line 2, column 1)",
    ),
    (
        "class Item\nsuppose: Item.find({sku: 1})",
        "TypeError: find expects a function (line 2, column 1)",
    ),
    (
        "class Item\ndef g() => Item.find({sku: 1})\ng()",
        "TypeError: find expects a function (line 3, column 1)",
    ),
    (
        "class Item\ndef g(): return Item.find({sku: 1})\ntry: g() catch: error",
        "\"TypeError: find expects a function\"",
    ),
    (
        "class Item\nx = (y -> Item.find({sku: y}))(1)\nx",
        "TypeError: find expects a function (line 2, column 1)",
    ),
    (
        "class Item\nfind = 3\nItem.find({sku: 1})",
        "TypeError: find expects a function (line 3, column 1)",
    ),
    (
        "class Item\nItem.find({\"first name\": 1})",
        "TypeError: find expects a function (line 2, column 1)",
    ),
    (
        "class Item\nItem.find({sku: 1}, 5)",
        "TypeError: find expects a function (line 2, column 1)",
    ),
    (
        "class Item\nx is Item.find({sku: 1})\nx",
        "TypeError: find expects a function (line 2, column 1)",
    ),
    (
        "class Item\nItem.findOrCreate?.({sku: 1})",
        "SyntaxError: Unexpected '.' (line 2, column 20)",
    ),
    (
        "class Item\nItem.find?.({sku: 1})",
        "SyntaxError: Unexpected '.' (line 2, column 12)",
    ),
    (
        "class Item\nItem?.findOrCreate({sku: 1})",
        "SyntaxError: Unexpected '.' (line 2, column 7)",
    ),
    (
        "class Item\nItem?.find({sku: 1})",
        "SyntaxError: Unexpected '.' (line 2, column 7)",
    ),
    (
        "class Item\nItem.FindOrCreate({sku: 1})",
        "TypeError: Item.FindOrCreate is not a function (line 2, column 1)",
    ),
    (
        "class Item\nItem.find_or_create({sku: 1})",
        "TypeError: Item.find_or_create is not a function (line 2, column 1)",
    ),
    (
        "class Item\nItem.firstOrCreate({sku: 1})",
        "TypeError: Item.firstOrCreate is not a function (line 2, column 1)",
    ),
    (
        "class Item\nItem.getOrCreate({sku: 1})",
        "TypeError: Item.getOrCreate is not a function (line 2, column 1)",
    ),
];

const CHANGED: [(&str, &str, &str); 24] = [
    (
        "class Item\nItem.findOrCreate({sku: 1})",
        "TypeError: Item.findOrCreate is not a function (line 2, column 1)",
        "{\"id\":\"obj:1\",\"sku\":1}",
    ),
    (
        "class Item\nK = Item\nK.findOrCreate({sku: 1})",
        "TypeError: Item.findOrCreate is not a function (line 3, column 1)",
        "{\"id\":\"obj:1\",\"sku\":1}",
    ),
    (
        "class Item\n$Item.findOrCreate({sku: 1})",
        "TypeError: Item.findOrCreate is not a function (line 2, column 1)",
        "{\"id\":\"obj:1\",\"sku\":1}",
    ),
    (
        "class Item\nbox = {k: Item}\nbox.k.findOrCreate({sku: 1})",
        "TypeError: Item.findOrCreate is not a function (line 3, column 1)",
        "{\"id\":\"obj:2\",\"sku\":1}",
    ),
    (
        "class Item\ndef pick() => Item\npick().findOrCreate({sku: 1})",
        "TypeError: Item.findOrCreate is not a function (line 3, column 1)",
        "{\"id\":\"obj:1\",\"sku\":1}",
    ),
    (
        "class Item\nItem.findOrCreate()",
        "TypeError: Item.findOrCreate is not a function (line 2, column 1)",
        "TypeError: findOrCreate expects an object (line 2, column 1)",
    ),
    (
        "class Item\ntry: Item.findOrCreate({sku: 1}) catch: error",
        "\"TypeError: Item.findOrCreate is not a function\"",
        "{\"id\":\"obj:1\",\"sku\":1}",
    ),
    (
        "class Order\nclass Item\n$Order.item = Item.findOrCreate({sku: 1})\nOrder()\nItem.length",
        "TypeError: Item.findOrCreate is not a function (line 4, column 1)",
        "1",
    ),
    (
        "class Base\nclass Item extends Base\nItem.findOrCreate({sku: 1})",
        "TypeError: Item.findOrCreate is not a function (line 3, column 1)",
        "{\"id\":\"obj:1\",\"sku\":1}",
    ),
    (
        "class Item\n(Item).findOrCreate({sku: 1})",
        "TypeError: Item.findOrCreate is not a function (line 2, column 1)",
        "{\"id\":\"obj:1\",\"sku\":1}",
    ),
    (
        "class Item\nItem.findOrCreate({sku: 1}, {qty: 2}, 3)",
        "TypeError: Item.findOrCreate is not a function (line 2, column 1)",
        "{\"id\":\"obj:2\",\"qty\":2,\"sku\":1}",
    ),
    (
        "class Item\nItem.findOrCreate(5)",
        "TypeError: Item.findOrCreate is not a function (line 2, column 1)",
        "TypeError: findOrCreate expects an object (line 2, column 1)",
    ),
    (
        "class Item\no = new Item.findOrCreate({sku: 1})",
        "TypeError: Item.findOrCreate is not a function (line 2, column 1)",
        "{\"id\":\"obj:1\",\"sku\":1}",
    ),
    (
        "class Item\nItem.findOrCreate({sku: 1}).sku",
        "TypeError: Item.findOrCreate is not a function (line 2, column 1)",
        "1",
    ),
    (
        "class Item\nItem(sku=1)\nItem.findOrCreate({sku: 1}).sku",
        "TypeError: Item.findOrCreate is not a function (line 3, column 1)",
        "1",
    ),
    (
        "class Item\nx = Item.findOrCreate({sku: 1})\nx",
        "TypeError: Item.findOrCreate is not a function (line 2, column 1)",
        "{\"id\":\"obj:1\",\"sku\":1}",
    ),
    (
        "class Item\nsuppose: Item.findOrCreate({sku: 1})",
        "TypeError: Item.findOrCreate is not a function (line 2, column 1)",
        "{\"id\":\"obj:1\",\"sku\":1}",
    ),
    (
        "class Item\ndef g() => Item.findOrCreate({sku: 1})\ng()",
        "TypeError: Item.findOrCreate is not a function (line 3, column 1)",
        "{\"id\":\"obj:1\",\"sku\":1}",
    ),
    (
        "class Item\ndef g(): return Item.findOrCreate({sku: 1})\ntry: g() catch: error",
        "\"TypeError: Item.findOrCreate is not a function\"",
        "{\"id\":\"obj:1\",\"sku\":1}",
    ),
    (
        "class Item\nx = (y -> Item.findOrCreate({sku: y}))(1)\nx",
        "TypeError: Item.findOrCreate is not a function (line 2, column 1)",
        "{\"id\":\"obj:1\",\"sku\":1}",
    ),
    (
        "class Item\nfindOrCreate = 3\nItem.findOrCreate({sku: 1})",
        "TypeError: Item.findOrCreate is not a function (line 3, column 1)",
        "{\"id\":\"obj:1\",\"sku\":1}",
    ),
    (
        "class Item\nItem.findOrCreate({\"first name\": 1})",
        "TypeError: Item.findOrCreate is not a function (line 2, column 1)",
        "TypeError: Cannot use 'first name' as a property (line 2, column 1)",
    ),
    (
        "class Item\nItem.findOrCreate({sku: 1}, 5)",
        "TypeError: Item.findOrCreate is not a function (line 2, column 1)",
        "TypeError: findOrCreate expects an object (line 2, column 1)",
    ),
    (
        "class Item\nx is Item.findOrCreate({sku: 1})\nx",
        "TypeError: Item.findOrCreate is not a function (line 2, column 1)",
        "{\"id\":\"obj:1\",\"sku\":1}",
    ),
];

const BANNER: &str = "🌿 Nucleoid - Logic Language for World Models\n🌎 Inspired by Nature\nType .help for available commands.\n";
const STEP_LIMIT: &str = "Step limit exceeded";
const MAX_STEPS: u64 = 400;
const NESTED: usize = 20;
const SYNTH_CALLS: usize = 14;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    id: String,
    description: String,
    code: String,
    #[serde(rename = "return")]
    returns: Option<String>,
}

fn documents() -> [(&'static str, Vec<common::Case>); 4] {
    [
        ("spec", common::cases(include_str!("../nucleoid.spec.md"))),
        ("reference", common::cases(include_str!("reference.md"))),
        (
            "features",
            common::snippets(include_str!("../FEATURES.md"), "FEATURES.md"),
        ),
        (
            "examples",
            common::snippets(include_str!("../docs/examples.md"), "docs/examples.md"),
        ),
    ]
}

fn own_titles() -> impl Iterator<Item = &'static str> {
    SPEC_TITLES
        .into_iter()
        .chain([REFERENCE_TITLE, FEATURES_TITLE, EXAMPLES_TITLE])
}

fn own_case(title: &str) -> common::Case {
    let [(_, spec), (_, reference), (_, features), (_, examples)] = documents();
    spec.into_iter()
        .chain(reference)
        .chain(features)
        .chain(examples)
        .find(|case| case.title == title)
        .unwrap_or_else(|| panic!("{title} is in its document"))
}

fn tree(source: &str) -> Vec<Stmt> {
    parse(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn calls(source: &str) -> usize {
    format!("{:?}", tree(source))
        .matches("property: \"findOrCreate\" }, arguments: ")
        .count()
}

fn rendered(source: &str) -> String {
    generate_all(&tree(source)).trim().to_string()
}

fn integral(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Number(number) => match number.as_f64() {
            Some(float) if float.fract() == 0.0 && float.abs() < 1e15 => json!(float as i64),
            _ => serde_json::Value::Number(number),
        },
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.into_iter().map(integral).collect())
        }
        serde_json::Value::Object(fields) => serde_json::Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| (key, integral(value)))
                .collect(),
        ),
        other => other,
    }
}

fn split_id(text: &str) -> Option<(&str, &str, &str)> {
    let (before, after) = text.split_once("obj:")?;
    let digits = after
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(after.len());
    let (identifier, tail) = after.split_at(digits);
    Some((before, identifier, tail))
}

fn renumbered(text: &str) -> String {
    let mut seen: Vec<&str> = Vec::new();
    let mut result = String::new();
    let mut rest = text;
    while let Some((before, identifier, tail)) = split_id(rest) {
        let ordinal = match seen.iter().position(|known| *known == identifier) {
            Some(ordinal) => ordinal,
            None => {
                seen.push(identifier);
                seen.len() - 1
            }
        };
        result.push_str(before);
        result.push_str("obj:");
        result.push_str(&ordinal.to_string());
        rest = tail;
    }
    result.push_str(rest);
    result
}

fn anonymous_ids(text: &str) -> Vec<String> {
    let mut ids = Vec::new();
    let mut rest = text;
    while let Some((_, identifier, tail)) = split_id(rest) {
        ids.push(identifier.to_string());
        rest = tail;
    }
    ids
}

fn canonical(text: &str, ordinals: &[String]) -> String {
    let mut result = String::new();
    let mut rest = text;
    while let Some((before, identifier, tail)) = split_id(rest) {
        result.push_str(before);
        match ordinals.iter().position(|known| known == identifier) {
            Some(ordinal) => result.push_str(&format!("obj#{ordinal}")),
            None => result.push_str("obj#?"),
        }
        rest = tail;
    }
    result.push_str(rest);
    result
}

fn normalized(runtime: &Runtime, value: &Value) -> serde_json::Value {
    let json = renumbered(&runtime.serialize_json(value).unwrap());
    integral(serde_json::from_str(&json).unwrap())
}

fn outcome_in(runtime: &mut Runtime, source: &str) -> Result<serde_json::Value, String> {
    match runtime.run(source) {
        Ok(value) => Ok(normalized(runtime, &value)),
        Err(error) => Err(renumbered(&error.to_string())),
    }
}

fn outcome(source: &str) -> Result<serde_json::Value, String> {
    outcome_in(&mut Runtime::new(), source)
}

fn shown(result: Result<serde_json::Value, String>) -> String {
    match result {
        Ok(value) => value.to_string(),
        Err(error) => error,
    }
}

fn respell_with(twin: &str, call: &str) -> impl Fn(&str) -> String {
    let (twin, call) = (rendered(twin), rendered(call));
    move |text: &str| {
        text.replace(&format!("({twin})"), &call)
            .replace(&twin, &call)
    }
}

fn respelled_value(
    value: serde_json::Value,
    respell: &impl Fn(&str) -> String,
) -> serde_json::Value {
    match value {
        serde_json::Value::String(text) => serde_json::Value::String(respell(&text)),
        serde_json::Value::Array(items) => serde_json::Value::Array(
            items
                .into_iter()
                .map(|item| respelled_value(item, respell))
                .collect(),
        ),
        serde_json::Value::Object(fields) => serde_json::Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| (key, respelled_value(value, respell)))
                .collect(),
        ),
        other => other,
    }
}

fn respelled(
    result: Result<serde_json::Value, String>,
    respell: &impl Fn(&str) -> String,
) -> Result<serde_json::Value, String> {
    match result {
        Ok(value) => Ok(respelled_value(value, respell)),
        Err(error) => Err(respell(&error)),
    }
}

fn run_checked(case: &common::Case, assertions: usize) -> serde_json::Value {
    let mut runtime = Runtime::new();
    let value = common::check_with_count(&mut runtime, case, assertions)
        .unwrap_or_else(|reason| panic!("{}: {reason}", case.title));
    assert_eq!(runtime.assertions_run(), assertions, "{}", case.title);
    normalized(&runtime, &value)
}

fn failure(source: &str) -> (ErrorKind, String, Option<Position>) {
    failure_in(&mut Runtime::new(), source)
}

fn failure_in(runtime: &mut Runtime, source: &str) -> (ErrorKind, String, Option<Position>) {
    let error = runtime.run(source).expect_err(&format!("{source} raises"));
    (error.kind(), renumbered(&error.message()), error.position())
}

fn raised(kind: ErrorKind, message: &str, line: usize) -> (ErrorKind, String, Option<Position>) {
    (kind, message.to_string(), Some(Position::new(line, 1)))
}

fn graph_keys(runtime: &Runtime) -> (Vec<String>, Vec<String>) {
    let keys: Vec<String> = runtime
        .graph
        .nodes()
        .map(|node| node.key.to_string())
        .collect();
    let skipped: Vec<String> = runtime
        .graph
        .nodes()
        .filter(|node| node.kind.to_string() == "pending")
        .map(|node| node.key.to_string())
        .filter(|key| {
            key.strip_prefix("obj:")
                .and_then(|rest| rest.split_once('.'))
                .is_some_and(|(owner, _)| !keys.contains(&format!("obj:{owner}")))
        })
        .collect();
    let mut ordinals: Vec<String> = Vec::new();
    for key in keys.iter().filter(|key| !skipped.contains(key)) {
        for id in anonymous_ids(key) {
            if !ordinals.contains(&id) {
                ordinals.push(id);
            }
        }
    }
    (ordinals, skipped)
}

fn shape(runtime: &Runtime, respell: &impl Fn(&str) -> String) -> String {
    let (ordinals, skipped) = graph_keys(runtime);
    let listed = |items: Vec<String>| {
        let mut kept: Vec<String> = items
            .into_iter()
            .filter(|key| !skipped.contains(key))
            .map(|key| canonical(&respell(&key), &ordinals))
            .collect();
        kept.sort();
        kept
    };
    let mut nodes: Vec<String> = runtime
        .graph
        .nodes()
        .filter(|node| !skipped.contains(&node.key.to_string()))
        .map(|node| {
            let reads = listed(node.dependencies.iter().map(ToString::to_string).collect());
            let updates = listed(node.dependents.iter().map(ToString::to_string).collect());
            format!(
                "{} [{}] {reads:?} {updates:?}",
                canonical(&respell(&node.key.to_string()), &ordinals),
                node.kind
            )
        })
        .collect();
    nodes.sort();
    nodes.join("\n")
}

fn names_skipped(item: &serde_json::Value, skipped: &[String]) -> bool {
    match item {
        serde_json::Value::String(text) => skipped.contains(text),
        serde_json::Value::Object(fields) => fields
            .get("node")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|node| skipped.iter().any(|key| key == node)),
        _ => false,
    }
}

fn tidied(
    value: serde_json::Value,
    keys: &(Vec<String>, Vec<String>),
    respell: &impl Fn(&str) -> String,
    listing: bool,
) -> serde_json::Value {
    let (ordinals, skipped) = keys;
    match value {
        serde_json::Value::String(text) => {
            serde_json::Value::String(canonical(&respell(&text), ordinals))
        }
        serde_json::Value::Array(items) if listing => {
            let mut kept: Vec<serde_json::Value> = items
                .into_iter()
                .filter(|item| !names_skipped(item, skipped))
                .map(|item| tidied(item, keys, respell, false))
                .collect();
            kept.sort_by_key(ToString::to_string);
            serde_json::Value::Array(kept)
        }
        serde_json::Value::Array(items) => serde_json::Value::Array(
            items
                .into_iter()
                .map(|item| tidied(item, keys, respell, false))
                .collect(),
        ),
        serde_json::Value::Object(fields) => serde_json::Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| {
                    let sources = key == "from";
                    (key, tidied(value, keys, respell, sources))
                })
                .collect(),
        ),
        other => other,
    }
}

fn explained(
    runtime: &mut Runtime,
    query: &str,
    respell: &impl Fn(&str) -> String,
) -> Result<serde_json::Value, String> {
    let value = runtime.run(query).map_err(|error| error.to_string())?;
    let json: serde_json::Value =
        serde_json::from_str(&runtime.serialize_json(&value).unwrap()).unwrap();
    Ok(integral(tidied(json, &graph_keys(runtime), respell, true)))
}

fn as_written(text: &str) -> String {
    text.to_string()
}

fn dependencies(runtime: &Runtime, name: &str) -> Vec<String> {
    let mut reads: Vec<String> = runtime
        .graph
        .retrieve(&NodeKey::variable(name))
        .unwrap_or_else(|| panic!("{name} is filed"))
        .dependencies
        .iter()
        .map(ToString::to_string)
        .filter(|key| !key.starts_with("obj:") || !key.contains('.'))
        .collect();
    reads.sort();
    reads
}

fn property_reads(runtime: &Runtime, name: &str) -> Vec<String> {
    let mut reads: Vec<String> = runtime
        .graph
        .retrieve(&NodeKey::variable(name))
        .unwrap_or_else(|| panic!("{name} is filed"))
        .dependencies
        .iter()
        .map(ToString::to_string)
        .filter_map(|key| {
            key.strip_prefix("obj:")
                .and_then(|rest| rest.split_once('.'))
                .map(|(_, property)| property.to_string())
        })
        .collect();
    reads.sort();
    reads
}

fn instance_reads(runtime: &mut Runtime, name: &str) -> Vec<String> {
    let value = runtime.run("C.map(x -> x.id)").unwrap();
    let ids: Vec<String> = serde_json::from_str(&runtime.serialize_json(&value).unwrap()).unwrap();
    let mut reads: Vec<String> = runtime
        .graph
        .retrieve(&NodeKey::variable(name))
        .unwrap_or_else(|| panic!("{name} is filed"))
        .dependencies
        .iter()
        .map(ToString::to_string)
        .filter_map(|key| {
            let (owner, property) = key.split_once('.')?;
            let index = ids.iter().position(|id| id == owner)?;
            Some(format!("C[{index}].{property}"))
        })
        .collect();
    reads.sort();
    reads
}

fn entry_observers(runtime: &Runtime) -> Vec<String> {
    let observers: Vec<String> = runtime
        .graph
        .nodes()
        .flat_map(|node| {
            runtime
                .graph
                .shape_dependencies(&node.key)
                .filter(|shape| matches!(shape, ShapeKey::Entries(_)))
                .map(move |shape| format!("{} {shape}", node.key))
        })
        .collect();
    if observers.is_empty() {
        return observers;
    }
    let mut renamed: Vec<String> = renumbered(&observers.join("\n"))
        .split('\n')
        .map(ToString::to_string)
        .collect();
    renamed.sort();
    renamed
}

fn limited(source: &str, steps: u64) -> Result<serde_json::Value, String> {
    let mut runtime = Runtime::new();
    runtime.set_step_limit(NonZeroU64::new(steps));
    outcome_in(&mut runtime, source)
}

fn steps_needed(source: &str) -> u64 {
    (1..=MAX_STEPS)
        .find(|steps| {
            let mut runtime = Runtime::new();
            runtime.set_step_limit(NonZeroU64::new(*steps));
            !matches!(runtime.run(source), Err(error) if error.message() == STEP_LIMIT)
        })
        .unwrap_or_else(|| panic!("{source} finishes within {MAX_STEPS} steps"))
}

fn as_twins(pairs: &[(&str, &str, serde_json::Value)]) -> usize {
    for (call, twin, expected) in pairs {
        assert_eq!(outcome(call), Ok(expected.clone()), "{call}");
        assert_eq!(outcome(twin), Ok(expected.clone()), "{twin}");
    }
    pairs.len()
}

fn on_large_stack(test: impl FnOnce() + Send + 'static) {
    thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(test)
        .unwrap()
        .join()
        .unwrap();
}

fn grid(class: &str, positions: &[(&str, &str)]) -> usize {
    let mut compared = 0;
    for population in POPULATIONS {
        for (position, probe) in positions {
            for (call, twin, comparable) in FORMS {
                let respell = respell_with(twin, call);
                let mut steps = vec![
                    format!("{class}\n{SETUP}\n{population}"),
                    (*position).to_string(),
                    (*probe).to_string(),
                ];
                for change in CHANGES {
                    steps.push(change.to_string());
                    steps.push((*probe).to_string());
                }
                steps.push(POPULATION.to_string());
                let mut written = Runtime::new();
                let mut spelled = Runtime::new();
                let last = steps.len() - 1;
                for (index, step) in steps.iter().enumerate() {
                    let source = step.replace("CALL", call);
                    let expected = respelled(
                        outcome_in(&mut spelled, &step.replace("CALL", &format!("({twin})"))),
                        &respell,
                    );
                    assert_eq!(
                        outcome_in(&mut written, &source),
                        expected,
                        "{class}\n{population}\n{position}\n{source}"
                    );
                    if comparable && (index == 1 || index == last) {
                        assert_eq!(
                            shape(&written, &as_written),
                            shape(&spelled, &respell),
                            "{class}\n{population}\n{source}"
                        );
                    }
                    compared += 1;
                }
                for runtime in [&written, &spelled] {
                    assert_eq!(runtime.assertions_run(), 0);
                }
            }
        }
    }
    compared
}

fn few_positions() -> Vec<(&'static str, &'static str)> {
    [0, 1, 3, 6, 7]
        .into_iter()
        .map(|index| POSITIONS[index])
        .collect()
}

#[test]
fn only_the_new_cases_call_find_or_create_and_they_run_every_assertion() {
    let documents = documents();
    let mut cases = 0;
    let mut written = 0;
    let mut found = 0;
    let mut assertions = 0;
    for case in documents.iter().flat_map(|(_, cases)| cases) {
        cases += 1;
        let new = own_titles().any(|title| title == case.title);
        assert_eq!(calls(&case.source) > 0, new, "{}", case.title);
        assert_eq!(case.source.contains("findOrCreate"), new, "{}", case.title);
        if !new {
            continue;
        }
        written += 1;
        found += calls(&case.source);
        for (at, _) in case.source.match_indices(".findOrCreate(") {
            let before = &case.source[..at];
            let receiver = &before[before
                .trim_end_matches(|character: char| character.is_ascii_alphanumeric())
                .len()..];
            assert!(
                case.source.contains(&format!("class {receiver}\n")),
                "{}: {receiver}",
                case.title
            );
        }
        let count = common::assertions::protected_assertions(&tree(&case.source)).len();
        assert!(case.expected.is_some(), "{} declares a return", case.title);
        run_checked(case, count);
        assertions += count;
    }
    for title in own_titles() {
        let matching = documents
            .iter()
            .flat_map(|(_, cases)| cases)
            .filter(|case| case.title == title)
            .count();
        assert_eq!(matching, 1, "{title}");
    }
    assert_eq!(written, 6);
    assert_eq!(found, 6);
    assert_eq!(assertions, 1);
    assert_eq!(cases, 1819);
}

#[test]
fn the_audit_finds_every_find_or_create_call_and_nothing_else() {
    for source in [
        "Item.findOrCreate(d)",
        "o = Item.findOrCreate({sku: 1})",
        "$Item.findOrCreate(d)",
        "K.findOrCreate(d, e)",
        "x.c.findOrCreate(d)",
        "pick().findOrCreate(d)",
        "p.findOrCreate(4)",
        "[Item.findOrCreate(d)]",
        "rows.map(r -> Line.findOrCreate(r))",
        "`${Item.findOrCreate(d).sku} sold`",
        "f\"{Item.findOrCreate(d).sku} sold\"",
        "t = c ? Item.findOrCreate(d) : 0",
        "class Box(d): this.item = Part.findOrCreate(d)",
        "$Order.item = Item.findOrCreate({sku: $Order.sku})",
        "n = Item.findOrCreate(d).qty",
        "try: Item.findOrCreate(5) catch: e = error",
        "Item.findOrCreate()",
        "Item.findOrCreate(d, 1, 2)",
        "o = new Item.findOrCreate(d)",
        "o is Item.findOrCreate(d)",
    ] {
        assert!(calls(source) > 0, "{source}");
    }
    for source in [
        "Item.findOrCreate",
        "o = Item.findOrCreate",
        "typeof Item.findOrCreate",
        "Item[\"findOrCreate\"]({sku: 1})",
        "findOrCreate = 5",
        "def f(findOrCreate) => findOrCreate + 1",
        "o = {findOrCreate: 1}",
        "Item(findOrCreate=1)",
        "\"Item.findOrCreate(d)\"",
        "# Item.findOrCreate(d)\nx = 1",
        "Item.FindOrCreate(d)",
        "Item.find_or_create(d)",
        "Item.findOrCreateAll(d)",
        "Item.find(x -> x.sku == 1) ?? Item.from({sku: 1})",
        "findOrCreate(d)",
        "class Item:\n  def findOrCreate(x) => x",
    ] {
        assert_eq!(calls(source), 0, "{source}");
    }
    assert_eq!(
        calls(
            "[A.findOrCreate(a), b.findOrCreate(1), C(findOrCreate=2), d.FindOrCreate(3), E.findOrCreate(e).findOrCreate(f)]"
        ),
        4
    );
}

#[test]
fn every_new_case_gives_what_its_twin_gives() {
    let mut compared = 0;
    for (title, twin) in own_titles().zip(TWINS) {
        let case = own_case(title);
        assert_eq!(calls(&case.source), 1, "{title}");
        assert_eq!(calls(twin), 0, "{title}");
        for line in case.source.lines() {
            let line = line.trim_end();
            if line.is_empty() || line.starts_with('#') || line.contains(".findOrCreate(") {
                continue;
            }
            assert!(twin.lines().any(|kept| kept == line), "{title}: {line}");
        }
        let assertions = common::assertions::protected_assertions(&tree(&case.source));
        assert_eq!(
            assertions,
            common::assertions::protected_assertions(&tree(twin)),
            "{title}"
        );
        let spelled = common::Case {
            title: title.to_string(),
            source: twin.to_string(),
            expected: case.expected.clone(),
        };
        assert_eq!(
            run_checked(&case, assertions.len()),
            run_checked(&spelled, assertions.len()),
            "{title}"
        );
        compared += 1;
    }
    assert_eq!(compared, 6);
}

#[test]
fn the_new_cases_stand_after_nuc_218_and_before_nuc_175() {
    let [(_, spec), (_, reference), (_, features), (_, examples)] = documents();
    for (cases, own, previous, following) in [
        (
            &spec,
            &SPEC_TITLES[..],
            "Nucleoid keeps an instance from the entries of a record and rolls back the instances whose entries a class level rule rejects",
            "Nucleoid reads several named arguments without commas between them",
        ),
        (
            &reference,
            &[REFERENCE_TITLE][..],
            "Nucleoid creates an instance from the entries of the object a query finds",
            "Nucleoid separates named arguments by spaces or line breaks",
        ),
        (
            &features,
            &[FEATURES_TITLE][..],
            "A logged reading becomes an instance that converts its temperature",
            "Named arguments describe each room without commas",
        ),
        (
            &examples,
            &[EXAMPLES_TITLE][..],
            "An applicant's record becomes a candidate and then an employee",
            "Named arguments keep a reading list without commas",
        ),
    ] {
        let position = |title: &str| {
            cases
                .iter()
                .position(|case| case.title == title)
                .unwrap_or_else(|| panic!("{title} is in its document"))
        };
        let positions: Vec<usize> = own.iter().map(|title| position(title)).collect();
        assert!(
            positions.windows(2).all(|pair| pair[0] < pair[1]),
            "{}",
            own[0]
        );
        assert!(position(previous) < positions[0], "{}", own[0]);
        assert!(
            positions[positions.len() - 1] < position(following),
            "{}",
            own[0]
        );
    }
}

#[test]
fn the_language_reference_shows_the_reference_case_verbatim() {
    let reference = include_str!("../docs/README.md").replace("\r\n", "\n");
    let (_, section) = reference
        .split_once("### Population find-or-create\n\n```\n")
        .expect("the language reference documents population find-or-create");
    let (example, _) = section.split_once("```").unwrap();
    let case = own_case(REFERENCE_TITLE);
    let (_, source) = case.source.trim().split_once("\n\n").unwrap();
    assert_eq!(example.trim(), source.trim());
    assert_eq!(case.expected.as_deref(), Some("[true,2]"));
    for line in [
        "Name.findOrCreate(match, defaults)     the first instance whose properties equal match's entries, or a new one with defaults (NUC 227)",
        "- `Name.findOrCreate(match, defaults)` returns the first instance of a class whose properties equal an object's entries, or creates one from them and the defaults as `Name.from` does; see [Population find-or-create](#population-find-or-create) ([NUC 227](nuc-0227.md)).",
        "| A `Name.findOrCreate(match, defaults)` call on a declared class whose `match` is not an object, including a missing argument, `null`, undefined, a list, a string or a class, or whose `defaults` is neither omitted, `null`, undefined nor an object | `findOrCreate expects an object` |",
        "| A `Name.findOrCreate(match, defaults)` entry of `match` or `defaults` whose key no named argument can spell, such as `\"first name\"`, `\"a.b\"` or `\"if\"` | `Cannot use '<key>' as a property` |",
        "[find-or-create contract](../nucleoid.spec.md#population-find-or-create)",
    ] {
        assert!(reference.contains(line), "{line}");
    }
    let from_line = reference
        .find("\nName.from(source)                      create an instance")
        .unwrap();
    let call_line = reference
        .find("\nName.findOrCreate(match, defaults)     the first instance")
        .unwrap();
    assert!(from_line < call_line);
    let from_bullet = reference.find("\n- `Name.from(source)` creates").unwrap();
    let call_bullet = reference
        .find("\n- `Name.findOrCreate(match, defaults)` returns")
        .unwrap();
    assert!(from_bullet < call_bullet);
    let entries = reference
        .find("\n### Instances from object entries\n")
        .unwrap();
    let section_at = reference.find("\n### Population find-or-create\n").unwrap();
    let comma_free = reference
        .find("\n### Comma-free named arguments\n")
        .unwrap();
    assert!(entries < section_at && section_at < comma_free);
    for (document, link, contract) in [
        (
            include_str!("../FEATURES.md"),
            "[NUC 227](docs/nuc-0227.md)",
            "[root contract](nucleoid.spec.md#population-find-or-create)",
        ),
        (
            include_str!("../docs/examples.md"),
            "[NUC 227](nuc-0227.md)",
            "[root contract](../nucleoid.spec.md#population-find-or-create)",
        ),
    ] {
        let document = document.replace("\r\n", "\n");
        assert!(document.contains(link), "{link}");
        assert!(document.contains(contract), "{contract}");
        let entries = document
            .find("\n## Instances from object entries\n")
            .unwrap();
        let section_at = document.find("\n## Population find-or-create\n").unwrap();
        let named = document.find("\n## Comma-free named arguments\n").unwrap();
        assert!(entries < section_at && section_at < named, "{link}");
    }
    let specification = include_str!("../nucleoid.spec.md").replace("\r\n", "\n");
    let entries = specification
        .find("\n## Instances from object entries\n")
        .unwrap();
    let comma_free = specification
        .find("\n## Comma-free named arguments\n")
        .unwrap();
    let (before, contract) = specification
        .split_once("\n## Population find-or-create\n")
        .expect("the specification states population find-or-create");
    assert!(entries < before.len() && before.len() < comma_free);
    let (contract, _) = contract.split_once("\n## ").unwrap();
    let [first, .., last] = SPEC_TITLES;
    for title in [first, last] {
        assert!(contract.contains(&format!("`{title}`")), "{title}");
    }
    for text in [
        "[NUC 227](docs/nuc-0227.md)",
        "`TypeError(\"findOrCreate expects an object\")`",
        "`TypeError(\"Cannot use 'first name' as a property\")`",
        "`ReferenceError(\"<Name> is not defined\")`",
        "`TypeError(\"<Name>.findOrCreate is not a function\")`",
        "`Name.find(x -> x.K1 == m.K1 and ... and x.Kn == m.Kn) ?? Name.from({...m, ...d})`",
        "`tests/population_find_or_create.rs`",
    ] {
        assert!(contract.contains(text), "{text}");
    }
}

#[test]
fn every_call_on_a_bodyless_class_runs_as_its_twin_over_the_grid() {
    let compared = grid(CLASSES[0], &POSITIONS);
    assert_eq!(
        compared,
        POPULATIONS.len() * POSITIONS.len() * FORMS.len() * 20
    );
}

#[test]
fn every_call_on_a_class_with_an_initializing_parameter_runs_as_its_twin() {
    let compared = grid(CLASSES[1], &few_positions());
    assert_eq!(compared, POPULATIONS.len() * 5 * FORMS.len() * 20);
}

#[test]
fn every_call_on_a_class_with_a_rule_runs_as_its_twin() {
    let compared = grid(CLASSES[2], &few_positions());
    assert_eq!(compared, POPULATIONS.len() * 5 * FORMS.len() * 20);
}

#[test]
fn every_call_on_a_class_whose_constructor_changes_the_entry_runs_as_its_twin() {
    let compared = grid(CLASSES[3], &few_positions());
    assert_eq!(compared, POPULATIONS.len() * 5 * FORMS.len() * 20);
}

#[test]
fn every_call_on_a_subclass_runs_as_its_twin() {
    let compared = grid(CLASSES[4], &few_positions());
    assert_eq!(compared, POPULATIONS.len() * 5 * FORMS.len() * 20);
}

#[test]
fn class_level_rules_run_as_their_twins_over_the_grid() {
    let mut compared = 0;
    for class in [CLASSES[0], CLASSES[1], CLASSES[2], CLASSES[4]] {
        for (call, twin, comparable) in RULE_FORMS {
            let respell = respell_with(twin, call);
            let mut steps = vec![
                format!("{class}\nclass O"),
                "$O.c = CALL".to_string(),
                "O(k=\"Ann\", t=1)\nO(k=\"Ann\", t=2)\nO(k=\"Bob\", t=1)".to_string(),
                OWNERS.to_string(),
            ];
            for change in RULE_CHANGES {
                steps.push(change.to_string());
                steps.push(OWNERS.to_string());
            }
            steps.push(POPULATION.to_string());
            let mut written = Runtime::new();
            let mut spelled = Runtime::new();
            for step in &steps {
                let source = step.replace("CALL", call);
                let expected = respelled(
                    outcome_in(&mut spelled, &step.replace("CALL", twin)),
                    &respell,
                );
                assert_eq!(
                    outcome_in(&mut written, &source),
                    expected,
                    "{class}\n{source}"
                );
                if comparable {
                    assert_eq!(
                        shape(&written, &as_written),
                        shape(&spelled, &respell),
                        "{class}\n{source}"
                    );
                }
                compared += 1;
            }
        }
    }
    assert_eq!(compared, 4 * RULE_FORMS.len() * 19);
}

#[test]
fn calls_spend_one_step_less_than_their_twins_for_each_instance_they_test() {
    let named = "class C(this.name)\nPEOPLE\nc = CALL\nc.name";
    let call = "C.findOrCreate({name: \"B\"})";
    let twin = "C.find(x -> x.name == \"B\") ?? C.from({name: \"B\"})";
    let mut measured = 0;
    for (program, call, twin, tested, expected) in [
        (named.replace("PEOPLE\n", ""), call, twin, 0, json!("B")),
        (
            named.replace("PEOPLE", "C(\"B\")"),
            call,
            twin,
            1,
            json!("B"),
        ),
        (
            named.replace("PEOPLE", "C(\"A\")\nC(\"B\")"),
            call,
            twin,
            2,
            json!("B"),
        ),
        (
            named.replace("PEOPLE", "C(\"A\")\nC(\"Z\")\nC(\"B\")"),
            call,
            twin,
            3,
            json!("B"),
        ),
        (
            named.replace("PEOPLE", "C(\"A\")\nC(\"Z\")\nC(\"Y\")"),
            call,
            twin,
            3,
            json!("B"),
        ),
        (
            "class C\nC(a=1, b=1)\nC(a=1, b=2)\nc = CALL\nc.b".to_string(),
            "C.findOrCreate({a: 1, b: 2})",
            "C.find(x -> x.a == 1 and x.b == 2) ?? C.from({a: 1, b: 2})",
            2,
            json!(2),
        ),
        (
            named.replace("PEOPLE", "C(\"A\")\nC(\"B\")"),
            "C.findOrCreate({name: \"B\"}, {tier: 1})",
            "C.find(x -> x.name == \"B\") ?? C.from({name: \"B\", tier: 1})",
            2,
            json!("B"),
        ),
    ] {
        let written = program.replace("CALL", call);
        let spelled = program.replace("CALL", twin);
        let steps = steps_needed(&written);
        assert_eq!(steps_needed(&spelled), steps + tested, "{written}");
        assert_eq!(limited(&written, steps), Ok(expected.clone()), "{written}");
        assert_eq!(limited(&spelled, steps + tested), Ok(expected), "{spelled}");
        assert!(
            limited(&written, steps - 1).is_err_and(|error| error.contains(STEP_LIMIT)),
            "{written}"
        );
        measured += 1;
    }
    assert_eq!(measured, 7);
}

#[test]
fn why_and_affects_explain_the_call_as_they_explain_its_twin() {
    let mut queried = 0;
    for (setup, call, twin, source) in [
        (
            "C(\"Ann\")\nn = \"Ann\"",
            "C.findOrCreate({name: n})",
            "C.find(x -> x.name == n) ?? C.from({name: n})",
            "n",
        ),
        (
            "n = \"Ann\"",
            "C.findOrCreate({name: n}, {tier: 2})",
            "C.find(x -> x.name == n) ?? C.from({name: n, tier: 2})",
            "n",
        ),
        (
            "C(\"Bo\")\nm = {name: \"Ann\"}",
            "C.findOrCreate(m)",
            "C.find(x -> x.name == m.name) ?? C.from({...m})",
            "m",
        ),
    ] {
        let respell = respell_with(twin, call);
        let shown_call = rendered(call);
        let program = format!(
            "class C(this.name)\n{setup}\nc = CALL\nlabel = `${{CALL.name}}!`\nflag = 0\nif CALL.name == \"Ann\": flag = 1"
        );
        let mut written = Runtime::new();
        let mut spelled = Runtime::new();
        written.run(&program.replace("CALL", call)).unwrap();
        spelled
            .run(&program.replace("CALL", &format!("({twin})")))
            .unwrap();
        assert_eq!(
            outcome_in(&mut written, "(why c)[0].rule"),
            Ok(json!(format!("c = {shown_call}")))
        );
        for query in [
            "why c",
            "(why c)[0].holds",
            "why label",
            "why flag",
            &format!("affects {source}"),
        ] {
            let expected = explained(&mut spelled, query, &respell);
            assert_eq!(
                explained(&mut written, query, &as_written),
                expected,
                "{call} {query}"
            );
            queried += 1;
        }
        let values = "[c.name, label, flag, C.length]";
        assert_eq!(
            outcome_in(&mut written, values),
            respelled(outcome_in(&mut spelled, values), &respell),
            "{call}"
        );
        assert_eq!(
            shape(&written, &as_written),
            shape(&spelled, &respell),
            "{call}"
        );
    }
    assert_eq!(queried, 15);
}

#[test]
fn every_other_find_or_create_keeps_its_accepted_reading() {
    let mut kept = 0;
    for (source, expected) in KEPT {
        if expected.starts_with("SyntaxError") {
            assert_eq!(
                Runtime::check(source).map_err(|error| error.to_string()),
                Err(expected.to_string()),
                "{source}"
            );
        } else {
            assert!(Runtime::check(source).is_ok(), "{source}");
        }
        let mut runtime = Runtime::new();
        match runtime.run(source) {
            Ok(value) => assert_eq!(
                normalized(&runtime, &value),
                serde_json::from_str::<serde_json::Value>(expected).unwrap(),
                "{source}"
            ),
            Err(error) => assert_eq!(error.to_string(), expected, "{source}"),
        }
        kept += 1;
    }
    assert_eq!(kept, 118);
}

#[test]
fn calls_on_a_receiver_that_reads_a_declared_class_change_only_where_they_raised() {
    let mut changed = 0;
    for (source, before, after) in CHANGED {
        assert!(Runtime::check(source).is_ok(), "{source}");
        let near = source.replace("findOrCreate", "findOrCreat");
        assert_eq!(
            shown(outcome(&near)).replace("findOrCreat is", "findOrCreate is"),
            before,
            "{source}"
        );
        let expected = match serde_json::from_str::<serde_json::Value>(&renumbered(after)) {
            Ok(value) if !after.starts_with("TypeError") => Ok(value),
            _ => Err(after.to_string()),
        };
        assert_eq!(outcome(source), expected, "{source}");
        changed += 1;
    }
    assert_eq!(changed, 24);
}

#[test]
fn arguments_are_evaluated_once_in_order_after_the_receiver() {
    let setup = "class Customer(this.name)\nCustomer(\"Ann\")\ntrail = []\ndef note(tag, value):\n  trail.push(tag)\n  return value\ndef pick(tag):\n  trail.push(tag)\n  return Customer\n";
    for (call, expected) in [
        (
            "o = pick(\"receiver\").findOrCreate(note(\"match\", {name: \"Ann\"}), note(\"defaults\", {tier: 1}), note(\"extra\", 2))\n[trail, o.name, o.tier, Customer.length]",
            json!([["receiver", "match", "defaults", "extra"], "Ann", null, 1]),
        ),
        (
            "o = pick(\"receiver\").findOrCreate(note(\"match\", {name: \"Bo\"}), note(\"defaults\", {tier: 1}))\n[trail, o.name, o.tier, Customer.length]",
            json!([["receiver", "match", "defaults"], "Bo", 1, 2]),
        ),
        (
            "[Customer.findOrCreate({name: Customer(\"Cy\").name}) == Customer[1], Customer.length]",
            json!([true, 2]),
        ),
    ] {
        assert_eq!(outcome(&format!("{setup}{call}")), Ok(expected), "{call}");
    }
    let line = setup.lines().count() + 1;
    let mut checked = 0;
    for (call, kind, message) in [
        (
            "Missing.findOrCreate(note(\"match\", {}))",
            ErrorKind::Reference,
            "Missing is not defined",
        ),
        (
            "pick(missing).findOrCreate(note(\"match\", {}))",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "Customer.findOrCreate(missing, note(\"defaults\", {}))",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "Customer.findOrCreate(note(\"match\", {}), missing)",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "Customer.findOrCreate(note(\"match\", 5), missing)",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "Customer.findOrCreate(note(\"match\", {\"a b\": 1}), missing)",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "Customer.findOrCreate(note(\"match\", {name: \"Ann\"}), {}, missing)",
            ErrorKind::Reference,
            "missing is not defined",
        ),
        (
            "Customer.findOrCreate(note(\"match\", 5), note(\"defaults\", {}))",
            ErrorKind::Type,
            "findOrCreate expects an object",
        ),
        (
            "Customer.findOrCreate(note(\"match\", {\"a b\": 1}), note(\"defaults\", 5))",
            ErrorKind::Type,
            "findOrCreate expects an object",
        ),
        (
            "Customer.findOrCreate(note(\"match\", {\"a b\": 1}), note(\"defaults\", {\"c d\": 2}))",
            ErrorKind::Type,
            "Cannot use 'a b' as a property",
        ),
        (
            "Customer.findOrCreate(note(\"match\", {name: \"Ann\"}), note(\"defaults\", {\"c d\": 2}))",
            ErrorKind::Type,
            "Cannot use 'c d' as a property",
        ),
        (
            "Customer.findOrCreate(note(\"match\", {name: \"Ann\"}), note(\"defaults\", 5))",
            ErrorKind::Type,
            "findOrCreate expects an object",
        ),
    ] {
        let source = format!("{setup}{call}");
        assert_eq!(failure(&source), raised(kind, message, line), "{call}");
        let mut runtime = Runtime::new();
        runtime.run(setup).unwrap();
        assert!(runtime.run(call).is_err(), "{call}");
        assert_eq!(
            outcome_in(&mut runtime, "[trail, Customer.length]"),
            Ok(json!([[], 1])),
            "{call}"
        );
        checked += 1;
    }
    assert_eq!(checked, 12);
}

#[test]
fn errors_have_their_messages_and_placement_whatever_the_population() {
    let expects = "findOrCreate expects an object";
    let mut checked = 0;
    for population in ["", "C(name=\"Ann\")\nC(name=\"Bo\")\n"] {
        let lines = population.lines().count();
        for (call, message) in [
            ("C.findOrCreate()", expects),
            ("C.findOrCreate(null)", expects),
            ("C.findOrCreate(undefined)", expects),
            ("C.findOrCreate(5)", expects),
            ("C.findOrCreate(\"Ann\")", expects),
            ("C.findOrCreate(true)", expects),
            ("C.findOrCreate([1])", expects),
            ("C.findOrCreate(x -> x)", expects),
            ("C.findOrCreate(C)", expects),
            ("C.findOrCreate({name: \"Ann\"}, 5)", expects),
            ("C.findOrCreate({name: \"Ann\"}, \"x\")", expects),
            ("C.findOrCreate({name: \"Ann\"}, false)", expects),
            ("C.findOrCreate({name: \"Ann\"}, [1])", expects),
            ("C.findOrCreate({name: \"Ann\"}, x -> x)", expects),
            ("C.findOrCreate({name: \"Ann\"}, C)", expects),
            (
                "C.findOrCreate({\"first name\": \"Ann\"})",
                "Cannot use 'first name' as a property",
            ),
            (
                "C.findOrCreate({\"a.b\": 1})",
                "Cannot use 'a.b' as a property",
            ),
            (
                "C.findOrCreate({\"if\": 1})",
                "Cannot use 'if' as a property",
            ),
            (
                "C.findOrCreate({name: \"Ann\"}, {\"a.b\": 1})",
                "Cannot use 'a.b' as a property",
            ),
            (
                "C.findOrCreate({\"x y\": 1}, {\"a.b\": 1})",
                "Cannot use 'x y' as a property",
            ),
            ("C.findOrCreate({\"x y\": 1}, 5)", expects),
            ("c = C.findOrCreate(5)", expects),
            ("o = {}\no.c = C.findOrCreate(5)", expects),
            ("flag = 0\nif C.findOrCreate(5): flag = 1", expects),
            ("def f() => C.findOrCreate(5)\nf()", expects),
        ] {
            let source = format!("class C(this.name)\n{population}{call}");
            let line = lines + call.lines().count() + 1;
            assert_eq!(
                failure(&source),
                raised(ErrorKind::Type, message, line),
                "{source}"
            );
            checked += 1;
        }
    }
    let rule = "class C(this.name)\nclass O\n$O.c = C.findOrCreate({name: $O.k}, $O.d)\nO(k=\"Ann\", d={t: 1})\n";
    let mut runtime = Runtime::new();
    runtime.run(rule).unwrap();
    assert_eq!(
        failure_in(&mut runtime, "O(k=\"Bo\", d=5)"),
        raised(ErrorKind::Type, expects, 1)
    );
    assert_eq!(
        failure_in(&mut runtime, "O[0].d = \"x\""),
        raised(ErrorKind::Type, expects, 1)
    );
    assert_eq!(
        outcome_in(&mut runtime, "[O.length, C.length, O[0].d, O[0].c.name]"),
        Ok(json!([1, 1, {"t": 1}, "Ann"]))
    );
    for (source, kind, message, line) in [
        (
            "class C\nC.findOrCreate({value: 1})",
            ErrorKind::Type,
            "Cannot use 'value' as a property",
            2,
        ),
        (
            "class C(...more)\nC.findOrCreate({more: 1})",
            ErrorKind::Type,
            "Rest parameter 'more' cannot be a named constructor argument for C",
            2,
        ),
        (
            "class C\nc = C.findOrCreate({name: missing})",
            ErrorKind::Reference,
            "missing is not defined",
            2,
        ),
        (
            "c = Missing.findOrCreate({name: 1})",
            ErrorKind::Reference,
            "Missing is not defined",
            1,
        ),
    ] {
        assert_eq!(failure(source), raised(kind, message, line), "{source}");
        checked += 1;
    }
    assert_eq!(
        outcome(
            "class C(...more)\nc = C()\nc.more = 1\n[C.findOrCreate({more: 1}) == c, C.length]"
        ),
        Ok(json!([true, 1]))
    );
    assert_eq!(checked, 54);
}

#[test]
fn the_search_compares_as_equality_does_in_entry_order_and_stops_at_the_first_match() {
    let compared = as_twins(&[
        (
            "class C\nC(v=1)\nC(v=\"1\")\na = C.findOrCreate({v: \"1\"})\n[a == C[0], C.length]",
            "class C\nC(v=1)\nC(v=\"1\")\na = C.find(x -> x.v == \"1\") ?? C.from({v: \"1\"})\n[a == C[0], C.length]",
            json!([true, 2]),
        ),
        (
            "class C\nC(v=0)\na = C.findOrCreate({v: false})\nb = C.findOrCreate({v: \"\"})\n[a == C[0], b == C[0], C.length]",
            "class C\nC(v=0)\na = C.find(x -> x.v == false) ?? C.from({v: false})\nb = C.find(x -> x.v == \"\") ?? C.from({v: \"\"})\n[a == C[0], b == C[0], C.length]",
            json!([true, true, 1]),
        ),
        (
            "class C\nC(tags=[1, 2])\na = C.findOrCreate({tags: [1, 2]})\n[a == C[0], C.length]",
            "class C\nC(tags=[1, 2])\na = C.find(x -> x.tags == [1, 2]) ?? C.from({tags: [1, 2]})\n[a == C[0], C.length]",
            json!([true, 1]),
        ),
        (
            "class C\no = {k: 1}\nC(meta=o)\na = C.findOrCreate({meta: o})\nb = C.findOrCreate({meta: {k: 1}})\n[a == C[0], b == C[0], C.length]",
            "class C\no = {k: 1}\nC(meta=o)\na = C.find(x -> x.meta == o) ?? C.from({meta: o})\nb = C.find(x -> x.meta == {k: 1}) ?? C.from({meta: {k: 1}})\n[a == C[0], b == C[0], C.length]",
            json!([true, false, 2]),
        ),
        (
            "class D\nclass C\na = D()\nC(owner=a)\nc = C.findOrCreate({owner: a})\ne = C.findOrCreate({owner: D()})\n[c == C[0], e == C[0], C.length]",
            "class D\nclass C\na = D()\nC(owner=a)\nc = C.find(x -> x.owner == a) ?? C.from({owner: a})\ne = C.find(x -> x.owner == D()) ?? C.from({owner: D()})\n[c == C[0], e == C[0], C.length]",
            json!([true, false, 2]),
        ),
        (
            "class C\nC(n=\"A\", k=1)\nC(n=\"A\", k=2)\n[C.findOrCreate({n: \"A\"}).k, C.length]",
            "class C\nC(n=\"A\", k=1)\nC(n=\"A\", k=2)\n[(C.find(x -> x.n == \"A\") ?? C.from({n: \"A\"})).k, C.length]",
            json!([1, 2]),
        ),
        (
            "class C\nC(k=5)\nC(k=6)\n[C.findOrCreate({}).k, C.length]",
            "class C\nC(k=5)\nC(k=6)\n[(C.find(x -> true) ?? C.from({})).k, C.length]",
            json!([5, 2]),
        ),
        (
            "class C\nc = C.findOrCreate({})\n[c == C[0], C.length]",
            "class C\nc = C.find(x -> true) ?? C.from({})\n[c == C[0], C.length]",
            json!([true, 1]),
        ),
        (
            "class Customer(this.name)\nclass Vip extends Customer\nVip(\"Ann\")\nc = Customer.findOrCreate({name: \"Ann\"})\nv = Vip.findOrCreate({name: \"Ann\"})\n[Customer.length, Vip.length, c == Vip[0], v == Vip[0]]",
            "class Customer(this.name)\nclass Vip extends Customer\nVip(\"Ann\")\nc = Customer.find(x -> x.name == \"Ann\") ?? Customer.from({name: \"Ann\"})\nv = Vip.find(x -> x.name == \"Ann\") ?? Vip.from({name: \"Ann\"})\n[Customer.length, Vip.length, c == Vip[0], v == Vip[0]]",
            json!([1, 1, false, true]),
        ),
        (
            "class C\nC(name=\"A\", tier=1)\no = {}\nc = C.findOrCreate({name: \"A\", tier: o.missing})\n[c == C[0], C.length]",
            "class C\nC(name=\"A\", tier=1)\no = {}\nm = {name: \"A\", tier: o.missing}\nc = C.find(x -> x.name == m.name) ?? C.from({...m})\n[c == C[0], C.length]",
            json!([true, 1]),
        ),
    ]);
    assert_eq!(compared, 10);
    let program = "class C\nC(a=1, b=2)\nC(a=2, b=2)\nC(a=2, b=2)\nc = CALL";
    let mut written = Runtime::new();
    let mut spelled = Runtime::new();
    written
        .run(&program.replace("CALL", "C.findOrCreate({a: 2, b: 2})"))
        .unwrap();
    spelled
        .run(&program.replace(
            "CALL",
            "C.find(x -> x.a == 2 and x.b == 2) ?? C.from({a: 2, b: 2})",
        ))
        .unwrap();
    assert_eq!(dependencies(&written, "c"), ["$C"]);
    assert_eq!(dependencies(&spelled, "c"), ["$C"]);
    let reads = instance_reads(&mut written, "c");
    assert_eq!(reads, ["C[0].a", "C[1].a", "C[1].b"]);
    assert_eq!(reads, instance_reads(&mut spelled, "c"));
    assert_eq!(
        outcome_in(&mut written, "[c == C[1], C.length]"),
        Ok(json!([true, 3]))
    );
}

#[test]
fn a_search_that_reads_null_finds_nothing_as_its_twin_does() {
    let call = "C.findOrCreate({name: \"A\"})";
    let twin = "C.find(x -> x.name == \"A\") ?? C.from({name: \"A\"})";
    let mut compared = 0;
    for (program, expected) in [
        (
            "class C(this.name)\nC(null)\nC(\"A\")\nc = CALL\n[C.length, c.name]",
            json!([3, "A"]),
        ),
        (
            "class C(this.name)\nC(\"A\")\nC(null)\nc = CALL\n[C.length, c.name]",
            json!([2, "A"]),
        ),
        (
            "class C(this.name)\nC(null)\nC(\"A\")\nc = CALL\nd = CALL\n[C.length, c == d]",
            json!([5, false]),
        ),
        (
            "class C(this.name)\nC(\"A\")\nc = C.findOrCreate({name: null})\n[C.length, c]",
            json!([2, null]),
        ),
        (
            "class C\nC()\nc = C.findOrCreate({name: null})\n[C.length, c]",
            json!([2, null]),
        ),
    ] {
        let written = program.replace("CALL", call);
        let spelled = program.replace("CALL", twin).replace(
            "c = C.findOrCreate({name: null})",
            "m = {name: null}\nc = C.find(x -> x.name == m.name) ?? C.from({...m})",
        );
        assert_eq!(outcome(&written), Ok(expected.clone()), "{written}");
        assert_eq!(outcome(&spelled), Ok(expected), "{spelled}");
        compared += 1;
    }
    assert_eq!(
        outcome(
            "class C(this.name)\nC(null)\nC(\"A\")\nc = C.find(x -> x.name == \"A\")\n[C.length, c]"
        ),
        Ok(json!([2, null]))
    );
    assert_eq!(compared, 5);
}

#[test]
fn defaults_settle_the_statement_only_when_the_call_creates() {
    let call = "C.findOrCreate(m, d)";
    let twin = "C.find(x -> x.name == m.name) ?? C.from({...m, ...d})";
    let mut compared = 0;
    for (program, expected) in [
        (
            "class C(this.name)\nm = {name: \"A\"}\nd = null\nc = CALL\n[c, C.length]",
            json!([null, 1]),
        ),
        (
            "class C(this.name)\nC(\"A\")\nm = {name: \"A\"}\nd = null\nc = CALL\n[c.name, C.length]",
            json!(["A", 1]),
        ),
        (
            "class C(this.name)\nm = {name: \"A\"}\nd = {t: null}\nc = CALL\n[c, C.length]",
            json!([null, 1]),
        ),
        (
            "class C(this.name)\nC(\"A\")\nm = {name: \"A\"}\nd = {t: null}\nc = CALL\n[c.name, C.length]",
            json!(["A", 1]),
        ),
    ] {
        assert_eq!(
            outcome(&program.replace("CALL", call)),
            Ok(expected.clone()),
            "{program}"
        );
        assert_eq!(
            outcome(&program.replace("CALL", twin)),
            Ok(expected),
            "{program}"
        );
        compared += 1;
    }
    assert_eq!(compared, 4);
    let program = "class C(this.name)\nC(\"A\")\nm = {name: \"A\"}\nd = {t: 1}\nc = CALL";
    let mut written = Runtime::new();
    let mut spelled = Runtime::new();
    written.run(&program.replace("CALL", call)).unwrap();
    spelled.run(&program.replace("CALL", twin)).unwrap();
    assert_eq!(dependencies(&spelled, "c"), ["$C", "m"]);
    assert_eq!(dependencies(&written, "c"), ["$C", "d", "m"]);
    assert_eq!(property_reads(&spelled, "c"), ["name", "name"]);
    assert_eq!(property_reads(&written, "c"), ["name", "name", "t"]);
    for runtime in [&mut written, &mut spelled] {
        assert_eq!(
            outcome_in(runtime, "d.t = 2\nd = null\n[c.name, C.length]"),
            Ok(json!(["A", 1]))
        );
    }
}

#[test]
fn null_reads_before_the_call_and_undefined_reads_in_it_reach_the_statement_as_in_its_twin() {
    let compared = as_twins(&[
        (
            "class C(this.name)\nC(\"A\")\nn = {y: null}\nr = [n.y, C.findOrCreate({name: \"A\"})]\n[r, C.length]",
            "class C(this.name)\nC(\"A\")\nn = {y: null}\nr = [n.y, C.find(x -> x.name == \"A\") ?? C.from({name: \"A\"})]\n[r, C.length]",
            json!([null, 1]),
        ),
        (
            "class C\nC(name=\"A\")\nn = {y: null}\nm = {name: \"A\"}\nd = {}\nr = [n.y, C.findOrCreate(m, d)]\n[r, C.length]",
            "class C\nC(name=\"A\")\nn = {y: null}\nm = {name: \"A\"}\nd = {}\nr = [n.y, C.find(x -> x.name == m.name) ?? C.from({...m, ...d})]\n[r, C.length]",
            json!([null, 1]),
        ),
    ]);
    assert_eq!(compared, 2);
    let found = (
        "C.findOrCreate({name: $O.k})",
        "(C.find(x -> x.name == $O.k) ?? C.from({name: $O.k}))",
    );
    let lazy = (
        "C.findOrCreate({name: $O.k}, {tier: $O.tier})",
        "(C.find(x -> x.name == $O.k) ?? C.from({name: $O.k, tier: $O.tier}))",
    );
    let mut decided = 0;
    for (people, (call, twin), change, expected) in [
        ("C()\nC(name=\"A\")\n", found, "", json!([null, 2])),
        (
            "C()\nC(name=\"A\")\n",
            found,
            "C[0].name = \"B\"\n",
            json!([true, 2]),
        ),
        ("C(name=\"A\")\n", found, "", json!([true, 1])),
        ("", lazy, "", json!([null, 1])),
        ("", lazy, "o.tier = 1\n", json!([true, 1])),
        ("C(name=\"A\")\n", lazy, "", json!([true, 1])),
    ] {
        let program = format!(
            "class C\nclass O\n{people}if CALL.name == $O.k:\n    $O.hit = true\no = O(k=\"A\")\n{change}[o.hit, C.length]"
        );
        assert_eq!(
            outcome(&program.replace("CALL", call)),
            Ok(expected.clone()),
            "{program}"
        );
        assert_eq!(
            outcome(&program.replace("CALL", twin)),
            Ok(expected),
            "{program}"
        );
        decided += 1;
    }
    assert_eq!(decided, 6);
}

#[test]
fn a_standing_call_lives_as_its_twin() {
    let mut compared = 0;
    for (program, call, twin, expected) in [
        (
            "class Customer(this.name)\nn = \"Ann\"\nc = CALL\nn = \"Bob\"\n[c.name, Customer.length, Customer.map(x -> x.name)]",
            "Customer.findOrCreate({name: n})",
            "Customer.find(x -> x.name == n) ?? Customer.from({name: n})",
            json!(["Bob", 2, ["Ann", "Bob"]]),
        ),
        (
            "class Customer(this.name)\nann = CALL\nCustomer[0].name = \"Annie\"\n[ann.name, Customer.length, Customer.map(x -> x.name)]",
            "Customer.findOrCreate({name: \"Ann\"})",
            "Customer.find(x -> x.name == \"Ann\") ?? Customer.from({name: \"Ann\"})",
            json!(["Annie", 1, ["Annie"]]),
        ),
        (
            "class Customer(this.name)\nann = CALL\nx = Customer[0]\nx.name = \"Annie\"\n[ann.name, Customer.length, Customer.map(x -> x.name)]",
            "Customer.findOrCreate({name: \"Ann\"})",
            "Customer.find(x -> x.name == \"Ann\") ?? Customer.from({name: \"Ann\"})",
            json!(["Annie", 1, ["Annie"]]),
        ),
        (
            "class Customer(this.name)\nCustomer(\"Ann\")\nann = CALL\nCustomer[0].name = \"Annie\"\n[ann.name, Customer.length, Customer.map(x -> x.name)]",
            "Customer.findOrCreate({name: \"Ann\"})",
            "Customer.find(x -> x.name == \"Ann\") ?? Customer.from({name: \"Ann\"})",
            json!(["Ann", 2, ["Annie", "Ann"]]),
        ),
        (
            "class Customer(this.name)\nclass Order(this.buyer)\n$Order.customer = CALL\no = Order(\"Ann\")\np = Order(\"Ann\")\no.buyer = \"Bob\"\n[Customer.length, o.customer.name, p.customer.name, o.customer == p.customer]",
            "Customer.findOrCreate({name: $Order.buyer})",
            "Customer.find(c -> c.name == $Order.buyer) ?? Customer.from({name: $Order.buyer})",
            json!([2, "Bob", "Ann", false]),
        ),
        (
            "class Customer(this.name)\nclass Order(this.buyer)\n$Order.customer = CALL\no = Order(\"Ann\")\np = Order(\"Ann\")\nCustomer[0].name = \"Zed\"\n[Customer.length, o.customer.name, p.customer.name, o.customer == p.customer]",
            "Customer.findOrCreate({name: $Order.buyer})",
            "Customer.find(c -> c.name == $Order.buyer) ?? Customer.from({name: $Order.buyer})",
            json!([2, "Ann", "Ann", true]),
        ),
        (
            "class Customer(this.name)\nc = CALL\nd = CALL\n[Customer.length, c == d]",
            "Customer.findOrCreate({name: \"Ann\"})",
            "Customer.find(x -> x.name == \"Ann\") ?? Customer.from({name: \"Ann\"})",
            json!([1, true]),
        ),
        (
            "class Customer(this.name)\nann = CALL\nCustomer.remove(ann)\n[ann.name, Customer.length]",
            "Customer.findOrCreate({name: \"Ann\"})",
            "Customer.find(x -> x.name == \"Ann\") ?? Customer.from({name: \"Ann\"})",
            json!(["Ann", 1]),
        ),
        (
            "class Customer(this.name)\nann = CALL\nCustomer(\"Bo\")\nCustomer.clear()\n[ann.name, Customer.length]",
            "Customer.findOrCreate({name: \"Ann\"})",
            "Customer.find(x -> x.name == \"Ann\") ?? Customer.from({name: \"Ann\"})",
            json!(["Ann", 1]),
        ),
        (
            "class Customer(this.name)\nann = CALL\nCustomer(\"Bo\")\nCustomer.removeWhere(x -> x.name == \"Ann\")\n[ann.name, Customer.length, Customer.map(x -> x.name)]",
            "Customer.findOrCreate({name: \"Ann\"})",
            "Customer.find(x -> x.name == \"Ann\") ?? Customer.from({name: \"Ann\"})",
            json!(["Ann", 2, ["Bo", "Ann"]]),
        ),
        (
            "class Customer(this.name)\nCustomer(\"Bo\")\nCustomer(\"Cy\")\nc = CALL\nCustomer[1].name = \"Ann\"\n[c == Customer[1], Customer.length]",
            "Customer.findOrCreate({name: \"Ann\"})",
            "Customer.find(x -> x.name == \"Ann\") ?? Customer.from({name: \"Ann\"})",
            json!([true, 3]),
        ),
    ] {
        let respell = respell_with(twin, call);
        let mut written = Runtime::new();
        let mut spelled = Runtime::new();
        let result = outcome_in(&mut written, &program.replace("CALL", call));
        assert_eq!(result, Ok(expected), "{program}");
        assert_eq!(
            result,
            respelled(
                outcome_in(&mut spelled, &program.replace("CALL", twin)),
                &respell
            ),
            "{program}"
        );
        assert_eq!(
            shape(&written, &as_written),
            shape(&spelled, &respell),
            "{program}"
        );
        compared += 1;
    }
    assert_eq!(compared, 11);
}

#[test]
fn literal_arguments_file_no_entry_observation_and_variables_follow_their_keys() {
    for title in own_titles() {
        let case = own_case(title);
        let mut runtime = Runtime::new();
        runtime.run(&case.source).unwrap();
        assert_eq!(entry_observers(&runtime), Vec::<String>::new(), "{title}");
    }
    let mut literal = Runtime::new();
    literal
        .run("class C\nn = \"A\"\nc = C.findOrCreate({name: n}, {tier: 1})\nn = \"B\"")
        .unwrap();
    assert_eq!(entry_observers(&literal), Vec::<String>::new());
    let mut observed = 0;
    for (written, evaluated) in [
        ("c = C.findOrCreate(m.{name})", "c = [m.{name}]"),
        ("c = C.findOrCreate({...m}, {...m})", "c = [{...m}, {...m}]"),
    ] {
        let setup = "class C\nm = {name: \"A\", tier: 1}\n";
        let mut called = Runtime::new();
        called.run(&format!("{setup}{written}")).unwrap();
        let mut built = Runtime::new();
        built.run(&format!("{setup}{evaluated}")).unwrap();
        assert_eq!(
            entry_observers(&called),
            entry_observers(&built),
            "{written}"
        );
        observed += entry_observers(&called).len();
    }
    assert_eq!(observed, 1);
    let mut compared = 0;
    for (change, probe, expected) in [
        ("d.t = 1", "[C.length, c.t]", json!([2, 1])),
        ("m.t = 1", "[C.length, c.t]", json!([2, 1])),
        ("d.name = \"ANN\"", "[C.length, c.name]", json!([2, "ANN"])),
    ] {
        let program = format!(
            "class C\nm = {{name: \"ann\"}}\nd = {{name: \"Ann\"}}\nc = CALL\n{change}\n{probe}"
        );
        let mut written = Runtime::new();
        let mut spelled = Runtime::new();
        let result = outcome_in(
            &mut written,
            &program.replace("CALL", "C.findOrCreate(m, d)"),
        );
        assert_eq!(result, Ok(expected), "{change}");
        assert_eq!(
            result,
            outcome_in(
                &mut spelled,
                &program.replace(
                    "CALL",
                    "C.find(x -> x.name == m.name) ?? C.from({...m, ...d})"
                )
            ),
            "{change}"
        );
        assert_eq!(
            entry_observers(&written),
            entry_observers(&spelled),
            "{change}"
        );
        assert_eq!(entry_observers(&written).len(), 2, "{change}");
        compared += 1;
    }
    assert_eq!(compared, 3);
}

#[test]
fn inside_functions_the_call_reads_the_parameters_that_its_twin_cannot() {
    let call = "Customer.findOrCreate({name: n})";
    let twin = "Customer.find(x -> x.name == n) ?? Customer.from({name: n})";
    let mut compared = 0;
    for (program, line) in [
        (
            "class Customer(this.name)\ndef get(n) => CALL\nlog = []\nlog.push(get(\"Ann\") == get(\"Ann\"))\nlog.push(Customer.length)\nlog",
            4,
        ),
        (
            "class Customer(this.name)\nget = n -> CALL\nlog = []\nlog.push(get(\"Ann\") == get(\"Ann\"))\nlog.push(Customer.length)\nlog",
            4,
        ),
        (
            "class Customer(this.name)\nnames = [\"Ann\", \"Ann\"]\nxs = names.map(n -> CALL)\nlog = [xs[0] == xs[1], Customer.length]\nlog",
            3,
        ),
    ] {
        assert_eq!(
            outcome(&program.replace("CALL", call)),
            Ok(json!([true, 1])),
            "{program}"
        );
        assert_eq!(
            failure(&program.replace("CALL", twin)),
            raised(ErrorKind::Reference, "n is not defined", line),
            "{program}"
        );
        compared += 1;
    }
    assert_eq!(compared, 3);
}

#[test]
fn creation_merges_the_defaults_binds_parameters_and_stays_anonymous() {
    let compared = as_twins(&[
        (
            "class C\nc = C.findOrCreate({a: 1, b: 2}, {b: 3, c: 4})\nkeys = []\nfor key, value of c: keys.push(key)\n[keys, c.a, c.b, c.c]",
            "class C\nc = C.find(x -> x.a == 1 and x.b == 2) ?? C.from({...{a: 1, b: 2}, ...{b: 3, c: 4}})\nkeys = []\nfor key, value of c: keys.push(key)\n[keys, c.a, c.b, c.c]",
            json!([["id", "a", "b", "c"], 1, 3, 4]),
        ),
        (
            "class C(name, tier):\n  this.name = name\n  this.label = name + tier\nc = C.findOrCreate({name: \"A\"}, {tier: 2})\nd = C.findOrCreate({name: \"A\"}, {tier: 5})\n[c.name, c.label, c.tier, c == d, C.length]",
            "class C(name, tier):\n  this.name = name\n  this.label = name + tier\nc = C.find(x -> x.name == \"A\") ?? C.from({name: \"A\", tier: 2})\nd = C.find(x -> x.name == \"A\") ?? C.from({name: \"A\", tier: 5})\n[c.name, c.label, c.tier, c == d, C.length]",
            json!(["A", "A2", null, true, 1]),
        ),
        (
            "class C\n$C.big = $C.size > 2\nc = C.findOrCreate({size: 3})\n[c.big, C.length]",
            "class C\n$C.big = $C.size > 2\nc = C.find(x -> x.size == 3) ?? C.from({size: 3})\n[c.big, C.length]",
            json!([true, 1]),
        ),
        (
            "class C(this.name)\nann = C.findOrCreate({name: \"Ann\"})\nbob = C.from({name: \"Bob\"})\n[ann.id, bob.id, C.length]",
            "class C(this.name)\nann = C.find(x -> x.name == \"Ann\") ?? C.from({name: \"Ann\"})\nbob = C.from({name: \"Bob\"})\n[ann.id, bob.id, C.length]",
            json!(["obj:0", "bob", 2]),
        ),
        (
            "class C(this.name)\nclass O\no = O()\no.c = C.findOrCreate({name: \"Ann\"})\np = O()\np.c = C.findOrCreate({name: \"Ann\"})\n[o.c == p.c, o.c.id, C.length]",
            "class C(this.name)\nclass O\no = O()\no.c = C.find(x -> x.name == \"Ann\") ?? C.from({name: \"Ann\"})\np = O()\np.c = C.find(x -> x.name == \"Ann\") ?? C.from({name: \"Ann\"})\n[o.c == p.c, o.c.id, C.length]",
            json!([true, "obj:0", 1]),
        ),
        (
            "class C(this.name)\nclass O\n$O.c = C.findOrCreate({name: $O.k})\na = O(k=\"A\")\nb = O(k=\"A\")\n[a.c == b.c, a.c.id, C.length]",
            "class C(this.name)\nclass O\n$O.c = C.find(x -> x.name == $O.k) ?? C.from({name: $O.k})\na = O(k=\"A\")\nb = O(k=\"A\")\n[a.c == b.c, a.c.id, C.length]",
            json!([true, "obj:0", 1]),
        ),
        (
            "class C\nc = C.findOrCreate({id: \"x\", name: \"A\"})\n[c.id, c.name, C.length]",
            "class C\nm = {id: \"x\", name: \"A\"}\nc = C.find(x -> x.id == m.id and x.name == m.name) ?? C.from({...m})\n[c.id, c.name, C.length]",
            json!(["x", "A", 1]),
        ),
    ]);
    assert_eq!(compared, 7);
    let program =
        "class C\nclass D\nsrc = C(name=\"A\", tier=1)\nd = CALL\n[d.id, d.name, d.tier, D.length]";
    assert_eq!(
        outcome(&program.replace("CALL", "D.findOrCreate(src)")),
        Ok(json!(["obj:0", "A", 1, 1]))
    );
    assert_eq!(
        outcome(&program.replace(
            "CALL",
            "D.find(x -> x.name == src.name and x.tier == src.tier) ?? D.from({...src})"
        )),
        Ok(json!(["src", "A", 1, 1]))
    );
    let mut runtime = Runtime::new();
    let created = runtime
        .run("class C(this.name)\nC.findOrCreate({name: \"Ann\"}, {tier: 2})")
        .unwrap();
    assert!(matches!(created, Value::Object(_)), "{created:?}");
    assert_eq!(
        renumbered(&runtime.serialize_json(&created).unwrap()),
        "{\"id\":\"obj:0\",\"name\":\"Ann\",\"tier\":2.0}"
    );
    let found = runtime
        .run("C.findOrCreate({name: \"Ann\"}, {tier: 5})")
        .unwrap();
    assert_eq!(found, created);
    assert_eq!(runtime.run("C.length").unwrap(), Value::Number(1.0));
}

#[test]
fn creations_that_do_not_match_create_again_as_their_twins_do() {
    let compared = as_twins(&[
        (
            "class Customer(this.name)\nc = Customer.findOrCreate({name: \"Ann\"}, {name: \"Bob\"})\nCustomer(\"Cy\")\nCustomer(\"Di\")\n[Customer.length, Customer.map(x -> x.name)]",
            "class Customer(this.name)\nc = Customer.find(x -> x.name == \"Ann\") ?? Customer.from({...{name: \"Ann\"}, ...{name: \"Bob\"}})\nCustomer(\"Cy\")\nCustomer(\"Di\")\n[Customer.length, Customer.map(x -> x.name)]",
            json!([5, ["Bob", "Cy", "Bob", "Di", "Bob"]]),
        ),
        (
            "class Customer(this.name)\nclass Order(this.buyer)\n$Order.customer = Customer.findOrCreate({name: $Order.buyer}, {name: \"X\"})\nOrder(\"Ann\")\n[Customer.length, Order.map(o -> Customer.indexOf(o.customer))]",
            "class Customer(this.name)\nclass Order(this.buyer)\n$Order.customer = Customer.find(x -> x.name == $Order.buyer) ?? Customer.from({...{name: $Order.buyer}, ...{name: \"X\"}})\nOrder(\"Ann\")\n[Customer.length, Order.map(o -> Customer.indexOf(o.customer))]",
            json!([1, [0]]),
        ),
        (
            "class Customer(this.name)\nclass Order(this.buyer)\n$Order.customer = Customer.findOrCreate({name: $Order.buyer}, {name: \"X\"})\nOrder(\"Ann\")\nOrder(\"Bo\")\n[Customer.length, Order.map(o -> Customer.indexOf(o.customer))]",
            "class Customer(this.name)\nclass Order(this.buyer)\n$Order.customer = Customer.find(x -> x.name == $Order.buyer) ?? Customer.from({...{name: $Order.buyer}, ...{name: \"X\"}})\nOrder(\"Ann\")\nOrder(\"Bo\")\n[Customer.length, Order.map(o -> Customer.indexOf(o.customer))]",
            json!([3, [2, 1]]),
        ),
    ]);
    assert_eq!(compared, 3);
    let call = "C.findOrCreate({name: \"ann\"}, {name: \"Ann\"})";
    let twin = "C.find(x -> x.name == \"ann\") ?? C.from({...{name: \"ann\"}, ...{name: \"Ann\"}})";
    let mut written = Runtime::new();
    let mut spelled = Runtime::new();
    let mut stepped = 0;
    for (step, expected) in [
        ("class C(this.name)\nc = CALL\nC.length", json!(1)),
        (
            "C(\"Bo\")\n[C.length, C.map(x -> x.name)]",
            json!([3, ["Ann", "Bo", "Ann"]]),
        ),
        ("C(\"Cy\")\nC.length", json!(5)),
    ] {
        assert_eq!(
            outcome_in(&mut written, &step.replace("CALL", call)),
            Ok(expected.clone())
        );
        assert_eq!(
            outcome_in(&mut spelled, &step.replace("CALL", twin)),
            Ok(expected)
        );
        stepped += 1;
    }
    assert_eq!(stepped, 3);
}

#[test]
fn failures_roll_back_the_created_instance_and_everything_else() {
    let mut compared = 0;
    for (setup, twin_setup, step, twin_step, probe, expected) in [
        (
            "class C\nn = \"A\"",
            "class C\nn = \"A\"",
            "o = [C.findOrCreate({name: n}), missing]",
            "o = [C.find(x -> x.name == n) ?? C.from({name: n}), missing]",
            "[C.length, n]",
            json!([0, "A"]),
        ),
        (
            "class C\ndef make():\n  t = C.findOrCreate({name: \"A\"})\n  throw \"no\"",
            "class C\ndef make():\n  t = C.find(x -> x.name == \"A\") ?? C.from({name: \"A\"})\n  throw \"no\"",
            "make()",
            "make()",
            "C.length",
            json!(0),
        ),
        (
            "class C(name):\n  if (name == \"X\"): throw \"bad name\"\n  this.name = name\nd = {name: \"A\"}\nn = C.findOrCreate(d).name",
            "class C(name):\n  if (name == \"X\"): throw \"bad name\"\n  this.name = name\nd = {name: \"A\"}\nn = (C.find(x -> x.name == d.name) ?? C.from({...d})).name",
            "d.name = \"X\"",
            "d.name = \"X\"",
            "[n, d.name, C.length, C.map(i -> i.name)]",
            json!(["A", "A", 1, ["A"]]),
        ),
        (
            "class Line\n$Line.code = $Line.sku.toUpperCase()\na = {sku: \"a\"}\nb = {sku: 7}",
            "class Line\n$Line.code = $Line.sku.toUpperCase()\na = {sku: \"a\"}\nb = {sku: 7}",
            "xs = [Line.findOrCreate({sku: a.sku}), Line.findOrCreate({sku: b.sku})]",
            "xs = [Line.find(x -> x.sku == a.sku) ?? Line.from({sku: a.sku}), Line.find(x -> x.sku == b.sku) ?? Line.from({sku: b.sku})]",
            "Line.length",
            json!(0),
        ),
        (
            "class C",
            "class C",
            "try: o = C.findOrCreate({value: 1}) catch: o = error",
            "try: o = C.find(x -> x.value == 1) ?? C.from({value: 1}) catch: o = error",
            "[o, C.length]",
            json!(["TypeError: Cannot use 'value' as a property", 0]),
        ),
        (
            "class C",
            "class C",
            "r = suppose C.findOrCreate({name: \"A\"}): C.length",
            "r = suppose C.find(x -> x.name == \"A\") ?? C.from({name: \"A\"}): C.length",
            "[r, C.length]",
            json!([1, 0]),
        ),
        (
            "class C(name):\n  if (name == \"X\"): throw \"bad name\"\n  this.name = name",
            "class C(name):\n  if (name == \"X\"): throw \"bad name\"\n  this.name = name",
            "try: C.findOrCreate({name: \"X\"}) catch: e = error",
            "try: C.find(x -> x.name == \"X\") ?? C.from({name: \"X\"}) catch: e = error",
            "[e, C.length]",
            json!(["bad name", 0]),
        ),
    ] {
        let mut written = Runtime::new();
        let mut spelled = Runtime::new();
        written.run(setup).unwrap();
        spelled.run(twin_setup).unwrap();
        let before = shape(&written, &as_written);
        let twin_before = shape(&spelled, &as_written);
        let written_outcome = outcome_in(&mut written, step);
        assert_eq!(
            written_outcome,
            outcome_in(&mut spelled, twin_step),
            "{step}"
        );
        if written_outcome.is_err() {
            assert_eq!(shape(&written, &as_written), before, "{step}");
            assert_eq!(shape(&spelled, &as_written), twin_before, "{twin_step}");
        }
        assert_eq!(
            outcome_in(&mut written, probe),
            Ok(expected.clone()),
            "{step}"
        );
        assert_eq!(outcome_in(&mut spelled, probe), Ok(expected), "{twin_step}");
        compared += 1;
    }
    assert_eq!(compared, 7);
}

#[test]
fn nested_calls_create_what_a_chain_of_twins_creates() {
    on_large_stack(|| {
        let mut nested = "C.findOrCreate({v: 0})".to_string();
        let mut chain = vec!["class C".to_string()];
        for pass in ["a", "b"] {
            chain.push(format!("{pass}m0 = {{v: 0}}"));
            chain.push(format!(
                "{pass}0 = C.find(x -> x.v == {pass}m0.v) ?? C.from({{...{pass}m0}})"
            ));
            for level in 1..=NESTED {
                chain.push(format!("{pass}m{level} = {{v: {pass}{}}}", level - 1));
                chain.push(format!(
                    "{pass}{level} = C.find(x -> x.v == {pass}m{level}.v) ?? C.from({{...{pass}m{level}}})"
                ));
            }
        }
        for _ in 1..=NESTED {
            nested = format!("C.findOrCreate({{v: {nested}}})");
        }
        chain.push(format!("[C.length, a{NESTED} == b{NESTED}]"));
        let written =
            format!("class C\nfirst = {nested}\nsecond = {nested}\n[C.length, first == second]");
        assert_eq!(outcome(&written), Ok(json!([NESTED + 1, true])));
        assert_eq!(outcome(&chain.join("\n")), Ok(json!([NESTED + 1, true])));
        let mut deeper = nested.clone();
        for _ in 0..NESTED {
            deeper = format!("C.findOrCreate({{v: {deeper}}})");
        }
        let (kind, message, _) = failure(&format!("class C\nfirst = {deeper}"));
        assert_eq!(
            (kind, message.as_str()),
            (ErrorKind::Syntax, "Expressions are nested too deeply")
        );
    });
}

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(label: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "nucleoid-population-find-or-create-{label}-{}.nuc",
            std::process::id()
        ));
        std::fs::File::create(&path).unwrap();
        Self(path)
    }

    fn run(&self, source: &str, options: &[&str]) -> Output {
        std::fs::write(&self.0, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_nucleoid"))
            .args(options)
            .arg(&self.0)
            .output()
            .unwrap()
    }
}

impl Drop for SourceFile {
    fn drop(&mut self) {
        std::fs::remove_file(&self.0).unwrap();
    }
}

fn repl(source: &str, options: &[&str]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_nucleoid"))
        .args(options)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(source.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn files_graphs_checks_and_repl_sessions_find_or_create_instances() {
    let file = SourceFile::new("file");
    let program = "class Customer(this.name)\nCustomer(\"Ann\")\nn = \"Ann\"\nc = CALL\nn = \"Bo\"\n[c.name, Customer.length, Customer.map(x -> x.name)]";
    let call = "Customer.findOrCreate({name: n})";
    let twin = "Customer.find(x -> x.name == n) ?? Customer.from({name: n})";
    for newline in ["\n", "\r\n"] {
        for (options, expected) in [
            (&[][..], "Bo,2,Ann,Bo\n"),
            (&["--json"][..], "[\"Bo\",2.0,[\"Ann\",\"Bo\"]]\n"),
        ] {
            let written = file.run(
                &program.replace("CALL", call).replace('\n', newline),
                options,
            );
            let spelled = file.run(
                &program.replace("CALL", twin).replace('\n', newline),
                options,
            );
            assert!(written.status.success(), "{options:?} {written:?}");
            assert!(written.stderr.is_empty(), "{options:?} {written:?}");
            assert_eq!(written.stdout, spelled.stdout, "{options:?}");
            assert_eq!(String::from_utf8(written.stdout).unwrap(), expected);
        }
        for source in [
            program.replace("CALL", call),
            "class C\nC.findOrCreate(5)\n".to_string(),
        ] {
            let checked = file.run(&source.replace('\n', newline), &["--check"]);
            assert!(checked.status.success(), "{checked:?}");
            assert!(checked.stdout.is_empty() && checked.stderr.is_empty());
        }
    }
    let standing = "class C(this.name)\nC(\"Ann\")\nn = \"Ann\"\nflag = 0\nif CALL.name == \"Ann\": flag = 1\nn = \"Bob\"\n[flag, C.length]";
    for options in [&["--graph"][..], &["--json", "--graph"][..]] {
        let written = file.run(
            &standing.replace("CALL", "C.findOrCreate({name: n})"),
            options,
        );
        let spelled = file.run(
            &standing.replace("CALL", "(C.find(x -> x.name == n) ?? C.from({name: n}))"),
            options,
        );
        assert!(written.status.success(), "{options:?} {written:?}");
        assert!(spelled.status.success(), "{options:?} {spelled:?}");
        let graph = String::from_utf8(written.stdout).unwrap();
        let twin_graph = String::from_utf8(spelled.stdout).unwrap();
        assert!(
            graph.contains("if(C.findOrCreate({\"name\":n}).name==\"Ann\") [if]"),
            "{graph}"
        );
        let (values, _) = graph.split_once("logic graph").unwrap();
        let (twin_values, _) = twin_graph.split_once("logic graph").unwrap();
        assert_eq!(values, twin_values, "{options:?}");
    }
    let failed = file.run("class C\nC.findOrCreate(5)\n", &["--json"]);
    assert!(!failed.status.success(), "{failed:?}");
    assert_eq!(
        String::from_utf8(failed.stderr).unwrap(),
        "TypeError: findOrCreate expects an object (line 2, column 1)\n"
    );
    let diagnosed = file.run("class C\nC.findOrCreate(5)\n", &["--error-format", "json"]);
    assert_eq!(diagnosed.status.code(), Some(1), "{diagnosed:?}");
    assert!(diagnosed.stdout.is_empty(), "{diagnosed:?}");
    let mut record: serde_json::Value =
        serde_json::from_str(String::from_utf8(diagnosed.stderr).unwrap().trim()).unwrap();
    let source = record.as_object_mut().unwrap().remove("source").unwrap();
    assert!(
        source.as_str().unwrap().ends_with(&format!(
            "nucleoid-population-find-or-create-file-{}.nuc",
            std::process::id()
        )),
        "{source}"
    );
    assert_eq!(
        record,
        json!({"column": 1, "kind": "TypeError", "line": 2, "message": "findOrCreate expects an object"})
    );
    let session = "class Customer(this.name)\nCustomer(\"Ann\")\nn = \"Ann\"\nc = CALL\nc.name\nn = \"Bo\"\nc.name\nCustomer.length\n.exit\n";
    for (options, shown_lines) in [
        (
            &["--plain"][..],
            "null\n{\"id\":\"obj:0\",\"name\":\"Ann\"}\nAnn\n{\"id\":\"obj:0\",\"name\":\"Ann\"}\nAnn\nBo\nBo\n2\n",
        ),
        (
            &["--plain", "--json"][..],
            "null\n{\"id\":\"obj:0\",\"name\":\"Ann\"}\n\"Ann\"\n{\"id\":\"obj:0\",\"name\":\"Ann\"}\n\"Ann\"\n\"Bo\"\n\"Bo\"\n2.0\n",
        ),
    ] {
        for newline in ["\n", "\r\n"] {
            let written = repl(
                &session.replace("CALL", call).replace('\n', newline),
                options,
            );
            let spelled = repl(
                &session.replace("CALL", twin).replace('\n', newline),
                options,
            );
            assert!(written.status.success(), "{options:?} {written:?}");
            assert_eq!(written.stdout, spelled.stdout, "{options:?}");
            assert_eq!(written.stderr, spelled.stderr, "{options:?}");
            assert!(written.stderr.is_empty(), "{options:?} {written:?}");
            assert_eq!(
                String::from_utf8(written.stdout).unwrap(),
                format!("{BANNER}{shown_lines}"),
                "{options:?}"
            );
        }
    }
    for newline in ["\n", "\r\n"] {
        let errors = repl(
            &"class Customer(this.name)\nCustomer.findOrCreate(5)\nCustomer.findOrCreate({\"first name\": 1})\nCustomer.findOrCreate({name: \"Ann\"}, [1])\nCustomer.length\n.exit\n"
                .replace('\n', newline),
            &["--plain"],
        );
        assert!(errors.status.success(), "{errors:?}");
        assert_eq!(
            String::from_utf8(errors.stdout).unwrap(),
            format!("{BANNER}null\n0\n")
        );
        assert_eq!(
            String::from_utf8(errors.stderr).unwrap(),
            "TypeError: findOrCreate expects an object (line 1, column 1)\nTypeError: Cannot use 'first name' as a property (line 1, column 1)\nTypeError: findOrCreate expects an object (line 1, column 1)\n"
        );
    }
}

#[test]
fn the_synthesized_records_run_their_returns() {
    let records: Vec<Record> = include_str!("../dataset/nucleoid.synth.227.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records.len(), 12);
    let mut found = 0;
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.id, format!("synth-227-{:04}", index + 1));
        assert!(!record.description.trim().is_empty(), "{}", record.id);
        assert!(record.returns.is_some(), "{}", record.id);
        assert!(calls(&record.code) > 0, "{}", record.id);
        found += calls(&record.code);
        let count = common::assertions::protected_assertions(&tree(&record.code)).len();
        run_checked(
            &common::Case {
                title: record.id.clone(),
                source: record.code.clone(),
                expected: record.returns.clone(),
            },
            count,
        );
    }
    assert_eq!(found, SYNTH_CALLS);
}
