# kit/bench: the Bench language

Bench is the kit's own small language for computation: values only, no references, failure as values, the same answer on every backend. This folder is stage 1 of [the native definitions design](../../project/2026-12-04-bench-native-definitions-design.md): a parser, checker and reference interpreter for the core language. The plan is [the stage 1 plan](../../project/2026-12-04-bench-stage1-plan.md).

[`LANGUAGE.md`](LANGUAGE.md) is the spec. Every rule has an id (`[num.literal-place]`), and tests and diagnostics cite it. A language change edits the spec and its tests together. The trial drafts it came from are in [`scripts/bench-lang-trial/drafts/`](../../scripts/bench-lang-trial/drafts/); modules (stage 2) are not in it.

The code in this folder must not import Node built-ins: it runs in the page too.

## API

### The parser (`parser.js`, `lexer.js`)

```js
import { parseBench } from "./kit/bench/parser.js";

const r = parseBench(src);   // { ok, tree, diagnostics }: never throws on bad input
```

- **The tree** is typed in [`tree.d.ts`](tree.d.ts). Every node has `range` (offsets) and `loc` (line from 1, column from 0), as kit/parse's tree does. `tree` is present even when `ok` is false (best effort, after error recovery), so an editor can still use it.
- **Parentheses stay in the tree** as `Paren` nodes, because `??` next to arithmetic and narrowing both need to see them.
- **One `Match` node type per position:** a statement `match` is `Match` (arms may be blocks), an expression is `MatchExpr` (arms are expressions); likewise `If` and `IfExpr`.
- **`Dot`, `Member`, `Call`, `Index`:** `.case(a: 1)` is `Dot`; `<a>.<f>(…)` is a `Call` of a `Member` (UFCS is the checker's business); `<m>[<k>, default: <v>]` is one `Index` with `default`.
- **A leading `-` on a number folds into the literal** (`Int` with `raw: "-2147483648"`) unless a postfix or `**` follows.
- **Module syntax is refused** (`E006`): `name`, `builder`, `language`, `file`, `...`, and `<type> in <a>...<b>` belong to stage 2.
- **Layout is the parser's** ([settle.lex-brackets], [settle.lex-continuation], [settle.lex-arms]): the lexer only records, per token, whether a newline came before it; the parser tracks whether a newline ends a statement here (`sig`) and whether a line starting `.case =>` is a new match arm (`arm`).
- Files: `lexer.js`; `parser-core.js` (state, recovery); `parser-types.js`; `parser-expr.js` (precedence by [decide.precedence]); `parser-stmt.js` (statements, match, patterns); `parser-decl.js` (file, `use`, declarations).

## Codes

Syntax diagnostics use letter `E` (free set at the stage 1 plan: A, E, I, M, O, Q, X, Y, Z; J is reserved by `kit/define`). A diagnostic is kit/parse's shape: `{ code, severity, message, tip, loc, range, edits? }`.

| Code | Meaning | Fixit |
|---|---|---|
| E001 | Unexpected token; the message says what was expected | |
| E002 | Unterminated string, Char literal or `{` interpolation | |
| E003 | Unexpected character, bad escape, or a lone `}` in a string | |
| E004 | Malformed number (underscore, suffix, `0x` with no digits) | |
| E005 | The edition line `bench 1` is missing, not first, or not edition 1 | inserts `bench 1` when missing |
| E006 | Module syntax (stage 2): `name`, `builder`, `language`, `file`, `...`, a field range | |
| E007 | A refused word: `throw`, `catch`, `do`, `guard`, `if let`; the tip names the replacement | |
| E008 | A line starts with a binary operator ([settle.lex-continuation]) | |
| E009 | Comparisons or `is` chained without parentheses ([decide.precedence]) | |
| E010 | `??` next to unparenthesized arithmetic ([absent.chain-fallback]) | |
| E011 | A unary minus directly on a `**` base ([decide.precedence]) | |
| E012 | A bad interpolation format (`:.<n>`, `:,` and `:,.<n>` are the formats) | |
| E013 | A semicolon ([lines.statements]) | deletes it |
| E014 | `..` without `<` ([loop.no-bare-range]) | |
| E015 | A pattern the language has no form for: nested, guarded, tuple, range, bare name ([settle.patterns]) | |
| E016 | A `use` after another declaration ([settle.namespace]) | |
| E017 | A block comment | |
| E018 | `else` on a new line ([settle.lex-continuation]) | |
| E019 | `..<` outside a `for` ([settle.for]) | |
| E020 | A top-level `var` ([lines.constants]) | |
| E021 | Too big to check: the tree is more than 150 levels deep, counting each link of a chain ([decide.too-big]) | |

## Traps
