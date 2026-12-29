Runs Nucleoid code. Returns the value of the last line and everything the run created, changed or removed. Without `world_id` it starts a new world, and the result gives the id. Pass that id to go on in the same world with more lines. A run is all or nothing: after an error or a broken constraint the world is as before.

```
class Room(this.name, this.temp, this.target = 21)
every Room.heating = .temp < .target
if any Room.temp > 40: throw "too hot"
hall = Room("hall", 18)
[hall.heating, Room.sum(.temp)]
```

Write `=`: it states a rule, and the left side follows every later change. `:=` only stores a value once. A block is a colon and an indented body. There is no print, let, len, range or break. Read nucleoid_guide first: the syntax looks like Python but differs. The server keeps the 64 worlds used last, until it stops. To keep one longer, save its program from nucleoid_inspect.