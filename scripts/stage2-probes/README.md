# Stage 2 probes: what the kit does with a Program or a handle as an argument today

The probes behind [the Programs and handles as values draft](../../project/2026-11-29-programs-and-handles-as-values-draft.md) (leaf `hovFva`, 2026-11-29). They show what the Definition API answers today when a slot is handed another language's Program or one of its handles, what a check is handed, how far a reference to a member of a declared thing gets with no Programs involved, where a diagnostic lands when a wrapper makes the builder call, what a builder knows of its package's views, and why a hand-written call form cannot tell an options object from a first child.

```
node scripts/stage2-probes/today.js
```

It prints one block per row of the draft's table ("What the kit does today"), numbered alike, and exits 0. `grammars.js` holds the two throwaway languages the cases use (`voice`, a package with one output and one input; `host`, a data-only language that would hold it), and `wrapper.js` is the wrapper of case 5a, in a file of its own because the case is about whose file a site names.

These record the kit at commit `aac1c0c`. When Programs and handles as argument values are built, the cases that show a gap become red tests of the build leaf, and this folder can go.

Excluded from `tsconfig.json`: the probes are untyped on purpose.
