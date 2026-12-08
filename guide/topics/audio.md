# Sound out, keys and MIDI

A package makes sound by filling a block of samples at each step; the page plays the blocks (`reference/MODULES.md` "Audio out", `[audio.*]`).

```bench
bench 1
use "view" { Node, View, el, text }

export builder Tone {
  rate: int in 8000...96000 = 44100,
  gain: f64 in 0...1 = 0.2,
}

record Key { index: int, on: bool, velocity: f64 in 0...1 }

record State {
  hz: f64 = 0.0,
  phase: f64 = 0.0,
  out level: f64 = 0.0,
}

pub language Tone {
  fn clock(p: Tone) -> Clock {
    return .audio(rate: p.rate, block: 256)
  }
  fn init(p: Tone) -> State {
    return State()
  }
  fn step(st: inout State, p: Tone, keys: [Key max 16], sound: inout Mono) {
    for k in keys {
      st.hz = if k.on { 440.0 * pow(2.0, f64(k.index - 69) / 12.0) } else { 0.0 }
    }
    var peak = 0.0
    for i in 0 ..< sound.samples.count {
      let s = if st.hz > 0.0 { sin(st.phase) * p.gain } else { 0.0 }
      sound.samples[i] = f32(s)
      peak = max(peak, abs(s))
      st.phase = (st.phase + 2.0 * pi * st.hz / f64(p.rate)) % (2.0 * pi)
    }
    st.level = peak
  }
}

pub ui Tone {
  /// Keys
  /// A to K play notes from 60; a MIDI keyboard plays its own notes.
  control keys = .triggers(count: 8, first: 60, keys: [.keyA, .keyS, .keyD, .keyF, .keyG, .keyH, .keyJ, .keyK], midi: .())

  /// Level
  fn meter(st: State, p: Tone, v: View) -> Node {
    return el(.p, .(), [text("level {st.level:.2}")])
  }
}
```

## The clock and the output

- `clock` returns `.audio(rate: <int>, block: <int>)`: rate 8000 to 96000, block 16 to 4096. 128 to 512 is a fair block: smaller costs more per second, larger delays a key by up to a block (`[audio.clock]`).
- The output is a `step` parameter `<port>: inout Mono` (`samples`) or `inout Stereo` (`left`, `right`). `Mono` and `Stereo` are the kit's: never declare them. Each list starts as `block` zeros; write by index, `<port>.samples[<i>] = f32(<s>)`, and keep the length (`[audio.output]`, `[audio.block]`). `push` breaks it (N025).
- Keep samples in -1 to 1: the device clips. `nan` plays as 0.
- One clock pairs with one output: a language with an audio output returns `.audio`, and has exactly one (`[audio.pair]`).
- The output is not state: a view cannot draw it. Keep a peak or a short history in the state for a meter or a scope.
- Time moves by blocks: `t.now` is the block index times `block / rate` (`[audio.time]`). Count samples in the state if you need a note's age.
- A sound package still needs a `ui` block with a view: the page opens a Program through its views.

## Keys and MIDI: `.triggers` and `.buttons`

- `.triggers(count: <n>, first: <m>, keys: [<one key per trigger>], midi: .())` sends `{ index, on, velocity }`. `index` is `first` plus the trigger's place, from a key, the screen or MIDI alike; with MIDI it is the note number. Velocity is 1 from a key. `midi: .(channel: <n>)` takes 1 to 16; `.()` hears every channel (`[control.devices]`).
- `.buttons(keys: [[<keys>], [<keys>]])` plays a record of `bool` fields, one per button, true while held.
- A key-held list is yours: keep a voice per key in the state.
- A held on-screen pad is `on: hold(<input>, <index>)` on any element but a native control, with `.triggers` (its `index`, `first` up to `first + count - 1`) or `.buttons` (the field's place from 0). The press sends on and the release sends off, the same records a key sends. The kit draws a held place darker (`data-held`, from a key or MIDI too): no style of your own (`[gesture.hold]`).
- **Noise** is a `step` parameter `rng: inout Rng`, kit-made, seeded per run: `rng.next()` is in 0 ..< 1, so `rng.next() * 2.0 - 1.0` is white noise (`[port.rng]`). Never hand-roll an LCG.
- An input lands at the next block not yet made, so a key is heard about one ring (about 170 ms) later (`[audio.inputs]`).

A pad with noise, hit by a key or a press:

```bench
bench 1
use "view" { Node, View, el, text, hold }

export builder Hat {
  rate: int in 8000...96000 = 44100,
}

record Hit { index: int, on: bool, velocity: f64 in 0...1 }

record State { env: f64 = 0.0, out peak: f64 = 0.0 }

pub language Hat {
  fn clock(p: Hat) -> Clock {
    return .audio(rate: p.rate, block: 256)
  }
  fn init(p: Hat) -> State {
    return State()
  }
  fn step(st: inout State, p: Hat, pad: [Hit max 8], rng: inout Rng, sound: inout Mono) {
    for h in pad {
      if h.on {
        st.env = h.velocity
      }
    }
    var peak = 0.0
    for i in 0 ..< sound.samples.count {
      let s = (rng.next() * 2.0 - 1.0) * st.env * 0.3
      sound.samples[i] = f32(s)
      peak = max(peak, abs(s))
      st.env *= 0.9995
    }
    st.peak = peak
  }
}

pub ui Hat {
  /// Pad
  /// Z and X hit the pads; a held pad is drawn held.
  control pad = .triggers(count: 2, first: 36, keys: [.keyZ, .keyX])

  /// Pads
  fn pads(st: State, p: Hat, v: View) -> Node {
    return el(.div, .(), [
      el(.button, .(on: hold(pad, 36)), [text("closed")]),
      el(.div, .(on: hold(pad, 37), style: "display:inline-block;padding:1em"), [text("open")]),
    ])
  }

  preview rest() -> (State, Hat) {
    return (State(), Hat())
  }
}
```

## Testing sound

`wb bench play <program>.bench <log>.json --until 1` runs the blocks with no device and prints the `text` and `out` values per step. `guide/topics/testing.md` has the log's shape. The page shows `T <s> s, <n> underruns`: steady underruns mean the step is too slow for real time; fewer voices or a lower rate costs less.
