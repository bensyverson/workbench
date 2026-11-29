# Shape probes: what the kit does with a nested argument value today

The probes behind [the recursive shape draft](../../project/2026-11-29-recursive-shape-draft.md) (leaf `DhdhAm`, 2026-11-29). They show, on a shape unrolled by hand four levels deep, what already works for a tree written as a nested literal (its address, site, override, write-back, refs and record), what a self-referencing shape does (a RangeError inside `defineGrammar`), and what named nodes with `ref()` cannot refuse (a node inside itself, placed twice, or placed nowhere).

```
node scripts/shape-probes/today.js
```

It prints one line per case of the draft's table, then section 5's, and exits 0. `grammars.js` holds the Grammars the cases use. Sections 1 to 4 were first a record of the kit at commit `76e2d6a`, before the recursive shape. Since it was built (leaf `jA3o7s`, 2026-11-29) they print what the kit does now: cases 1a and 1b are D036 where they were a RangeError, 1d is accepted, and 2b carries the leaf's `min` and `max`; 2d, 2f and 2h keep their wording, since section 2's Grammar is still unrolled by hand and names no shape. Section 5 runs section 2's cases again on the same tree under a named shape (`gn`, and `gd` with `depth: 3`): the misfits name the innermost place once, the deeper value builds, and too deep or a value that holds itself is said as that. The gaps are the red tests of `kit/define/test/named-shapes.test.js`; this folder stays as the case list.

Excluded from `tsconfig.json`: the probes are untyped on purpose.
