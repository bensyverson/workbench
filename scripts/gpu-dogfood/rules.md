# GPU tasks: the rules and what to hand back

Each task asks you to write one file in Bench whose view draws a picture computed per pixel on the GPU: a `gpu` function (MODULES.md "GPU functions (draft)") shown by a `surface` node (VIEWS.md "A GPU surface (draft)"), with the `shade` package's helpers. The subset, the checks and the node are **drafts**: the pages say what is not built. What you write, what the checker and `wb gpu` say about it, and your report are the data.

## Known gaps: what the pages say is not built

The check script prints these as KNOWN GAP, and they do not fail it. They are not your errors:

- **`f32 in <lo>...<hi>` does not parse yet** (E001 at `in`), and `.clamped()` does not lower. The pages' route for a float to an integer, **floor, then clamp, then convert** (`[gpu.whole]`), needs both. Write it as the page says anyway, since **we want to learn whether that route reads as the natural way to write it**; the script then checks a copy of your file with the range taken off, so the rest of the file is still checked.
- **Every operation that can trap is refused R007 today, proven or not**: a conversion `int(<x>)` or `u32(<x>)` of a float, a list index, an integer `/` or `%`, so `[gpu.proven]` admits nothing yet. A conversion or an index is listed as a gap; an integer `+`, `-` or `*` is **not** (wrapping operators exist: `+%`, `-%`, `*%`), so write those as the page says.
- **The `shade` package's `vnoise` and `fbm` do not lower to the GPU yet**: their lattice step takes a cell from a float with `int(<x>)` and `u32(<x> & <mask>)`, refused R007 for the same reason. `ihash`, `fract`, `clamp`, `smoothstep` and `pmod` lower. Use `vnoise` and `fbm` where the picture wants them and report what the checker said; their code is in your folder, `packages/shade/shade.bench`.
- **Records, tuples, enums, unions, optionals and lists with a `max` are refused R002** (`wb gpu` says "has no form on the GPU"). A view that wants to capture a list of surfaces or a record writes it the way the pages say and reports the refusal.

Everything else is yours to fix (an `f64` the shader reads, a float `%`, a `while`, a `u32` index, a function that calls itself, captures past the uniform space).

## The rules

1. **Use only what the four pages give you** (`README.md`, `LANGUAGE.md`, `MODULES.md`, `VIEWS.md` of `kit/bench/`; the GPU sections of the last two are the drafts). Where they don't say how to do something, choose the most natural spelling, and mark the line `// GUESS: <what you assumed>`.
2. **Where they force a shape you find awkward**, write it their way and mark the line `// STRAIN: <what you wanted to write instead, and why>`.
3. **Mark each line a known gap makes you write around** `// GAP: <what you wrote and what you would have written>`.
4. **No string may stand for a type, a name or a field.** A string is for text a person reads.
5. **A shader is Bench.** No GLSL text, no JavaScript, no canvas: the node is `surface(<shader>, .(x: …, y: …, width: …, height: …))`, and the shader a `gpu` function.
6. **Placeholders in the pages' snippets, like `<view>`, `<State>` and `<F>`, are filled from your task**, never copied. A name the task gives in words is for you to spell.
7. **A fixture package in your folder exists already** (`lensbench`, `shade`). `use` them; don't write or change them.
8. **Write only the one file your task names**, plus scratch files named `scratch-<anything>.bench`. The check script writes and deletes a `zz-shadow-<task>.bench` in your folder: leave it alone.

## How you work

Write your file, then run the check script your brief names on your folder, until it prints `all passed`. Count every run. The script runs `wb bench check` on every other `.bench` file of your folder and on yours, then `wb gpu` on your file (the shader the GPU would run, and the interpreter's color at each pixel center on a small grid: it fails when the picture is one flat color), then looks for what the task asks.

You may run the tools yourself, from inside your folder: `wb bench check <file>` (`--json` gives each finding's code), `wb gpu <file> --grid <n>` (`wb gpu --help` has the options: `--program`, `--view`, `--surface` to pick one; `--set <param>=<value>` to draw with another param, the way a slider writes it; `--pixels` to print every pixel). Draw your picture at a few param values and look at the numbers: **a picture the script accepts can still be wrong**, so check the pixels you expect (the middle, a corner, a seam).

When a message misleads you, write down what it said and what you did before you fix it. A passing script is not the finish: the whole task must be written.

## What to hand back

The one file your task names, and your report as your final message, in exactly these sections (write "not asked" for one your task does not touch):

1. **Runs:** how many times you ran the check script, and for each run one line: the number of KNOWN GAP and REAL findings, and what you did next.
2. **Misleading diagnostics:** for every message that sent you the wrong way or cost you a run: its code and text as printed, what you took it to mean, what was actually wrong, and what the message should have said.
3. **Fixes you wished the checker had offered:** each place you could see the repair but the message did not name it.
4. **Guesses:** each GUESS, what in the pages would have settled it, and, if you could test it, whether the tools settled it.
5. **Strains** and **gaps:** each STRAIN, each GAP.
6. **What you reached for first:** every spelling or idea you wrote or nearly wrote from elsewhere (GLSL, a shader toy, WebGL, a canvas, `mix`, `step` or `smoothstep` as in GLSL, a `%` on floats, an integer cast), which one, and what the checker said.
7. **The `gpu` word:** where you wrote it (a builder field, a function type, a lambda), whether "the place says where the function runs, never the function" (`[gpu.flow]`) read as natural, and what you tried first.
8. **Refusals and fix-its:** each R code you met (R001 to R008): its message, its tip, whether the tip named the way out, and what you did. Count how many runs each cost.
9. **Wrapping operators:** whether `+%`, `-%`, `*%` and the table of traps (`[gpu.traps]`) read as natural, whether you reached for a plain `+` first, and whether you needed integers at all.
10. **Float to int:** how you first wrote a float-to-integer step; whether floor, then clamp, then convert (`[gpu.whole]`) read as natural, or what you would have written; what the checker and `wb gpu` said; whether `vnoise` and `fbm` refused as the rules say. **Say plainly whether this route reads as natural to you, yes or no, and why.**
11. **Params as uniforms:** how reading a param (`f32(<p>.<field>.value)` into a local, `[gpu.f64]`, `[gpu.capture-whole]`) and the uniforms table that `wb gpu` printed read: whether a slider changing the number and never the shader was clear, and what you captured.
12. **The surface node and its pixel input:** the rectangle (`x`, `y`, `width`, `height`), the frame's units, the pixel's input (`[gpu.pixel]`: its center, y up or down), the lifted layer, the labels and axes drawn outside it, and what you had to guess about where a point of the picture is.
13. **The `shade` package:** which functions you used, which you looked for and did not find, and anything its code or doc comments left unclear.
14. **What you would change** in `MODULES.md`, `VIEWS.md`, `LANGUAGE.md` and the `shade` package, most important first.
15. **Difficulty**, 1 (easy) to 5 (very hard), and one sentence why; then **Counts:** lines in each file you wrote, and the number of GUESS, STRAIN and GAP lines.
16. **The drafts, rule by rule:** for each rule id in plain brackets (`[gpu.…]`) you relied on or looked for, one line: `<id>: clear | misled | missing | unsure`, and for the last three, what you read, what you did and what would have helped. Then **what you expect the finished checks to say about your file** once every gap above is built: for each place you are unsure the file is right, which refusal (R001 to R008, or a new one you wish existed) you expect, or `none`.
