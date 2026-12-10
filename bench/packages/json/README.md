# json: read and write JSON, in Bench

`use json { Json, parse, print }`. A `String` of JSON text in, a `Json` value out, and the way back — compact or indented. Bad text is a failure value naming the line and column, never a trap. Written entirely in Bench, so it reads the same text on every engine.

```
use json { Json, parse, print, field, asString, asNumber }

let doc = try parse("{\"name\": \"kit\", \"year\": 2026}")
let name = asString(field(doc, "name") ?? .string(s: "")) ?? ""
```

`json` is built into the checker, as `png` is (`crates/bench-check/src/builtin.rs`): `use json` needs no `packages/` folder, in `wb`, in the page and in an artifact. After editing a file here, `wb package hash bench/packages/json` refills the manifest; the checker holds the new text at its next build.

## API

| Name | Does |
|---|---|
| `parse(text: String) -> Json fails` | RFC 8259 text to a value; the failure names the 1-based line and column and what is wrong |
| `print(value: Json) -> String` | compact JSON, no spaces |
| `pretty(value: Json, indent: int) -> String` | the same value broken over lines, `indent` spaces a level |
| `Json`, `Field` | the value: a union of null, bool, number, string, array and object; an object is a list of `Field { key, value }` |
| `field(v, key)`, `at(v, i)` | a field or an item, each `none` when absent or the wrong kind |
| `asNumber(v)`, `asString(v)`, `asBool(v)`, `asList(v)` | the value as its kind, `none` when it is not that kind |

**Parsed:** every grammar rule of RFC 8259 — the four whitespace characters, the three literals, numbers with no leading zeros and no leading `+` read as the nearest `f64`, strings with every escape (`\" \\ \/ \b \f \n \r \t`, `\uXXXX`, surrogate pairs joined; a lone surrogate fails), arrays and objects at any nesting, and a failure on any text left after the value.

**Refused, with a failure value:** a leading zero (`01`), a bare `.5`, `1.`, `1e+`, `NaN` or `Infinity`, an unterminated string, a raw control character, an unknown escape, a lone surrogate, a trailing comma, an unquoted key, and trailing text. The message gives the position: `line 3, column 3: expected 'true'`. A column counts code points.

**Kept:** an object's keys keep their order, and a duplicate key keeps both fields — `field` and `asString(field(...))` take the first. **Numbers:** an `f64`, as the kit's JSON holds them ([LANGUAGE.md] `[num.wide]`); a 64-bit integer travels as a string of digits, and a number past the largest `f64` reads as `inf`, and JSON text cannot hold an infinity or NaN, so `print` and `pretty` write one as `null`, as JSON.stringify does (the text always parses; the round trip holds for finite numbers). Nesting is bounded by the run's call-depth budget, as everywhere.

## Files

`value.bench` (the `Json` union, `Field`, the typed reads), `parse.bench` (the recursive-descent parser over the text's code points), `print.bench` (compact and pretty printing, the string escapes). Only what `export` marks is the package's API; `pub` names are shared among these files.

## Tests

[`bench/tests/json/tests.bench`](../../tests/json/tests.bench) has the checks — every grammar rule, every escape, the refusals (a column counted in code points, checked with `café`), a malformed input's line and column, and a print-parse round trip; `crates/wb-cli/tests/it/json_package.rs` runs each on the tree walker, the IR, the LIR and wasm, and wants every list empty.

## Traps

- **A bare `{` or `}` in a Bench string literal is refused** (it would open an interpolation, E003) → write `\{` and `\}`; JSON text in a test is full of them. (confirmed 2026-12-09)
- **`String(chars: <cs>)` is refused with A011, though [LANGUAGE.md] writes the label** → give the character list bare: `String(<cs>)`; only `utf8:` and `units:` are real labels. (confirmed 2026-12-09)