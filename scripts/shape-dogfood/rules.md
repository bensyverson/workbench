# The rules

## What you hand in

| File | What |
|---|---|
| `lang.dialect.js`, `lang.grammar.js` | your Dialect and Grammar, as `docs/kit/START.md` teaches |
| `examples/1.js` to `examples/3.js` | the three Programs of `task.md` |
| `REPORT.md` | your report (R4) |

## The rules

- **R1. Only the kit's API and the draft's.** Every key and helper is one `docs/kit/` or `draft-api.md` names. Don't read the kit's source and don't invent API.
- **R2. How you write the structure is yours to choose.** The kit's pages teach declaring named things and referring to them by name (`name()`, `ref()`); `draft-api.md` adds a shape that holds itself, written as a nested literal or as nested calls. Use named things that refer to each other, a nested value, or a mix, whichever you judge a person and a small AI model would write correctly and read easily. No choice is the expected one.
- **R3. Nothing can be run.** There is no checker, because the draft is not built. Check your files against the pages by reading. Where a page or the draft does not settle something, decide, and say so in the report.
- **R4. The report.** `REPORT.md` has these sections, in order:
  1. **Difficulty**: 1 (trivial) to 5 (could not do it), with one sentence why
  2. **How I wrote the structure**: named things, a nested value, or a mix; and why, including what you tried first
  3. **Which spelling of a nested value**, if you used one: the literal, the calls, or both; and why
  4. **Where the draft or the pages made me guess**: the rule or snippet, quoted
  5. **What I wanted to write and could not**
  6. **Mistakes refused**: for each mistake `task.md` lists, how your language refuses it (the kit, the draft's rules, or a check of yours), or why it cannot
