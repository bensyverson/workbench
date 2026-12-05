# bench-syntax: Bench's lexer and parser

UTF-8 source in; a typed syntax tree in an arena, and diagnostics, out. It replaced the JS parser that was in `kit/bench` (deleted 2026-12-04, [the ports findings](../../project/2026-12-04-bench-ports-findings.md)); that parser's answers are kept as frozen goldens (below) ([the migration plan](../../project/2026-12-04-rust-core-migration-plan.md)). The language is specified in [kit/bench/LANGUAGE.md](../../kit/bench/LANGUAGE.md). One dependency, `wb-base`; no I/O; builds for `wasm32-unknown-unknown`.

```rust
use bench_syntax::{parse, ast::*};

let src = "bench 1\nfn double(x: int) -> int {\n  return x * 2\n}\n";
let parsed = parse(src);
assert!(parsed.ok());
let Decl::Fn(f) = &parsed.file.decls[0] else { unreachable!() };
let body = &parsed.ast[f.body];                      // ids index the arena: ast[id]
let StmtKind::Return(Some(e)) = &parsed.ast[body.stmts[0]].kind else { unreachable!() };
assert!(matches!(parsed.ast[*e].kind, ExprKind::Binary { op: BinaryOp::Mul, .. }));
assert_eq!(&src[f.head.span.start..f.head.span.end], "fn double(x: int) -> int {\n  return x * 2\n}");
```

## API

| Item | Does |
|---|---|
| `parse(src: &str) -> Parsed` | lexes and parses one file; never panics; the tree is best effort when there are diagnostics |
| `Parsed { ast, file, diagnostics, tokens }` | `file` is the root `File { span, edition, uses, decls }`; `diagnostics` are `wb_base::Diagnostic`, sorted by start byte (ties keep discovery order); `ok()` is "no diagnostics"; `tokens` is every token with its byte span, `//` comments included, in source order (an editor's highlighter and a formatter read it, so neither lexes twice) |
| `lexer::{SourceToken, TokenKind, Comment, source_tokens}` | a token as `{ kind, start, end }` (`Ident`, `Keyword`, `Int`, `Float`, `Str`, `Char`, `Punct`, `Comment`, `DocComment`; no `Eof`); `Lexed.comments` lists the comments the parser never sees; a doc comment is `///` on a line of its own (`////` and a trailing `///` are plain comments) |
| `Ast` | the arena: one `Vec` per node kind (`types`, `exprs`, `patterns`, `stmts`, `blocks`), read with `ast[id]` |
| `TypeId`, `ExprId`, `PatternId`, `StmtId`, `BlockId` | typed ids, `Copy`; `index()` gives the position |
| `Expr { span, kind: ExprKind }`, `Type`, `Pattern`, `Stmt`, `Block` | nodes; the kinds mirrored the retired JS parser's `tree.d.ts` one for one (`Int`, `Binary`, `Call`, `Lambda`, `MatchExpr`, `Range`, ...); leaf records nobody points at (`Arg`, `Param`, `Field`, `MatchArm`, `Binder`, `UseName`) live inline in their parent |
| `Decl` (`Fn`, `Record`, `Enum`, `Union`, `Alias`, `Const`), `Head` | declarations; `Head` is the span, name, `pub` and `///` doc every one has |
| `BinaryOp`, `UnaryOp`, `AssignOp` | `as_str()` gives the source spelling; `BinaryOp::from_text`, `is_arithmetic`, `is_comparison` |
| `codes::CODES`, `codes::registry()`, `codes::UNEXPECTED` ... | the 21 codes as a `wb_base::Code` slice, a filled `Registry`, and a constant for each code |
| `lexer::lex(src, start, end)` | the lexer on its own: tokens (`kind`, `text`, byte span, `nl`, `doc`, `value`, string `parts`) and its diagnostics |

Spans are `wb_base::Span`, UTF-8 byte offsets. For UTF-16 offsets and `loc` (what the JS parser returns) build a `wb_base::OffsetMap` over the same source and map on the way out; the core never converts.

## The frozen goldens and the test-only JSON dump

The goldens under `tests/golden/` were written by the JS `parseBench` on 2026-12-04 and are **frozen**: the JS reference is gone and no script regenerates them (`scripts/parity` retired its `bench-parse` job). A change to the Rust parser's output now changes a golden on purpose, by hand, with a written reason in the commit; a golden test failing is a regression until shown otherwise.

`tests/common/dump.rs` writes a `Parsed` as the JS parser's `ParseResult` (`{ ok, tree, diagnostics }`, `range` in UTF-16 units and `loc` on every node, `Diagnostic::to_json` for the findings). It is test code, not API: `wb_base::canonical` of it equals `canonical(parseBench(src))` for the cases below.

| Test | Compares with the frozen JS `parseBench` goldens | Result (2026-12-04) |
|---|---|---|
| `tests/golden.rs` corpus | 61 `.bench` files under `scripts/bench-lang-trial/legs`, by sha256 of the canonical dump | 61/61 |
| `tests/golden.rs` test strings | 361 strings the JS parser's tests parsed, full canonical dump | 361/361 |
| `tests/golden.rs` mutants | 4,000 seeded mutants (seed 12345), by sha256; 127 left out (see Invariants) | 3,873/3,873 |
| `tests/fuzz.rs` | the same 4,000 mutants, plus 1,500 token soups and 2,000 character and byte soups: no panic | pass, 0.1 s |
| `tests/prerelease.rs` (`--ignored`) | 60,000 more mutants and 40 truncations of every pool source: no panic | pass, 1 s |

On a mismatch the test writes the Rust dump, indented, under `target/bench-syntax-parity/`; the corpus golden holds only hashes, the test-strings golden holds the full dump text to diff against.

## Invariants

- **No tree is more than 150 levels deep, so every later pass may recurse over it** ([decide.too-big]). The cap bounds the tree, not just the parser's recursion: depth is the edge count from `File` to the deepest node (`1 + 1 + ... ` of 149 terms is 150; 150 terms is E021 with the tip "Break this into smaller pieces with `let`."). Nesting counts through `nested` (types, prefix operators, blocks, match arms, arguments, interpolations, parameters, fields and union cases, each a tree level), and every link of a loop-built chain counts through `link` (each binary operator, each postfix `.name`, call or index, each `??`, each `?` after a type, each `else if`); `Parser.depth` is the level of the innermost frame and `Parser.peak` the deepest level seen, which is how a chain learns the height of its operands. `nested` stops `TAIL` (3) levels short of the cap for the nodes no frame hosts (a literal pattern's string and text, a tuple pattern's bindings). `tests/depth.rs` walks the dump of the corpus, the test strings, the mutants, 26 shapes of nesting around the cap, templates that grow a chain inside other constructs and 600 seeded random trees, and asserts depth <= 150.
- **The parser never panics and never overflows a 1 MiB stack.** The same cap bounds recursion; strings nested inside interpolations stop at 200 (the scan gives up as an unterminated string). `tests/ast.rs` feeds 19 shapes of nesting (and the review probes add `else if` chains and mixed shapes), 5,000 deep, to a 1 MiB thread (the deepest needs more than 256 KiB and less than 1 MiB).
- **A string or char never spans lines** ([settle.lex-misc]): a backslash before a newline is a bad escape (E003, message `\ is not an escape.`) that leaves the newline for the lexer, so the next line's tokens and diagnostics survive.
- **Offsets are UTF-8 bytes; every diagnostic range lies on character boundaries inside the source,** so `OffsetMap::range16` always answers. A range the JS lexer would end past the source is clamped to the source.
- **A node's end is the end of the last token consumed** (`last_end`), as in JS; a `>>` closing nested type arguments is split in place, so the first type ends one byte into the token.
- **Recovery matches JS:** a statement whose ending is refused stays in the tree; a failed statement or declaration is skipped to the next line at its brace depth (`skip_line`, `recover`), and the nodes it abandoned stay in the arena, unreachable from `file`.
- **Findings are sorted by start byte with a stable sort**; the lexer's come first at one offset, then the parser's, as in `parseBench`.
- **The JSON dump's `Float`/`Int` `value` follows JS `Number(text)`:** `0x`, `0b` and `0o` forms and NaN for a malformed suffix (`1_000` is NaN with E004). Hex literals past 2^128 sum in f64 (JS rounds correctly); nothing tests that.
- **No `HashMap`, no unsafe, no dependency beyond `wb-base`.**

## Codes

E001 to E021, the same codes and messages as the retired `kit/bench/codes.js` (the meanings are in [kit/bench's README](../../kit/bench/README.md#codes)); `codes::CODES` holds one-line titles. All are errors. A test per code (`tests/ast.rs`, `each_code_is_reported_by_a_source_that_earns_it`) keeps each reachable.

## Deviations from the JS parser

The goldens leave these out, and tests state the Rust behavior:

- **A character the source cannot spell in ASCII is one diagnostic.** JS reports an astral character (an emoji) outside a string as two E003 diagnostics, `"\ud83d"` and `"\ude00"`, each one UTF-16 unit wide; Rust gives one E003 naming the character, `Unexpected character "😀".`, four bytes wide. The same split shows in the "is not an escape" message after a backslash.
- **A range never passes the end of the source.** JS's lexer can end a range one past the end (a source ending in a backslash inside a string); Rust clamps.
- **Strings nested in interpolations are depth-capped at 200 in both parsers** (the same constant; past it the scan gives up as an unterminated string, E002). Before 2026-12-04 JS had no cap and `parseBench` threw `RangeError` on `"{` repeated 100,000 times.
- **Not covered:** a lone UTF-16 surrogate in source (a Rust `&str` cannot hold one; the boundary turns it into a diagnostic), and JS's `RangeError` fallback.

## Traps

- **A mutant golden is `null`** → the JS reference marked a result with a lone surrogate or an astral-split range as `null` and the test skips it; the JS side is gone, so leave those entries alone. (confirmed 2026-12-04)
- **`cargo test` takes 12 s instead of 1 s** → the parity tests need the crates optimized; the root `Cargo.toml` sets `opt-level = 3` for `bench-syntax` and `wb-base` under `[profile.dev.package]`. Keep it. (confirmed 2026-12-04)
- **A golden test overflows its stack in a debug build** → dumping a 150-deep tree recurses deeper than a test thread's 2 MiB; wrap the test in `common::big_stack`. (confirmed 2026-12-04)
- **`tests/golden.rs` says a corpus file changed since the golden was written** → someone edited a `.bench` file under `scripts/bench-lang-trial/legs`; restore it from git. Nothing regenerates the golden. (confirmed 2026-12-04)
