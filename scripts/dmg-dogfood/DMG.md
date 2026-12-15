# dmg: a small screen run by rules (a draft)

`dmg` is a draft package, not a finished one. A Program gives it pictures drawn as text and **rules**: functions from the world to the next world. The package runs them 60 times a second and draws the screen. It has 160 by 144 pixels in four shades, which is 20 columns by 18 rows of 8 by 8 tiles. Nothing here is only for games: the words are a screen's.

Its API is Bench: `packages/dmg/types.bench` (the names, records, rules and functions) and the builder at the top of `packages/dmg/dmg.bench`. `<placeholders>` are yours to fill, never to copy.

## A Program

```bench-shape
use dmg { Dmg, <functions and types you call> }

pub let <program> = Dmg()
  .seed(<n>)                                  // optional; picks the random numbers
  .art(<art name>, [<row>, <row>, …])         // declares a picture
  .var(<value name>, <first int>)             // declares a number the world keeps
  .list(<list name>)                          // declares a list of ints, empty at first
  .sprite(art: <art name>, x: <px>, y: <px>)  // a picture on the screen (also shown:, ttl:, data:)
  .tile(art: <art name>, col: <c>, row: <r>, cols: <n>, rows: <n>)   // a rectangle of background tiles
  .text(col: <c>, row: <r>, say: (<w>) => <string>)                  // a line of text, redone every frame
  .<rule>(…)                                  // the rules below
  .bot((<w>) => <Pad>)                        // optional: holds buttons for the person
```

`<w>` is a `World`. Names are written bare (no quotes) wherever one is wanted, and a lambda may name them too.

## Art

A list of rows, one character a pixel: `.` is clear (nothing drawn), `0` lightest to `3` darkest. All rows of one picture have the same width. A picture used as a background tile is exactly 8 rows of 8. A sprite may be any size.

## Rules

Each rule takes the world and returns the next one. Lambdas cannot change their argument, so copy it, change the copy, return it:

```bench-shape
.<rule>(…, (<w>) => {
  var <next> = <w>
  <next>.<field> = <value>
  return <next>
})
```

| Step | Runs | Lambda |
|---|---|---|
| `.begin((<w>) => …)` | once before the first frame, and again after a restart | `World -> World` |
| `.frame((<w>) => …)` | every frame | `World -> World` |
| `.every(frames: <n>, run: (<w>) => …)` | every `<n>` frames (60 a second) | `World -> World` |
| `.press(button: .<button>, run: (<w>) => …)` | the frame a button goes down | `World -> World` |
| `.on(<event name>, run: (<w>, <at>) => …)` | once for each `<event name>` sent; `<at>` is what was sent with it | `(World, int) -> World` |
| `.expire((<w>, <i>) => …)` | when sprite `<i>`'s `ttl` reaches 0 (it is hidden first) | `(World, int) -> World` |

`<button>` is `up`, `down`, `left`, `right`, `a`, `b` or `start`. Rules of one kind run in the order you wrote them. One frame runs: the `press` rules, then `frame` and `every` rules, then `ttl` counts down (and `expire`), then the events.

## The world

```bench-shape
record World {
  frame: int,                       // frames run so far
  vars: [Var: int],                 // the numbers
  lists: [Var: [int]],              // the lists
  sprites: [Sprite max 40],         // index 0 is the first `.sprite` you wrote
  tiles: [int: Art],                // background: key is col + row * 20
  held: Pad,                        // buttons held now, as bools: <w>.held.<button>
  events: …,                        // sent, not yet handled
  seed: u32,
  restart: bool,                    // set true: start over from your first world, and `begin` again
}
record Sprite { art: Art, x: int, y: int, shown: bool, ttl: int, data: [Var: int] }
record Pad { up: bool, down: bool, left: bool, right: bool, a: bool, b: bool, start: bool }
```

- A sprite that is not `shown` is not drawn. `ttl` above 0 counts down one a frame and hides the sprite at 0.
- `data` holds numbers for one sprite, by `.var` names: `<next>.sprites[<i>].data[<value name>, default: 0] += 1`.
- A list is changed like any list: `<next>.lists[<list name>, default: []].push(<n>)`, `.removeFirst()`.
- A rule may add a sprite, `<next>.sprites.push(Sprite(art: <art name>, x: <px>, y: <px>))`, up to 40 (more stops the run).

## Functions

Import the ones you call: `use dmg { Dmg, value, random, emit, setTile, tileAt }`.

| Function | Gives |
|---|---|
| `value(<w>, <value name>) -> int` | the number, 0 when nothing set it |
| `random(&<next>, <below>) -> int` | a whole number in `0 ..< <below>`; `<next>` must be a `var` (the seed moves) |
| `emit(&<next>, <event name>, <at>)` | send an event; `<at>` (an int, -1 when left out) reaches the `.on` rules this frame |
| `setTile(&<next>, <col>, <row>, <art name or none>)` | put a tile in the background, or blank it |
| `tileAt(<w>, <col>, <row>) -> Art?` | the tile there, `none` if blank or off the screen |

An event's name is declared by writing `.on(<event name>, …)`; several `.on` rules may share a name.

## Text

`.text(col:, row:, say:)` writes its string from tile cell `col`, `row` in the built-in font (letters, digits, punctuation; lower case shows as capitals), 20 characters across the screen. Each character covers its 8 by 8 cell. An empty string draws nothing.

## Playing and testing

The screen view shows the picture. Controls: `pad` (arrows, X is `a`, Z is `b`, Enter is `start`) and `auto` (the bot toggle, when you wrote `.bot`).

Under `wb run` (`wb help run-verbs`), on a clock only commands move:

```bench-shape
control name=pad press=<button>          // a tap
control name=auto value=true             // the bot plays
wait for=<seconds>                       // 60 frames a second
expect text=<program> has="<part of the text below>"     // also lacks=
expect state=world.<field> has="<text>"                  // or world.sprites[<i>].<field> value=<v>
shot file=<name>.png pane=screen         // the picture, as a PNG you can open
```

`expect text=<program>` reads this, one item a line, ending in a newline: `frame <n>`, then `<value name>=<n>` for each number, `<list name>=[…]` for each list, `sprite <i> <art> <x>,<y>` for each shown sprite, `tiles <art>=<count>` for each art in the background, and `text <col>,<row> <string>` for each text step. A failed `expect` shows only the start of it. `state=world.vars` reads as `[["<value name>",<n>],…]`.
