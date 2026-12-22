# A picture computed per pixel

A `surface` node fills a rectangle of a view with a `gpu` function's color, computed per pixel on the GPU (`reference/VIEWS.md` "A GPU surface", `reference/MODULES.md` "GPU functions"). The same function runs on the CPU with the same results, within 1e-3 (`[gpu.agree]`).

```bench
bench 1
use view { Node, View, Extent, el, surface }
use shade { fract, smoothstep }

pub builder Bands {
  scale: Param<f64>,
}

record State { shown: bool = true }

pub language Bands {
  fn init(p: Bands) -> State {
    return State()
  }
}

fn shade(uv: vec2f, k: f32) -> vec4f {
  let d = length(uv - vec2f(0.5, 0.5)) * k
  let band = smoothstep(0.4, 0.6, fract(d))
  return vec4f(band, 0.3, 1.0 - band, 1.0)
}

pub let bands = Bands()
  .scale(param(6.0, in: 1.0...40.0))

frame square: 2

pub ui Bands {
  frame square(st: State, p: Bands) -> Extent {
    return Extent(min: vec2(0.0, 0.0), max: vec2(1.0, 1.0), y: .up)
  }
  /// Bands
  fn picture(st: State, p: Bands, v: View) -> Node @ square {
    let k = f32(p.scale.value)
    return el(.svg, .(), [surface((uv) => shade(uv, k), .(x: 0.0, y: 0.0, width: 1.0, height: 1.0))])
  }
}
```

## The shape

- `surface((<pt>) => <vec4f>, .(x: <x>, y: <y>, width: <w>, height: <h>))` goes in an `.svg`, in frame units in a framed view (`[gpu.surface]`).
- The lambda gets each pixel's center **in the surface's own units**, as a `vec2f`, and returns red, green, blue, alpha, each 0 to 1 (`[gpu.pixel]`). In a `y: .up` frame row 0 is at the bottom.
- Write the lambda in place in `surface(…)`. Bound to a `let` it needs its type: `let <f>: gpu (vec2f) -> vec4f = (<pt>) => …`.
- A builder field may hold one: `<field>: gpu (vec2f) -> vec4f`, used as `surface(p.<field>, …)` (`[gpu.word]`).
- The surface is drawn above the view's other shapes: put axes and labels outside its rectangle.

## What a `gpu` function may hold

- Types: `f32`, `int`, `u32`, `bool`, `vec2f`, `vec3f`, `vec4f`, records and lists with a `max` of these. **No `f64`** (R001): compute in `f32`. A literal takes its place's type; a lone `let <k> = 0.5` is `f64`, so write `let <k>: f32 = 0.5` (`[gpu.literals]`).
- **Captures are uniforms.** Read what the shader needs into an `f32` local first, `let <k> = f32(p.<param field>.value)` or `f32(st.<field>)`, and use that. A lambda that reads `st.<field>` captures all of `st`, and a state with an `f64` or a `String` is refused (`[gpu.capture-whole]`, `[gpu.f64]`). A changed capture redraws with no new shader.
- A list capture past the uniform limit moves into a texture by itself: no need to cap it to fit. Read it with `.count`, `<xs>[<i>]` in a loop that `.count` bounds, or `for <x> in <xs>`, there or in a function it is passed to (a parameter of the same `max` or a larger one). Its records may hold lists of their own. Returning, binding or storing the whole list is R002, and so is making one there (`push`): build it in the view and capture it (`[gpu.uniform-limit]`).
- A `host.Picture` capture is read with `texel(<pic>, <i>, <j>)` or `sample(<pic>, <uv>)` from `"shade"` (`[gpu.types]`).
- No `while`, no recursion, no text or map functions (R002, R003, R004). A loop's count must be known: a constant, a ranged `int`, or a list's `.count` with a `max` (`[gpu.loop-bound]`). No float `%` (R006): use `pmod` from `"shade"`.
- An operation that can trap (`int(<x>)` of a float, an index) must be proven safe (R007). Float to int: `let <c>: f32 in <lo>...<hi> = floor(<x>).clamped()`, then `int(<c>)` (`[gpu.whole]`).
- `use space` has camera bases (`lookAtf`) and turns: a hand-made `cross` basis is `nan` along its up (`wb help package space`).
- `use shade` has `fract`, `smoothstep`, `ihash`, noise and more, with `2`, `3`, `4` forms for vectors (`wb help package shade`). `mix` is the core's.

## A picture that builds up

A picture that gets cleaner the longer it runs is `accumulate`: the page draws the mean of your shader over `<n>` passes, on the GPU, a few passes a frame (`[gpu.accumulate]`). Do not add up passes for it in the state.

```bench
bench 1
use view { Node, View, Extent, el, accumulateShown }

pub builder Soft {
  spread: Param<f64>,
}

record State { shown: bool = true }

pub language Soft {
  fn init(p: Soft) -> State {
    return State()
  }
}

/// Pass `k`'s offset, each axis in -0.5 to 0.5.
fn offset(k: int) -> vec2f {
  return vec2f(f32((k *% 5) & 15), f32((k *% 11 +% 3) & 15)) * (1.0 / 16.0) - vec2f(0.5, 0.5)
}

/// One sample of linear light; it may pass 1.
fn light(p: vec2f) -> vec4f {
  var v: f32 = 0.25
  if length(p - vec2f(0.5, 0.5)) < 0.3 {
    v = 4.0
  }
  return vec4f(v, v, v, 1.0)
}

/// Runs once, on the mean.
fn tone(m: vec4f) -> vec4f {
  return vec4f(m.x / (1.0 + m.x), m.y / (1.0 + m.y), m.z / (1.0 + m.z), 1.0)
}

pub let soft = Soft()
  .spread(param(0.05, in: 0.0...0.3))

frame square: 2

pub ui Soft {
  frame square(st: State, p: Soft) -> Extent {
    return Extent(min: vec2(0.0, 0.0), max: vec2(1.0, 1.0), y: .up)
  }
  /// Soft
  fn picture(st: State, p: Soft, v: View) -> Node @ square {
    let r = f32(p.spread.value)
    return el(.svg, .(), [
      accumulateShown((uv, k) => light(uv + offset(k) * r), tone, .(x: 0.0, y: 0.0, width: 1.0, height: 1.0, passes: 16)),
    ])
  }
}
```

- The shader is `gpu (vec2f, int) -> vec4f`; `<k>` runs 0 to `<n>` - 1. `accumulate(<shader>, .(…, passes: <n>))` draws the mean as it is; `accumulateShown(<shader>, <show>, .(…))` draws `<show>(mean)`.
- **Return linear light and tone-map in `<show>`.** A curve or a clamp inside the shader is applied before the mean, and the mean of curves is not the curve of the mean: the picture is biased, and no number of passes fixes it.
- No state passes from one pass to the next: derive each pass's random numbers from the point and `<k>` (`ihash`).
- The sum **restarts** whenever anything the shader reads changes. With a clock or a pass counter among it, it never gets past a few passes: let the page count.
- The Program cannot see how far the page has got.
- `wb gpu <file>.bench --grid 16 --passes 4` checks the shader and prints the CPU's answer.

**The same picture without a graphics card:** call the same `gpu` functions from `step`, for the same `<k>` in the same order, at each pixel's center, and divide once. An `image`'s first row is the top; in a `y: .up` frame the surface's first row is the bottom.

```bench-shape
var sum = vec4f(0.0, 0.0, 0.0, 0.0)
for <k> in 0 ..< <n> {
  sum = sum + <shader>(<center>, <k>)
}
<pixel> = <show>(sum / f32(<n>))
```

With many passes, keep `sum` in the state and add one pass a step, in that order. A step traps past 10,000,000 counted steps (`steps`): do some rows a step if a pass is heavier.

## Check it

`wb bench check` checks the types. The GPU rules (R codes, with the chain of calls) are checked by `wb gpu`, by `wb check` for a workbench file, and by the live page. `wb gpu <file>.bench --grid 64` prints the shader, its operations per pixel (a very heavy one can lose the page its GPU) and the CPU's color at sample pixels. A refused shader draws nothing until fixed. Nor does any surface where the browser has no WebGL2 (WB002), and the Program cannot see that: put the CPU picture behind a Control.
