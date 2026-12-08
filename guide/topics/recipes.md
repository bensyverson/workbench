# Recipes: goal, shortest code, the command that shows it

Find the key for your goal, then read only that recipe. Most point at checked code already in the guide.

    loop      Start a workbench and work on it in a loop
    pick      A row or shape a person clicks to pick
    drag      A handle that drags a number in the Program (it restarts a run)
    release   Drag to set the state, release to run on from it
    plot      A series over time drawn in a frame, with an axis label
    button    A button that sends the run a record
    form      Sliders, choices and toggles that edit the Program
    text      A text box the run reads on every keystroke
    tick      Something that moves on a clock: a physics toy, a simulation
    save      A button that saves a file (a CSV, a JSON export)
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

Copy `guide/skeleton/`, rename, then repeat: edit, `wb package hash packages/<package>`, `wb bench check <program>.bench`, `wb bench play <program>.bench log.json`, `wb preview <program>.bench`. Bundle when it is clean (`guide/places/shell.md`).

## pick, drag, mistake

The skeleton holds all three: `list` (a `gridRow` per item with `on: send(pick, …)`; `step` keeps `picked`), `chart` (a `grip(.length(…))` per bar on `p.item[i].amount`) and `check` (an empty label reported at `site(p.item[i])`). See it: `wb preview program.bench` lists the gestures; `wb bench build program.bench` reports the mistake once you blank a label.

## form, text

The two checked blocks of `guide/topics/views-and-controls.md`. See it: the page's `.controls` pane, and `wb bench play` with an `edit` input.

## tick

```bench
bench 1

export builder Drop {
  height: f64 in 0...100 = 10.0,
  bounce: f64 in 0...1 = 0.7,
}

record State { y: f64, v: f64 = 0.0, out bounces: int = 0 }

pub language Drop {
  fn clock(p: Drop) -> Clock {
    return .tick(seconds: 1 / 60)
  }
  fn init(p: Drop) -> State {
    return State(y: p.height)
  }
  fn step(st: inout State, p: Drop, t: Time) {
    st.v -= 9.81 * t.dt
    st.y += st.v * t.dt
    if st.y < 0.0 {
      st.y = 0.0
      st.v = -st.v * p.bounce
      st.bounces += 1
    }
  }
  fn text(st: State, p: Drop) -> String {
    return "height {st.y:.2}, bounces {st.bounces}"
  }
}
```

See it: `wb bench play <program>.bench --program <program> --until 3 --last`. `t.dt` is the step's seconds; a `.tick` period must be a simple fraction of a second. `.frame` steps once per display frame instead.

## save

An action is a button the page draws in its Run pane; it returns a file (`reference/VIEWS.md` "Actions"):

```bench
bench 1
use "view" { Node, View, Gives, el, text }

export builder Table {
  row: [f64 max 64],
}

record State { shown: bool = true }

pub language Table {
  fn init(p: Table) -> State {
    return State()
  }
}

fn csv(p: Table) -> String {
  var out = "index,value\n"
  for (i, v) in p.row.indexed() {
    out = out + "{i},{v}\n"
  }
  return out
}

pub ui Table {
  /// Rows
  fn rows(st: State, p: Table, v: View) -> Node {
    return el(.p, .(), [text("{p.row.count} rows")])
  }

  /// Save as CSV
  action save(st: State, p: Table) -> Gives {
    if p.row.count == 0 {
      return .nothing(why: "there are no rows")
    }
    return .text(name: "{p.name}.csv", type: "text/csv", text: csv(p))
  }
}
```

Build the text in a plain `fn` you can test with `wb bench run`. `.nothing(why: "<reason>")` says why there is nothing to save. Work that is long returns `Step` and is done in slices (`[action.slices]`).

## plot, button, release

`guide/topics/simulation.md`: each a checked block. `release` is a `drag:` record into `step`; a grip on the same handle would rebuild the run and restart it.

## pad, noise

`guide/topics/audio.md`: `.triggers` with `on: hold(<input>, <index>)`, and `rng: inout Rng` for noise, in one checked block.

## presets, log

`guide/topics/testing.md`, sections 5 and 2.

## catalog, sound, pixels, compose

`guide/topics/data-files.md`, `audio.md`, `gpu.md`, `composing.md`: each opens with a checked block.
