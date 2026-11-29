# The rules

## What you hand in

| File | What |
|---|---|
| `lang.dialect.js`, `lang.grammar.js` | your Dialect and Grammar, as `docs/kit/START.md` teaches |
| `examples/1.js` to `examples/3.js` | the three Programs of `task.md` |
| `REPORT.md` | your report (R4) |

## The rules

- **R1. Only the kit's API and the draft's.** Every key and helper is one `docs/kit/` or `draft-api.md` names. Don't read the kit's source and don't invent API. You do not write the other languages `task.md` describes: import their builders as it says.
- **R2. How you write it is yours to choose.** Another language's Program, and a port, knob or view of it, may reach your language as the draft's `program()` and `handle()`, or as names in text that your own checks resolve, or a mix. A structure may be named things that refer to each other, a nested value, or a mix; a nested value may be a literal or calls. Choose what you judge a person and a small AI model would write correctly and read easily. No choice is the expected one.
- **R3. Nothing can be run.** There is no checker, because the draft is not built. Check your files against the pages by reading. Where a page or the draft does not settle something, decide, and say so in the report.
- **R4. The report.** `REPORT.md` has these sections, in order:
  1. **Difficulty**: 1 (trivial) to 5 (could not do it), with one sentence why
  2. **Programs and handles**: where you took a Program or a handle, where you fell back to a name as text, and why
  3. **Structure and spelling**: named things, a nested value or a mix; if a nested value, the literal, the calls or both; and why, including what you tried first
  4. **Where the draft or the pages made me guess**: the rule or snippet, quoted
  5. **What a check of mine needed from a held Program**, and whether it could read it
  6. **What I wanted to write and could not**
  7. **Mistakes refused**: for each mistake `task.md` lists, how your language refuses it (the kit, the draft's rules, or a check of yours), or why it cannot
