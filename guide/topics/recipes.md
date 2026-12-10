# Recipes: goal, shortest code, the command that shows it

Find the key for your goal, then read only that recipe. Most point at checked code already in the guide.

    loop      Start a workbench and work on it in a loop
    pick      A row or shape a person clicks to pick
    drag      A handle that drags a number in the Program
    release   Drag to set the state, release to run on from it
    sequencer A grid a person clicks while the loop plays, kept in the Program
    curve     A whole run computed from the Program, plotted with axes and a legend
    plot      A series over time drawn as it runs
    trail     A path that fades behind a moving point
    button    A button that sends the run a record
    form      Sliders, choices and toggles that edit the Program
    text      A text box the run reads on every keystroke
    tick      Something that moves on a clock: a physics toy, a simulation
    save      A button that saves a file (a CSV, a JSON export)
    open      A person's own file, today's date, values kept between visits
    mistake   Report a Program's own mistake at its place
    presets   Several starting Programs a person can open
    log       Prove the run works from a script of inputs
    catalog   Names read from a data file
    sound     Notes from keys or MIDI, played
    pad       A held on-screen pad that plays a note or a hit
    noise     White noise for a drum or a synth
    pixels    A picture computed per pixel
    compose   Two parts in one page, wired

## loop

Copy `guide/skeleton/`, rename, then repeat: edit, `wb bench check <program>.bench`, `wb bench play <program>.bench log.json`, `wb preview <program>.bench`. Bundle when it is clean (`guide/places/shell.md`).

## pick, drag, mistake

The skeleton holds all three: `list` (a `gridRow` per item with `on: send(pick, …)`; `step` keeps `picked`), `chart` (a `grip(.length(…))` per bar on `p.item[i].amount`) and `check` (an empty label reported at `site(p.item[i])`). See it: `wb preview program.bench` lists the gestures; `wb bench build program.bench` reports the mistake once you blank a label.

## form, text

The two checked blocks of `guide/topics/views-and-controls.md`. See it: the page's `.controls` pane, and `wb bench play` with an `edit` input.

## tick

The pendulum of `guide/topics/simulation.md` steps on `.tick(seconds: 1 / 60)`: `t.dt` is the step's seconds, and a `.tick` period must be a simple fraction of a second. `.frame` steps once per display frame instead. See it: `wb bench play <program>.bench --program <program> --until 3 --last`.

## sequencer

The pattern is the Program's words. `step` seeds a copy in the state whenever the Program's text differs from the seed (an edit, a write-back), a click flips the copy, and an action writes it back as one undo step (`[action.edits]`). The `to:` slider edits the Program while the loop plays on.

```bench
bench 1
use view { Node, View, Gives, Edit, el, text, send, edit }

pub builder Loop {
  rate: f64 in 1...16 = 4.0,
  row: [String max 8],
}

record Flip { row: int in 0...7, at: int in 0...31 }

record State { seed: [String] = [], grid: [[bool]] = [], at: int = 0, wait: f64 = 0.0 }

fn seeded(st: inout State, p: Loop) {
  if st.seed != p.row {
    st.seed = p.row
    st.grid = p.row.map((r) => r.chars.map((c) => c == 'x'))
  }
}

fn written(cells: [bool]) -> String {
  var s = ""
  for on in cells {
    s = s + if on { "x" } else { "." }
  }
  return s
}

pub language Loop {
  fn clock(p: Loop) -> Clock {
    return .tick(seconds: 1 / 60)
  }
  fn init(p: Loop) -> State {
    var st = State()
    seeded(&st, p)
    return st
  }
  fn step(st: inout State, p: Loop, t: Time, flip: [Flip max 8]) {
    seeded(&st, p)
    for f in flip {
      if f.row < st.grid.count && f.at < st.grid[f.row].count {
        st.grid[f.row][f.at] = !st.grid[f.row][f.at]
      }
    }
    st.wait -= t.dt * p.rate
    if st.wait <= 0.0 {
      st.wait += 1.0
      st.at = (st.at + 1) % max(1, (st.grid.get(0) ?? []).count)
    }
  }
  fn text(st: State, p: Loop) -> String {
    return "step {st.at}, second row {written(st.grid.get(1) ?? [])}"
  }
}

pub ui Loop {
  /// Rate
  control rate = .number(to: (p) => p.rate)
  /// Flip
  control flip = .record()

  /// Grid
  fn grid(st: State, p: Loop, v: View) -> Node {
    var cells: [Node] = []
    for (r, row) in st.grid.indexed() {
      for (i, on) in row.indexed() {
        let mark = if i == st.at { "|" } else if on { "x" } else { "." }
        cells.push(el(.button, .(on: send(flip, Flip(row: r.clamped(), at: i.clamped()))), [text(mark)]))
      }
      cells.push(el(.br, .(), []))
    }
    return el(.div, .(), cells)
  }

  /// Write back
  action write(st: State, p: Loop) -> Gives {
    var changes: [Edit] = []
    for (r, row) in st.grid.indexed() {
      if r < p.row.count && written(row) != p.row[r] {
        changes.push(edit(p.row[r], written(row)))
      }
    }
    return .edits(changes: changes)
  }
}

pub let first = Loop()
  .rate(4.0)
  .row("x...x...")
  .row("..x...x.")
```

See it: `wb bench play <program>.bench <log>.json --until 1 --last` with a `flip` input; the page's Run pane draws the action's button.

## curve, plot

`guide/topics/plots.md`: each a checked block.

## button, release, trail

`guide/topics/simulation.md`: each a checked block. `release` is a `drag:` record into `step`: a grip on the same handle would edit the Program, not the state. The pendulum there leaves a fading trail.

## open

`guide/topics/host.md`: a `.file` Control, `persist`, `WallTime`, each with checked code and the `wb run` verbs.

## save, catalog

`guide/topics/data-files.md`: "Save a file" and its opening block.


## pad, noise

`guide/topics/audio.md`: `.triggers` with `on: hold(<input>, <index>)`, and `rng: inout Rng` for noise, in one checked block.

## presets, log

`guide/topics/testing.md`, sections 5 and 2.

## sound, pixels, compose

`guide/topics/audio.md`, `gpu.md`, `composing.md`: each opens with a checked block.
