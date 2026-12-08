# Driving a run: plot, button, drag to set

For a simulation or a toy whose `step` runs on a clock: draw its history, send it a record, let a person set its state. Read `guide/topics/views-and-controls.md` first; frames and `at:` are in `guide/topics/drawing.md`.

## Plot: a series over time

The state keeps the last N values; the view is one `polyline` in a frame whose x is the index. See it: `wb preview <program>.bench`, and `wb bench play <program>.bench --program <program> --until 1 --last` for the count.

```bench
bench 1
use "view" { Node, View, Extent, Anchor, el, text }

export builder Wave {
  hz: f64 in 0.1...5 = 1.0,
}

record State { t: f64 = 0.0, history: [f64] = [] }

pub language Wave {
  fn clock(p: Wave) -> Clock {
    return .tick(seconds: 1 / 30)
  }
  fn init(p: Wave) -> State {
    return State()
  }
  fn step(st: inout State, p: Wave, t: Time) {
    st.t += t.dt
    st.history.push(sin(2.0 * pi * p.hz * st.t))
    if st.history.count > 120 {
      st.history.removeFirst()
    }
  }
  fn text(st: State, p: Wave) -> String {
    return "{st.history.count} samples"
  }
}

frame plot: 2

pub ui Wave {
  frame plot(st: State, p: Wave) -> Extent {
    return Extent(min: vec2(0.0, -1.0), max: vec2(120.0, 1.0), y: .up)
  }

  /// Signal
  fn signal(st: State, p: Wave, v: View) -> Node @ plot {
    var pts: [vec2] = []
    for (i, y) in st.history.indexed() {
      pts.push(vec2(f64(i), y))
    }
    return el(.svg, .(), [
      el(.polyline, .(points: pts, stroke: .ink(of: .accent), strokeWidth: 2.0, fill: .noPaint), []),
      el(.text, .(at: vec2(0.0, 1.0), dx: 4.0, dy: 12.0, fontSize: 11.0, fill: .ink(of: .dim)), [text("signal, last 120 steps")]),
    ])
  }

  preview full() -> (State, Wave) {
    return (State(history: [0.0, 0.5, 1.0, 0.5, 0.0]), Wave())
  }
}
```

Text in a frame is lifted with `at:`, so a label sits in a corner at any size; `fill: .noPaint` leaves a line unfilled.

## Button, and a Control on an event input

A button is a `.record()` Control and `el(.button, .(on: send(<input>, <Rec>(…))), [text(<label>)])`. A `union` input is refused there (A085 blames the name): make it a record. A record with no fields is `<Rec>()`, `{}` in a log. One Control on an event input is shown with `shows:` (views-and-controls.md). See it: `wb bench play <program>.bench --program <program> --input '{"T": "1/4", "kind": "event", "name": "<input>", "value": {}}'`.

```bench
bench 1
use "view" { Node, View, el, text, send }

export builder Counter {
  start: f64 in 0...100 = 10.0,
}

record Reset { }

record Level { value: f64 in 0...100 }

record State { level: f64 = 0.0, resets: int = 0 }

pub language Counter {
  fn init(p: Counter) -> State {
    return State(level: p.start)
  }
  fn step(st: inout State, p: Counter, reset: [Reset max 4], level: [Level last 1]) {
    for r in reset {
      st.level = p.start
      st.resets += 1
    }
    for l in level {
      st.level = l.value
    }
  }
  fn text(st: State, p: Counter) -> String {
    return "level {st.level:.1}, resets {st.resets}"
  }
}

pub ui Counter {
  /// Reset
  control reset = .record()
  /// Level
  control level = .number(shows: (st) => st.level)

  /// Panel
  fn panel(st: State, p: Counter, v: View) -> Node {
    return el(.div, .(), [
      el(.button, .(on: send(reset, Reset())), [text("Reset")]),
      el(.button, .(on: send(level, .(value: 50.0))), [text("Half")]),
    ])
  }

  preview rest() -> (State, Counter) {
    return (State(), Counter())
  }
}
```

## Drag to set, release to run

A grip edits the Program, which rebuilds the run and restarts it. To set the state and let a simulation go on from there, send a drag record to `step`: `drag: drag(<input>, <Rec>())` on the element, with a `.record()` Control. The kit fills the record by field type: `point2 @ <frame>` gets the pointer in frame units, and `DragPhase` (import it from `"view"`) gets `.preview` while it moves and `.commit` at the release (`[drag.record]`). A log writes the point as `[x, y]` and the phase as `"preview"`.

```bench
bench 1
use "view" { Node, View, Extent, DragPhase, el, text, drag }

export builder Pendulum {
  length: f64 in 0.2...2 = 1.0,
}

frame sky: 2

record Aim { to: point2 @ sky = vec2(0.0, 0.0), phase: DragPhase = .preview }

record State { angle: f64 = 0.5, omega: f64 = 0.0, held: bool = false }

pub language Pendulum {
  fn clock(p: Pendulum) -> Clock {
    return .tick(seconds: 1 / 60)
  }
  fn init(p: Pendulum) -> State {
    return State()
  }
  fn step(st: inout State, p: Pendulum, t: Time, aim: [Aim max 8]) {
    for a in aim {
      if a.phase == .preview {
        st.held = true
        st.angle = atan2(a.to.x, -a.to.y)
        st.omega = 0.0
      } else {
        st.held = false
      }
    }
    if !st.held {
      st.omega -= 9.81 / p.length * sin(st.angle) * t.dt
      st.angle += st.omega * t.dt
    }
  }
  fn text(st: State, p: Pendulum) -> String {
    return "angle {st.angle:.2}, held {st.held}"
  }
}

pub ui Pendulum {
  frame sky(st: State, p: Pendulum) -> Extent {
    return Extent(min: vec2(-2.0, -2.0), max: vec2(2.0, 1.0), y: .up)
  }

  /// Pendulum
  /// Drag the bob and let go: it swings from there.
  fn swing(st: State, p: Pendulum, v: View) -> Node @ sky {
    let bob = vec2(p.length * sin(st.angle), -p.length * cos(st.angle))
    return el(.svg, .(), [
      el(.line, .(x1: 0.0, y1: 0.0, x2: bob.x, y2: bob.y, stroke: .ink(of: .ink), strokeWidth: 2.0), []),
      el(.circle, .(at: bob, r: 14.0, fill: .ink(of: .accent), drag: drag(aim, Aim())), []),
    ])
  }

  /// Aim
  control aim = .record()

  preview rest() -> (State, Pendulum) {
    return (State(), Pendulum())
  }
}
```
