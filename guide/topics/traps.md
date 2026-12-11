# Traps: code that checks, then goes wrong

Each trap passes `wb bench check` and still misbehaves. They come from what past test authors hit.

A slider or handle that does nothing
  Symptom  a `to:` Control or a Grip is drawn disabled, or a drag writes nothing
  See it   the page dims it (H011); the Program has no literal at that place
  Fix      write the step in the Program file, `.<field>(<literal>)`, even when it equals
           the default; a literal in a package file is never written (H012)
  Docs     [path.literal], [control.to]

A run that never steps
  Symptom  the views never change after load
  See it   wb bench play <program>.bench --program <program>: `init` and nothing after
  Fix      a `.demand` clock steps only on an input; send one (a Control, a log), or
           return `.tick(seconds: <n>)` or `.frame` from `clock`
  Docs     [lang.clock]

A picked file that vanishes on an edit
  Symptom  after typing in the Program, the file a person picked is gone
  See it   the clock is `.demand`, or the edit changed the state record: `init` ran again
  Fix      mark the field that holds it: `keep <field>: <T> = <default>` in the state record
  Docs     [host.keep]

An edit that starts the run over
  Symptom  typing, a `to:` slider or a handle resets a count, a swing or a pattern
  See it   the clock: on every edit of the Program a `.demand` run runs `init` again;
           a `.tick`, `.frame` or `.audio` run keeps its state and steps it on with the
           edited Program, so a copy `init` made of a Program word goes stale
  Fix      keep every word in the Program and read it from `p` in `step`, where an edit
           lands at the next step. Never move a word into the state to dodge a restart.
           A grid a person clicks is a copy in the state, written back
           (guide/topics/recipes.md, `sequencer`). A restart is right, and cheap, when
           `init` computes the whole result from the Program (a curve, a trace): `.demand`
  Docs     [lang.clock], [control.generated]

A computed value pinned to its edge
  Symptom  a click picks the last row, or a value sticks at its maximum
  See it   wb bench run <file>.bench <helper> '<args>': the value before `.clamped()`
  Fix      `.clamped()` moves an out-of-range value to the nearest bound without a word;
           where out of range is a bug, convert instead (`int(<x>)` traps and says so)
  Docs     [gesture.send], [range.into]

Two inputs that swap
  Symptom  an edit and a reset sent together land in the wrong order
  See it   wb bench play with both in one step of the log
  Fix      separate event inputs share no order: declare one union with a case per
           input, and take one `[<Union> max <n>]` parameter
  Docs     [port.no-shared-order], [port.union]

Records that arrive late, or vanish
  Symptom  a burst of clicks or notes plays over several steps, or only the last counts
  See it   wb bench play with more inputs in one step than the port's limit
  Fix      `[<Rec> max <n>]` keeps every record and holds the rest for later steps;
           `[<Rec> last <n>]` keeps the newest `<n>` and drops the rest. Pick on purpose
  Docs     [port.events], [port.last]

A drawing upside down
  Symptom  a plot's high values are at the bottom
  See it   wb preview <program>.bench --markup: the frame's markup has no `scale(1 -1)`
  Fix      a frame's y runs down unless its extent says `y: .up`
  Docs     [land.y]

A view that shows its text instead
  Symptom  a pane shows the `text` hook's words, not the picture
  See it   wb preview <program>.bench with a sample that has a short or empty list: W001
  Fix      a view trapped (an index out of range); read with `<xs>.get(<i>) ?? <fallback>`
  Docs     [render.total]

Labels hidden under a picture
  Symptom  axes or handles drawn over a `surface` do not show
  See it   the page; a surface is drawn above every shape of its view
  Fix      put labels and handles outside the surface's rectangle
  Docs     [gpu.surface]

Sound that stops with N025
  Symptom  the run stops at the first audio step
  See it   wb bench play <program>.bench --program <program> --until 1
  Fix      write samples by index, `<port>.samples[<i>] = f32(<s>)`; `push` or a new
           list changes the block's length
  Docs     [audio.block]
