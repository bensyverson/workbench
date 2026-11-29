# Shape probes: what the kit does with a nested argument value today

The probes behind [the recursive shape draft](../../project/2026-11-29-recursive-shape-draft.md) (leaf `DhdhAm`, 2026-11-29). They show, on a shape unrolled by hand four levels deep, what already works for a tree written as a nested literal (its address, site, override, write-back, refs and record), what a self-referencing shape does (a RangeError inside `defineGrammar`), and what named nodes with `ref()` cannot refuse (a node inside itself, placed twice, or placed nowhere).

```
node scripts/shape-probes/today.js
```

It prints one line per case of the draft's table and exits 0. `grammars.js` holds the Grammars the cases use. These are a record of the kit at commit `76e2d6a`: when the recursive shape is built, the cases that show a gap become its red tests, and this folder can go.

Excluded from `tsconfig.json`: the probes are untyped on purpose.
