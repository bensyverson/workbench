# kit/bench: the Bench language

Bench is the kit's own small language for computation: values only, no references, failure as values, the same answer on every backend. This folder is stage 1 of [the native definitions design](../../project/2026-12-04-bench-native-definitions-design.md): a parser, checker and reference interpreter for the core language. The plan is [the stage 1 plan](../../project/2026-12-04-bench-stage1-plan.md).

[`LANGUAGE.md`](LANGUAGE.md) is the spec. Every rule has an id (`[num.literal-place]`), and tests and diagnostics cite it. A language change edits the spec and its tests together. The trial drafts it came from are in [`scripts/bench-lang-trial/drafts/`](../../scripts/bench-lang-trial/drafts/); modules (stage 2) are not in it.

The code in this folder must not import Node built-ins: it runs in the page too.

## API

Nothing is built yet. Each module will get its section here as it lands.

## Codes

Free code letters, as of the stage 1 plan: A, E, I, M, O, Q, X, Y, Z (J is reserved by `kit/define`). The builder picks one letter per phase and records it here.

| Code | Meaning | Fixit |
|---|---|---|

## Traps
