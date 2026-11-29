# The rules

## What you hand in

| File | What |
|---|---|
| `client.dialect.js` | `export const <name> = defineDialect({...})` |
| `client.grammar.js` | `export const <builder> = defineGrammar(<name>, {...})`, importing your Dialect from `./client.dialect.js` |
| `examples/1.js` to `examples/6.js` | the six clients of `task.md`, one Program per file (R3) |
| `REPORT.md` | your report (R6) |

## The rules

- **R1. Only the kit's API.** Every key and helper is one the documentation under `docs/` names. Import only from `"kit/define"` and your own files. Don't read the kit's source.
- **R2. The two definition files are accepted** by `defineDialect` and `defineGrammar` (no `D…` code).
- **R3. Each example is a Program or a refusal.** Either it `export default`s its Program as the documentation shows, and that Program builds and lowers clean; or its first line is `// REFUSED: <what the kit or your language could not say>`, followed by the client written as far as it goes in comments. A file may hold a Program for the part that fits and a `// REFUSED:` comment for the rest; that Program must check clean.
- **R4. A mistake is refused with a message.** For each mistake a writer of clients is likely to make (a name no package declares, an output fed to an output, a control placed twice, whatever your design makes possible), your language refuses it with a message that says what to write. List in the report which mistakes are refused, which you could not make the kit refuse, and why.
- **R5. Nothing invented.** Where the kit cannot express something your design needs, don't invent keys, options or conventions, and don't hide it behind a workaround. Express what you can and report the gap.
- **R6. The report.** `REPORT.md` has these sections, in order:
  1. **Difficulty**: 1 (trivial) to 5 (could not do it), with one sentence why
  2. **The design in ten lines**
  3. **Per client**: one line each: fits, partly fits (what did not), or refused (why)
  4. **Decisions**: each one, what you passed over, and why
  5. **Where the documentation misled me**: the rule or snippet, quoted
  6. **What I guessed**: what the task or the documentation did not settle
  7. **Gaps**: what you needed from the kit and did not have, smallest first, each with the client that needs it and the smallest change that would let you say it
  8. **What the core must offer**: every fact or action your language needs from the core or from a package that the task did not list
  9. **What it cannot say**
