# Plots: a curve from the Program, a series as it runs

A plot is a framed view (`guide/topics/drawing.md`): lines in your units, labels lifted with `at:`. Draw a whole run the Program decides, or a run's recent history as it steps.

    First:  the Curve block below; rename it to your domain's words
    Learn:  guide/topics/drawing.md for frames and `at:`
    Help:   [land.at], [land.y], [lang.clock]

## Curve: a whole run computed from the Program

A run that depends only on the Program is computed whole in `init`, on the default `.demand` clock: every edit runs `init` again and redraws the curve, which is what a plot wants. Axes, ticks and a legend are lines and lifted text in the frame; widen the extent past the data to make room for the labels. See it: `wb bench play <program>.bench --program <program>` prints `init`'s text, and `wb preview <program>.bench` the view.

```bench
bench 1
use view { Node, View, Extent, Color, el, text }

pub builder Decay {
  rate: f64 in 0.01...1 = 0.2,
  steps: int in 10...400 = 100,
}

record State { left: [f64] = [], gone: [f64] = [] }

pub language Decay {
  fn init(p: Decay) -> State {
    var st = State()
    var x = 1.0
    for i in 0 ..< p.steps {
      st.left.push(x)
      st.gone.push(1.0 - x)
      x -= p.rate * x * 0.1
    }
    return st
  }
  fn text(st: State, p: Decay) -> String {
    return "{st.left.count} points, left at the end {st.left.last ?? 0.0:.2}"
  }
}

frame chart: 2

fn series(ys: [f64], ink: Color) -> Node {
  var pts: [vec2] = []
  for (i, y) in ys.indexed() {
    pts.push(vec2(f64(i), y))
  }
  return el(.polyline, .(points: pts, stroke: ink, strokeWidth: 2.0, fill: .noPaint), [])
}

fn label(at: vec2, dx: f64, dy: f64, words: String, ink: Color) -> Node {
  return el(.text, .(at: at, dx: dx, dy: dy, fontSize: 11.0, fill: ink), [text(words)])
}

pub ui Decay {
  frame chart(st: State, p: Decay) -> Extent {
    let n = f64(p.steps)
    return Extent(min: vec2(-0.12 * n, -0.12), max: vec2(n, 1.05), y: .up)
  }

  /// Curve
  fn curve(st: State, p: Decay, v: View) -> Node @ chart {
    let n = f64(p.steps)
    var marks: [Node] = [
      el(.line, .(x1: 0.0, y1: 0.0, x2: n, y2: 0.0, stroke: .ink(of: .dim), strokeWidth: 1.0), []),
      el(.line, .(x1: 0.0, y1: 0.0, x2: 0.0, y2: 1.0, stroke: .ink(of: .dim), strokeWidth: 1.0), []),
      series(st.left, .ink(of: .accent)),
      series(st.gone, .ink(of: .ink)),
      label(vec2(n, 1.0), -60.0, 14.0, "left", .ink(of: .accent)),
      label(vec2(n, 1.0), -60.0, 28.0, "gone", .ink(of: .ink)),
    ]
    for k in 0 ..< 5 {
      let x = n * f64(k) / 4.0
      let y = f64(k) / 4.0
      marks.push(label(vec2(x, 0.0), -4.0, 14.0, "{x:.0}", .ink(of: .dim)))
      marks.push(label(vec2(0.0, y), -28.0, 4.0, "{y:.2}", .ink(of: .dim)))
    }
    return el(.svg, .(), marks)
  }

  preview full() -> (State, Decay) {
    return (State(left: [1.0, 0.6, 0.3], gone: [0.0, 0.4, 0.7]), Decay().steps(10))
  }
}

pub let first = Decay()
  .rate(0.2)
  .steps(100)
```

Text in a frame is lifted with `at:`, so a label sits at its point at any size, offset in pixels by `dx` and `dy`; `fill: .noPaint` leaves a line unfilled. A dashed line (a marker, a grid) takes `dash: [<on>, <off>]` in pixels, not `strokeDasharray`.

## Rolling: a series over time, as it runs

The state keeps the last N values; the view is one `polyline` in a frame whose x is the index. See it: `wb preview <program>.bench`, and `wb bench play <program>.bench --program <program> --until 1 --last` for the count.

```bench
bench 1
use view { Node, View, Extent, Anchor, el, text }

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
