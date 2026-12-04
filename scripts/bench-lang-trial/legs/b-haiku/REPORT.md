# REPORT (draft B, Haiku): port of Grotesk prims

*Saved by the main thread from the leg's final message: the harness refused the leg's own write of this file.*

## 1. Difficulty: 4 of 5
Arithmetic, records and lists were easy to follow. The hard part was the original's shape: `path` is a closure builder, `done()` mutates a node, `bounds` assigns outer variables from a forEach callback, `fromPathData` uses a regex, and `map` takes a function. The draft refuses or does not describe each, so 13 REWRITE lines were needed, and several type names and operators the draft never lists were guessed.

## 2. Per section of the draft
- Intro and seven tweaks: value copying made the rewrites of path, done and reverse safe. "Everything else means what it means in JavaScript" left `+=`, `!=`, unary minus, `1e-6` and for-of destructuring unclear.
- Lines and files: the continuation rule allowed breaking the Map literal and long return objects.
- Numbers: most useful. int/float, float() and int() caught `i * th`, `k / 8` and `4 / 3`. Every float literal written with `.0`, since the draft does not say whether a bare literal in a float place is accepted.
- Strings: .chars, includes, trim, split(<string>), template literals replaced the regex. No whitespace split, so split(" ") plus a filter is a DIFFERS.
- Absence: `??` with parentheses worked (`rec.adv ?? (230.0 * F.w)`). Unclear whether `adv: float?` as a record field may hold none; assumed yes.
- Records and unions: a field named `type` clashes with the declaration keyword `type <Name> =`. `{ ...first, type: "CURVE" }` replaced the mutation.
- Lists and maps: toReversed, slice, push on a let, spread and Map were enough. Lambda typing from reduce unstated.
- Variables and functions: the most friction. Top-level arrows became functions. No function-typed parameter syntax, so `map(f)` became three inline maps. A local `at` helper became a top-level atEllipse (no typing source). Lambdas cannot assign outer variables, which forced `bounds` into a pure `include` function. Tuples cannot be indexed (`t[0]`), so destructured. Top-level const types unstated.
- Control flow: clear, except whether unbraced `if` is legal.
- Also refused: unary minus not listed; assumed legal.

## 3. Guesses (13)
Type names string and boolean; field name `type`; contours and nodes as int; top-level const types (K90, EPS, GLYPH_NAMES); object literal typing inside a list spread; push with an object literal; nested arrows typed from map; unary minus (-2.0 * Math.PI, -Infinity); `!=` (three uses); reduce lambda typing; `off` fresh per curve. Without the draft's silence: `kind` instead of `type`, loops instead of nested maps, `0.0 - x` for negation, `!(x == y)` for `!=`.

## 4. Behavior that differs (2)
- numbersIn: only spaces separate numbers and parseFloat returns NaN for unreadable text. The original split on \s+ and used Number(). pathData output uses single spaces, so the round trip matches.
- fromPathData with too few numbers: v[1] traps; the original read undefined.

## 5. Rewrites (13)
Path builder to startAt, lineTo, arcTo and closeContour (about a third of the file); done's mutation to closeContour; near, at and lineNodes to declared functions; signedArea's forEach to a loop; poly's reverse() to toReversed(); bounds' see closure to a pure include; k / 8 to float(k) / 8.0; the map helper inlined into shift, shear and rot180; the regex to a character walk (segments) and split (numbersIn); GLYPH_NAMES to a Map; d += to template appends. About half the module changed shape; the arithmetic and template output are nearly line for line.

## 6. Refusals expected
int*float ("convert with float()"); int/int ("use div or float"); forEach ("use for-of"); regex (should point to .chars and split); lambda assigning an outer let (should say to return a new value); reverse() on a parameter (should say toReversed()); tuple indexing (should say destructure); +=, !=, unary minus (unknown; each message should say what to write).

## 7. What to change in the draft, most important first
1. Spell out the basic syntax left to JavaScript: name the string and boolean types; top-level const with a type; whether +=, !=, unary minus and unbraced if are legal.
2. A sanctioned way to build a value in steps, and a function-type syntax for parameters (allow `(T) => U`, or document `let c = step(c, ...)`).
3. Name a whitespace split and a number reader that match JavaScript's, or say they are refused with their replacement.

## 8. Counts
Port 337 lines; GUESS 13; DIFFERS 2; REWRITE 13.
