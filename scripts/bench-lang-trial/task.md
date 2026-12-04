# The task: port Grotesk's outline primitives to Bench

Translate one JavaScript module into the draft of Bench you were given. Nothing runs yet: there is no parser or checker, so your draft is the only authority on what Bench accepts.

## The source

Read both files in full:

- `examples/gallery/grotesk/grotesk/prims.js`: the whole module (`path`, `poly`, `rect`, `diag`, `ring`, `band`, `shift`, `shear`, `rot180`, `bounds`, `pathData`, `fromPathData`, and the private helpers).
- `examples/gallery/grotesk/grotesk/build.js`: port these three, `GLYPH_NAMES`, `nameOf` and `shape`, into the same file. Leave out `CHARSET`, `RECIPES` and `buildFace`.

Grotesk is a type-design tool. A contour is a closed list of nodes, as a font file lists them, and a glyph is a list of contours.

## The types you need

These are facts about the data. Spell them in your draft's syntax.

- A **node** has `x` and `y` (64-bit floats) and a `type` that is one of `LINE`, `CURVE` or `OFFCURVE`.
- A **contour** is a list of nodes. A glyph's outline is a list of contours.
- A **face** (`F`) has these 64-bit float fields: `x`, `C`, `A`, `D`, `s`, `t`, `wd`, `o`, `w`, `h`, `serif`, `sb`, `track`, `tan`, and two booleans, `a2` and `g2`. The code here reads only `s`, `t`, `h`, `tan`, `w` and `sb`.
- A **recipe** (`rec` in `shape`) has `c` (a list of contours), `l` and `r` (floats), and `adv`, a float that may be absent.
- A **box** has `x0`, `y0`, `x1` and `y1`.
- `shape` returns a record with `ch` and `name` (strings), `custom` (a boolean), `adv`, `lsb`, `rsb`, `x0`, `x1`, `y0` and `y1` (floats), `contours` and `nodes` (counts), and `d` (a string of SVG path data).

## The rules

1. **Keep the behavior.** For the same inputs your port gives the same results as the original, including every character of `pathData`'s string and what `fromPathData` reads back. Where your draft cannot express the original's behavior exactly, keep the closest behavior and mark the line (rule 4).
2. **Use only what your draft gives you.** Don't use syntax or library functions it does not list. Where it refuses something the original does, use the fix the draft names.
3. **Change the shape where you must, not otherwise.** If your draft cannot say something the way the original does (the builder object `path` returns, a closure that assigns, a regular expression, a sentinel such as `Infinity`), rewrite it in the way the draft makes most natural, and say why in a comment.
4. **Mark every uncertain line** with a comment on the line before it:
   - `GUESS: <what you assumed>` for anything the draft does not settle;
   - `DIFFERS: <how>` for a behavior that is not the original's;
   - `REWRITE: <why>` for a change of shape forced by the draft.
5. **Every top-level declaration has full types**, written as your draft requires.

## What to hand back

Write **`prims.bench`**, the whole port as one file, in the output folder your brief names. Give your report as your final message, with these sections:
  1. **Difficulty**, 1 (easy) to 5 (very hard), and one paragraph on why.
  2. **Per section of the draft**: for each section you used, what helped, what misled you, and what was missing.
  3. **Guesses**: every `GUESS` line, and what you would have written if the draft had said nothing at all.
  4. **Behavior that differs**: every `DIFFERS` line and why the draft forced it.
  5. **Rewrites**: every `REWRITE`, and how much it changed the code.
  6. **Refusals you expect**: the error messages you think a checker would give your first attempt, and what each error should say to fix it.
  7. **What you would change in the draft**, most important first.
  8. **Counts**: lines in your port, and the number of `GUESS`, `DIFFERS` and `REWRITE` lines.
