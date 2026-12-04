# Sketch: Programs, Dialects and Grammars in native Bench

*2026-12-04, session 42. A discussion sketch, not a design: the next session writes the design and probes it with blind legs (leaf `0bsBsX`). Ben's direction: "If the DSLs are just chained builders, they're barely JavaScript at all. And it does feel weird to mix languages. One solution is to make everything Bench, and make the customizable DSL fluent builder syntax part of the language", "I'm uncomfortable with how 'stringly typed' the current methods are", and, on the sketch below, "I actually love dissolving the Dialect / Grammar split; it simplifies." Related: [the Bench foundations](2026-12-04-bench-language-foundations.md), [round 4's findings](2026-12-04-bench-language-trial-round4-findings.md).*

## Direction (Ben, 2026-12-04)

- **One language:** Programs, Dialect logic and runtimes are all Bench. Views remain the declared UI exception. One set of instructions serves people writing a workbench's language and people writing libraries.
- **The Dialect/Grammar split dissolves.** Types, state, ports, the builder a Program is written in, checks and the runtime are declarations in one Bench module.
- **No inertia.** Early choices must not bind the language forever. That is what editions, a fixer and a conformance suite written as data are for. A Rust compiler via wasm stays possible as a later port against that suite, once edition 1 is frozen (LoadHigh's two-implementation period is the lesson: `../loadhigh/project/2026-11-20-python-spike-audit.md`).

## Where today's definitions are stringly typed

From the FM synth (`examples/gallery/fm-synth/fm/`) and the playground:

| Where | Today | The problem |
|---|---|---|
| Types | `"f64"`, `"str"`, `struct({ … })`, `seam: "Event<{ index: f64, on: bool, velocity: f64 }>"` | a type language written inside strings |
| References | `.op("a", …, "pluck")`, `.mod("m", "a", 1)`, `.heard("a")`, and state holding `env: "str"` | names as strings, checked only by a `ref("env")` rule at build time |
| Slots | `kind: "decl", once: true, required: true, args: [data("number", { min, max })]` | a schema written by hand beside the types |
| Diagnostics | `ctx.error("A002", "…", { tip: "…" })` | codes are strings, tips are free text |
| Edit targets | `":1.<key>"`, `arg.<tag>.<slot>#<n>:<i>.<path>` | addresses are strings, unchecked |

## The sketch: the FM synth as one module

```
bench 1

record Settings { sampleRate: int in 8000...96000, voices: int in 1...16, gain: f64 in 0...1 = 0.45, … }
record Env      { attack: f64 in 0...10, decay: f64 in 0...10, sustain: f64 in 0...1, release: f64 in 0...10 }
record Op       { ratio: f64 in 0...24, level: f64 in 0...8, feedback: f64 in 0...4 = 0, env: EnvName, … }
record Note     { note: f64 in 0...127, velocity: f64 in 0...1, start: f64, duration: f64 }
record KeyPress { index: int, on: bool, velocity: f64 }

builder Fm {
  settings: Settings                    // required, once:  .settings(…)
  env: [Env] names EnvName              // many; each declares a name:  .env(<name>, …)
  op: [Op] names OpName
  mod: [(OpName, OpName, f64 in 0...8)]
  heard: [OpName] min 1
  phrase: [Note] min 1
}

union FmProblem { tooManyOps(count: int), nothingHeard, selfModulation(op: OpName) }
fn check(p: Fm) fails FmProblem { … }

record FmState { voices: [Voice max 16], ops: [Op max 8], … }
port in key: Event<KeyPress>
fn step(st: inout FmState, keys: [KeyPress]) { … }
```

A Program:

```
bench 1
use "fm/fm.bench" { fm }

pub let bass = fm("bass")
  .settings(sampleRate: 44100, voices: 2, bits: 16, gain: 0.45)
  .env(pluck, attack: 0.002, decay: 0.4, sustain: 0.5, release: 0.15)
  .op(a, ratio: 1, level: 1, env: pluck)
  .op(m, ratio: 1, level: 2.4, feedback: 0.7, env: growl)      // refused: growl was never declared
  .mod(m, a, 1)
  .heard(a)
```

`a`, `m` and `pluck` are names, not strings. The checker knows each one's declaration and type, a typo is refused with the nearest name, and renaming one renames its uses.

## The sugar it needs, most essential first

1. **Types replace type strings.** Records, lists with a capacity, and built-in generic seam types (`Event<T>`, `Signal<T>`).
2. **Names declared in the chain.** A builder field marked `names <Kind>` makes its step's first argument introduce an identifier of type `<Kind>`. Slots of that type accept only declared names. This replaces `ref("…")` and every string reference in state.
3. **Labeled arguments for a record parameter.** `.settings(sampleRate: …, voices: …)` passes a `Settings` field by field, and the record's defaults fill the gaps. It is the one change to core call syntax, since Bench passes arguments by position today.
4. **Builders derived from a record.** Each field of a `builder` is a chain step:
   - a plain field is required once;
   - an optional field is allowed once;
   - a list field can repeat, with its minimum written as `min <n>`.

   A step with logic of its own is an ordinary function, `fn <step>(p: <Builder>, …) -> <Builder>`, which the chain calls through `a.f(b)`.
5. **Typed diagnostics.** A check is a function that `fails <Problem>`. Codes become union cases, and the message and tip are functions of the case.
6. **Number ranges: `f64 in 0...24`.** One declaration feeds the check, a slider's limits, and range proofs for the GPU and the Game Boy. The spelling needs a blind leg: `...` is Swift's, and JavaScript has none.
7. **Key paths for edit targets:** `bass.op[a].ratio` as a typed value a Grip or slider binds to, replacing address strings.
8. **Two binding times in one language.** The chain runs at build time in the interpreter, and a lambda in a slot is a run-time function the slot types (`(Ctx) -> f64`). This is the deepest change and needs its own design.

Items 1 to 5 remove the strings, 6 and 7 can come separately, and 8 is required for any of it.

## Open for the design

- **Binding time:** what may run at build time, what a slot's lambda may capture, and how today's binding-time params and build-time-only names map onto it.
- **Files:** typed decoding of a package's data files (`file languages: Json<[Language]> = "<path>"`).
- **Migration:** a fixer that rewrites the gallery's JavaScript-chain Programs (mostly mechanical), the porting of Dialect definitions and runtimes (real work), and a written criterion for deleting the JavaScript DSL path, with the two compared in shadow mode meanwhile.
- **Surface:** eight pieces of sugar against Ben's wish for a small language. The test is whether blind legs write a Dialect and a Program from a one-page description without guessing.

## Next session

1. Write the design: the sugar above, binding time, and how a module replaces `defineDialect`, `defineGrammar` and `defineRuntime`.
2. Probe it with blind legs (Sonnet and Haiku), each writing one Dialect and one Program from a one-page description:
   - the FM synth, the founding audio case;
   - the playground's `langplay`, a non-game with a large state and data files.
3. Then round 5 of the language draft and the PEG task (leaf `m6U61N`). Both feed the same reference.
