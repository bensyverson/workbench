# Driving a run: button, drag to set, a fading trail

For a simulation or a toy whose `step` runs on a clock: send it a record, let a person set its state, leave a trail behind it. Plots are `guide/topics/plots.md`. Read `guide/topics/views-and-controls.md` first; frames and `at:` are in `guide/topics/drawing.md`.

## Button, and a Control on an event input

A button is a `.record()` Control and `el(.button, .(on: send(<input>, <Rec>(…))), [text(<label>)])`. A `union` input is refused there (A085 blames the name): make it a record. A record with no fields is `<Rec>()`, `{}` in a log. One Control on an event input is shown with `shows:` (views-and-controls.md). See it: `wb run <program>.bench`, then `press el=<element from names>` (`guide/places/shell.md`).

```bench
bench 1
use view { Node, View, el, text, send }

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

## Drag to set, release to run, a fading trail

A grip edits the Program, not the state. To set the state and let a simulation go on from there, send a drag record to `step`: `drag: drag(<input>, <Rec>(…))` on the element, with a `.record()` Control. The kit fills two fields by type (`[drag.record]`):

    point2 @ <frame>   the pointer, in frame units
    DragPhase          .preview at each move, .commit at the release, .outside on
                       leaving every target, .cancel when no commit will come

Import `DragPhase` from `"view"`. Every other field keeps the value written in the element's `<Rec>(…)`, so two handles in one view tell themselves apart by a field of your own: `drag(<input>, <Rec>(<which>: <i>))`. A log writes the point as `[x, y]` and the phase as `"preview"`.

```bench
bench 1
use view { Node, View, Extent, DragPhase, el, text, drag }

export builder Pendulum {
  length: f64 in 0.2...2 = 1.0,
}

frame sky: 2

record Aim { to: point2 @ sky = vec2(0.0, 0.0), phase: DragPhase = .preview }

record State { angle: f64 = 0.5, omega: f64 = 0.0, held: bool = false, trail: [vec2] = [] }

fn bobAt(st: State, p: Pendulum) -> vec2 {
  return vec2(p.length * sin(st.angle), -p.length * cos(st.angle))
}

pub language Pendulum {
  fn clock(p: Pendulum) -> Clock {
    return .tick(seconds: 1 / 60)
  }
  fn init(p: Pendulum) -> State {
    return State()
  }
  fn step(st: inout State, p: Pendulum, t: Time, aim: [Aim max 8]) {
    for a in aim {
      st.held = a.phase == .preview
      if st.held {
        st.angle = atan2(a.to.x, -a.to.y)
        st.omega = 0.0
      }
    }
    if !st.held {
      st.omega -= 9.81 / p.length * sin(st.angle) * t.dt
      st.angle += st.omega * t.dt
    }
    st.trail.push(bobAt(st, p))
    if st.trail.count > 60 {
      st.trail.removeFirst()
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
    let bob = bobAt(st, p)
    var marks: [Node] = []
    for i in 1 ..< st.trail.count {
      let fade: f64 in 0...1 = (f64(i) / f64(st.trail.count)).clamped()
      let a = st.trail[i - 1]
      let b = st.trail[i]
      marks.push(el(.line, .(x1: a.x, y1: a.y, x2: b.x, y2: b.y, stroke: .ink(of: .accent), strokeWidth: 2.0, opacity: fade), []))
    }
    marks.push(el(.line, .(x1: 0.0, y1: 0.0, x2: bob.x, y2: bob.y, stroke: .ink(of: .ink), strokeWidth: 2.0), []))
    marks.push(el(.circle, .(at: bob, r: 14.0, fill: .ink(of: .accent), drag: drag(aim, Aim())), []))
    return el(.svg, .(), marks)
  }

  /// Aim
  control aim = .record()

  preview rest() -> (State, Pendulum) {
    return (State(), Pendulum())
  }
}
```

The trail is a capped list of points in the state, one `.line` per segment. Its fade is a typed `let <fade>: f64 in 0...1 = (<value>).clamped()`, since `opacity` takes a range. `r: 14.0` is pixels: a lifted element is drawn in pixels around its `at:`. A drag sends records only once the pointer is 3 px from where it went down; a shorter press-and-release is a click and sends none, so a step that reads only `.preview` (as here) never hears a flick that short.
