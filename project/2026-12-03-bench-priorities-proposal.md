# Proposal: what to fix and add in Bench

*2026-12-03, session 40, leaf `bvZtV6`. For Ben to rule on; nothing here is decided or built. Evidence and every code below (L1, T4, E1 …): [the feedback inventory](2026-12-03-bench-feedback-inventory.md).*

## Reading

Bench can carry real computation: eight blind legs, four ports, and the emitted JavaScript runs within about 1 to 2 times the original except where the rewrite chose a slow idiom (inventory ▸ Speed). What costs authors time is at the edges of types: a helper is typed only by its calls, and a list built at run time loses its way across most boundaries. Several of today's walls are one missing thing, a place to say a type.

## Recommended order

| # | Work | Covers | Size | Needs Ben |
|---|---|---|---|---|
| 1 | **Bugs and false messages**: the enum `let` V002 (R6) and enum widening (R4, R5), "has no members" on a union read (R2), string-literal order (T4), the duplicate-name crash (D11), the prototype key (R13), the wrong fix lines (D3 to D8), the two wrong claims in `API.md` | R2, R4 to R6, R13, T4, D3 to D8 | small, one or two agents | no |
| 2 | **Make what exists findable**: one author page for writing a library; make queries (`filter`, `reduce` …) and pure constant calls always available and retire both options; document `"" + <number>`; narrow `=== null` and parameters, and name the working spelling in L008 | L5, N1, N2, X7, D1, D2 | small to medium | no |
| 3 | **Declared types on library functions, checked from the outside in**: a `return`, a `push`, an empty list and a literal take their type from what is declared | L1, L2, L3, L9, L10, R3, R4, T1, T2, T5; most proposals today's legs had to write | large: a design, then a blind batch | **yes: how types are written** |
| 4 | **A standard library**: `map`, `toSorted`, `findIndex`, `includes`, `slice`, a fixed-count constructor; number parsing, `toFixed`, hex; string reads in the CPU tier | L4, L6, L7, section c | medium to large | **yes: whose names** |
| 5 | **Change a record field in place** in the CPU tier | R7, the largest bend in both synth renderers | medium; aliasing needs a design | no, unless the semantics fork |
| 6 | **Budgets a function declares**, and a cheaper call counter | B1, B2, `shape` and `poly` speed | medium | no |
| 7 | Package library files and runtimes (CPU tier stages 4 and 5), then wasm and the GPU as their own designs | B4, B5 | large | later |

Items 1 and 2 can start at once. Item 3 should come before item 4: a standard library written in Bench needs declared types and, probably, more than one type per helper.

## The standard library

Both obvious spellings already half work, and legs reached for JavaScript's first. Proposed contents, in order of demand:

1. **Lists**: `map` (keeps the source's maximum), always-on queries, `findIndex`, `includes`, `indexOf`, `toSorted` (stable), `slice`, `reverse`, `flatMap`, `listOf(<n>, <f>)` or `Array.from`; `push(...<xs>)`.
2. **Numbers and text**: `"" + <number>` and `String(<x>)`, `toFixed`, `toString(16)`, `padStart`, `parseInt`, `Number(<s>)`; `length`, `charCodeAt`, `slice`, `indexOf`, `includes` on strings; `String.fromCodePoint`.
3. **Not asked for**: vectors, `clamp`, `lerp`, random numbers. Leave them out until a workbench needs them.

Each must give the same answer in the interpreter, emitted JavaScript and a later wasm target, so number parsing and formatting need a stated algorithm, not "whatever the host does".

## Two questions only Ben can settle

**1. How does a library function say its types?** Bench is a JavaScript subset, so there is no syntax for it.

| Option | For | Against |
|---|---|---|
| **JSDoc comments (recommended)** | agents write them unprompted; stays valid JavaScript; sits beside the function; this repo already uses them | a comment becomes load-bearing; the kit needs its own reader for a subset |
| A sidecar declaration in `kit/define`'s types | one type vocabulary; no parser | types sit apart from the code; verbose; names the same function twice |
| TypeScript annotations | what agents know best | a new parser and a file that is not JavaScript; the page can no longer run it as is |

**2. Whose names does the standard library use?** Recommended: **ECMAScript's names and meaning wherever ECMAScript has one** (with `toSorted` for sort, since lists are values), and kit names only where it has none. The alternative, a smaller set of kit names, is easier to lower to other targets and to bound, but every blind leg would guess the JavaScript name first.

## Smaller forks, with the call I would make

- **Should authors see two tiers?** Keep both. Revisit after item 3, when it is clear how much still falls to the CPU tier only for want of a list.
- **How to specialize a helper** (T1 to T3): declared types first (item 3), then specialization only if legs still hit it.
- **Speed work**: none yet beyond item 6. The 5 to 14 times figures were the rewrite's own byte and digit loops or timing noise.

## Next test

After items 1 to 3, rerun two of today's tasks (Grotesk for nested lists, synth for state) with the same signatures, so the change shows in the scores.
