# bench-syntax: Bench's lexer and parser

UTF-8 source in; a typed syntax tree in an arena, and diagnostics, out. It replaced the JS parser that was in `bench` (deleted 2026-12-04, [the ports findings](../../project/2026-12-04-bench-ports-findings.md)); that parser's answers are kept as frozen goldens (below) ([the migration plan](../../project/2026-12-04-rust-core-migration-plan.md)). The language is specified in [bench/LANGUAGE.md](../../bench/LANGUAGE.md). One dependency, `wb-base`; no I/O; builds for `wasm32-unknown-unknown`.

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
| `Expr { span, kind: ExprKind }`, `Type`, `Pattern`, `Stmt`, `Block` | nodes; the kinds mirrored the retired JS parser module's `tree.d.ts` one for one (`Int`, `Binary`, `Call`, `Lambda`, `MatchExpr`, `Range`, ...); leaf records nobody points at (`Arg`, `Param`, `Field`, `MatchArm`, `Binder`, `UseName`) live inline in their parent |
| `Decl` (`Fn`, `Record`, `Enum`, `Union`, `Alias`, `Const`, and stage 2: `Name`, `Builder`, `File`, `Language`, stage 4: `Frame`), `Head` | declarations; `Head` is the span, name, `pub`, `export` (which implies `pub`) and `///` doc every one has. Stage 2 types: `TypeKind::Ranged` (`f64 in lo...hi`), `New` (`new Name`), `Generic` (`Name<T>`, `Param<f64>`), list and map limits `min`, `max`, `last`; `ExprKind::Bounds` (`lo...hi`, only as `param`'s `in:` value); `Field.out` (a state field marked `out`) and `out <port> = <a>.<b>`, whose type is `TypeKind::Path` (`[port.out-path]`); `Param.doc`, `Field.doc`, `EnumMember.doc` and `UnionCase.doc` (the `///` above a parameter, field, enum member or union case, `[port.doc]`); a `///` across a blank line or written after a token on its line is not one, for any of them; a union case's one field may have no name (`name` is empty). Stage 4 frames (MODULES.md `[frame.*]`): `Decl::Frame { head, kind: FrameDecl }` (`frame <F>: <dims>` is `Space`, `frame <F>: unit [in <G>(scale: <n>)]` is `Unit`; `frame` is a word only at the start of a declaration, as `name` is) and `TypeKind::Tagged { base, frame, qualifier, frame_span, per_second }` for `<T> @ <F>` and `<T> @ <F>/s` (the lexer has `@`); `point1` to `point3` parse as ordinary names, and it is the checker that allows them only with a tag. `TypeId::from_index` and the other ids' let a reader walk every node |
| `BinaryOp`, `UnaryOp`, `AssignOp` | `as_str()` gives the source spelling; `BinaryOp::from_text`, `is_arithmetic`, `is_comparison` |
| `codes::CODES`, `codes::registry()`, `codes::UNEXPECTED` ... | the 21 codes as a `wb_base::Code` slice, a filled `Registry`, and a constant for each code |
| `format::format(src) -> Result<String, Vec<Diagnostic>>` | the formatter: one canonical layout, comments kept ([Format](#format)); a source that does not parse comes back as its diagnostics, nothing guessed; no I/O, so the page can call it too |
| `lexer::lex(src, start, end)` | the lexer on its own: tokens (`kind`, `text`, byte span, `nl`, `doc`, `value`, string `parts`) and its diagnostics |

Spans are `wb_base::Span`, UTF-8 byte offsets. For UTF-16 offsets and `loc` (what the JS parser returns) build a `wb_base::OffsetMap` over the same source and map on the way out; the core never converts.

## The frozen goldens and the test-only JSON dump

The goldens under `tests/golden/` were written by the JS `parseBench` on 2026-12-04 and are **frozen**: the JS reference is gone and no script regenerates them (`scripts/parity` retired its `bench-parse` job). A change to the Rust parser's output now changes a golden on purpose, by hand, with a written reason in the commit; a golden test failing is a regression until shown otherwise.

`tests/common/dump.rs` writes a `Parsed` as the JS parser's `ParseResult` (`{ ok, tree, diagnostics }`, `range` in UTF-16 units and `loc` on every node, `Diagnostic::to_json` for the findings). It is test code, not API: `wb_base::canonical` of it equals `canonical(parseBench(src))` for the cases below.

| Test | Compares with the frozen JS `parseBench` goldens | Result (2026-12-04) |
|---|---|---|
| `tests/it/golden.rs` corpus | 61 `.bench` files under `scripts/bench-lang-trial/legs`, by sha256 of the canonical dump | 61/61 |
| `tests/it/golden.rs` test strings | 361 strings the JS parser's tests parsed, full canonical dump | 361/361 |
| `tests/it/golden.rs` mutants | 4,000 seeded mutants (seed 12345), by sha256; 127 left out (see Invariants) | 3,873/3,873 |
| `tests/it/fuzz.rs` | the same 4,000 mutants, plus 1,500 token soups and 2,000 character and byte soups: no panic | pass, 0.1 s |
| `tests/it/prerelease.rs` (`--ignored`) | 60,000 more mutants and 40 truncations of every pool source: no panic | pass, 1 s |

On a mismatch the test writes the Rust dump, indented, under `target/bench-syntax-parity/`; the corpus golden holds only hashes, the test-strings golden holds the full dump text to diff against.

## Invariants

- **No tree is more than 150 levels deep, so every later pass may recurse over it** ([decide.too-big]). The cap bounds the tree, not just the parser's recursion: depth is the edge count from `File` to the deepest node (`1 + 1 + ... ` of 149 terms is 150; 150 terms is E021 with the tip "Break this into smaller pieces with `let`."). Nesting counts through `nested` (types, prefix operators, blocks, match arms, arguments, interpolations, parameters, fields and union cases, each a tree level), and every link of a loop-built chain counts through `link` (each binary operator, each postfix `.name`, call or index, each `??`, each `?` after a type, each `else if`); `Parser.depth` is the level of the innermost frame and `Parser.peak` the deepest level seen, which is how a chain learns the height of its operands. `nested` stops `TAIL` (3) levels short of the cap for the nodes no frame hosts (a literal pattern's string and text, a tuple pattern's bindings). `tests/it/depth.rs` walks the dump of the corpus, the test strings, the mutants, 26 shapes of nesting around the cap, templates that grow a chain inside other constructs and 600 seeded random trees, and asserts depth <= 150.
- **The parser never panics and never overflows a 1 MiB stack.** The same cap bounds recursion; strings nested inside interpolations stop at 200 (the scan gives up as an unterminated string). `tests/it/ast.rs` feeds 19 shapes of nesting (and the review probes add `else if` chains and mixed shapes), 5,000 deep, to a 1 MiB thread (the deepest needs more than 256 KiB and less than 1 MiB).
- **A string or char never spans lines** ([settle.lex-misc]): a backslash before a newline is a bad escape (E003, message `\ is not an escape.`) that leaves the newline for the lexer, so the next line's tokens and diagnostics survive.
- **Offsets are UTF-8 bytes; every diagnostic range lies on character boundaries inside the source,** so `OffsetMap::range16` always answers. A range the JS lexer would end past the source is clamped to the source.
- **A node's end is the end of the last token consumed** (`last_end`), as in JS; a `>>` closing nested type arguments is split in place, so the first type ends one byte into the token. A postfix node's span starts at its head, not at its `.` or `[`.
- **Recovery matches JS:** a statement whose ending is refused stays in the tree; a failed statement or declaration is skipped to the next line at its brace depth (`skip_line`, `recover`), and the nodes it abandoned stay in the arena, unreachable from `file`.
- **Findings are sorted by start byte with a stable sort**; the lexer's come first at one offset, then the parser's, as in `parseBench`.
- **The JSON dump's `Float`/`Int` `value` follows JS `Number(text)`:** `0x`, `0b` and `0o` forms and NaN for a malformed suffix (`1_000` is NaN with E004). Hex literals past 2^128 sum in f64 (JS rounds correctly); nothing tests that.
- **No `HashMap`, no unsafe, no dependency beyond `wb-base`.**

## Format

`format::format` prints the tree in one layout, so the layout depends on the tree and not on how the source was wrapped. It reads the source for only four things: a literal's text, a comment's text, whether a blank line separated two neighbors, and the token stream, for a chain step's `.` (a postfix node's span starts at its head, so the tree alone does not say where a step begins). It never reorders anything. Each choice below is the majority of the 41 `.bench` files under `scripts/`, `crates/` and `spike/` that are not module-syntax trials (counted 2026-12-04 with `grep` and `awk` over their concatenation; where a rule says "majority", the count is in parentheses), or a rule the language forces.

- **Indent 2 spaces, width 120.** 763 of 11,373 corpus lines pass 100; the one-line records go up to 116, so 100 would break most of them. Strings never break, so a line with a long string may pass 120.
- **A block with one simple statement prints on one line when the line fits; any other block breaks, an empty one is `{}`.** Simple is `return`, `break`, `continue`, `fail(..)`, an assignment (compound too) or a call statement, with no comment anywhere inside the braces and none waiting in a loop's header before them (that one moves into the broken body): `if c { return v }`, `.a(v) => { return v }`, `for x in xs { f(x) }`. The line counts from its indent to the closing brace and whatever follows on it (` else {`). An `if`/`else` chain is laid out as one: every branch is a one-liner and the whole chain fits on one line (`if a { x } else { y }`), or every branch breaks; a comment anywhere in the chain breaks it. A statement with lines of its own (a block lambda, a `match`) keeps its block broken. Applies to `if`/`else`, `for`, `while`, match-arm and lambda blocks; **function bodies always break**. A one-line block lambda that is too long breaks and hugs its call as below. One-statement `if`/`for`/`while` blocks were multi-line 332 times and one-line 138 in the corpus; the one-line form is Ben's call (2026-12-04), as agents wrote it.
- **`else` stays on the `}` line** (the language requires it); an `else if` chain is printed as a chain.
- **Spaces around every binary operator, `=`, `=>`, `->` and `..<`; none after a prefix operator** (`- -x` keeps a space so the two minuses stay two). `a: T` has a space after the colon and none before.
- **A list is one line when it fits, else one item per line with a trailing comma.** This covers call arguments, list, map and tuple literals, parameters, record fields, enum members, union cases and their fields, and `use` names (the corpus uses both forms: 189 one-line records, enums and unions to 58 multi-line). Braces take a space inside (`{ a, b }`), parentheses and brackets none. A one-item tuple keeps its comma, always: `(x,)`.
- **A call chain breaks one step per line when it does not fit.** A chain is a head and the `.step(args)` (or `?.step(args)`) calls stacked on it, every step's callee a `.name` access on a value that is no bare name or member access — so a case constructor (`.circle(3)`) or a `match` can be the head a step stacks on, while `a.b()` is the head of `a.b().c()`, not a step of it. It is one line when it fits the width; otherwise the head keeps the first line and every step gets a line of its own, one indent deeper. The grammar lets a line start with `.` or `?.` to continue a statement, so the broken form re-parses to the same tree. A chain also breaks when its head or a step has lines of its own (a `match` head, a block-lambda step): the printer's fits stops at the first hard line, so a flat tail after one would run past the width unmeasured. A comment between two steps keeps its place between them and forces the break; a comment written at the end of the head's or a step's line trails that line and stays there, which also breaks the chain (a `//` runs to the line's end). A chain in an `if`, `while` or `for` header hangs one indent deeper than the body, so its steps do not stand at the body's indent. A step's long argument list breaks inside its parentheses like any other. Field and index chains (`a.b.c`, `a[0][1]`) are not call chains and stay on their line.
- **A lone argument that is itself a call or a literal hugs the parentheses:** `out.push(Problem(` then its arguments on lines of their own, then `))`. A block lambda hugs likewise: the first line is what has to fit.
- **`if c { a } else { b }` as an expression is one line when it fits**, else each branch on lines of its own; a `match` is always one arm per line (the language ends an arm at a newline).
- **Binary expressions are never broken.** A statement ends at a newline, so a break must follow an operator, and no corpus file does it often enough to earn a rule; a long `a + b + ...` stays on its line.
- **Blank lines:** one is kept where the source had one (more collapse to one), none at the edges of a block. At the top level exactly one blank line follows `bench 1` and the last `use`, and sets a `fn` apart from what comes before it and after it (with the comments written directly above it); one-line declarations (`let`, `enum`, short `record`) stay together unless the source separated them.
- **Comments are kept verbatim** (a comment loses only its trailing whitespace, and the lexer stores a doc's text without it, so the doc is the same tree; a plain `///` written on the line of an opening bracket stays on that line, because on a line of its own it would become the first item's doc), in source order. A comment on the line after an item trails it; one on lines of its own stays above the next item; one before a closing bracket stays inside it. A comment between list items forces the broken layout. **A comment in the middle of an expression moves** to its own lines after the statement; one after a block's `{` moves to the line below. Comments are the only thing that may move, and only from a spot no slot of the layout covers. A `///` that follows a token on its line is a plain comment to the lexer; wherever the formatter prints one on a line of its own it puts a blank line after it (the lexer drops a doc at a blank line), and two line comments for one line end print on two lines.
- **Shortened without changing the tree:** a match binder `a: a` is `a`; an empty union case `c()` is `c`; a path or name is printed as parsed.

`format` checks its own output before returning it: the printout is parsed again and its tree (spans stripped, `format::same_tree`) must equal the input's, else the source is refused with `I001` (an internal code, not a parser one; a formatter bug cannot change what a program means). Line endings: a CR or CRLF in the source is read as a line end and printed as LF.

The invariants, each a test in `tests/it/format.rs`: idempotent; the tree with spans stripped is unchanged; every comment kept, in order; no trailing whitespace; one final newline. They are checked on the 11 parseable corpus files, the test strings that parse, the ports' `.bench` files, the 4,000 golden mutants and 20,000 more (seed 9001) that parse, and on the corpus with comments added at random line ends and as lines of their own, 10 rounds (also on the corpus already formatted, so the one-line blocks take the comments), so a comment lands in the middle of calls, lists and `else` chains.

## Codes

E001 to E021, the same codes and messages as the retired `bench/codes.js` (the meanings are in [bench's README](../../bench/README.md#codes)); `codes::CODES` holds one-line titles. All are errors. A test per code (`tests/it/ast.rs`, `each_code_is_reported_by_a_source_that_earns_it`) keeps each reachable.

## Deviations from the JS parser

- **`use` has two spellings** (`[lines.imports]`, `tests/it/use_forms.rs`): a package is named bare (`Use::bare`), a file by its quoted `.bench` path (`Use::is_file`). A quoted non-`.bench` string still parses (`bare` false, `path_span` its token) so the checker can refuse it with a fix (A090); `use geo.bench` unquoted is E001 saying to quote the path. The formatter keeps each spelling as written.
- **Stage 2 syntax parses** (MODULES.md `[settle.mod-words]`): the JS parser refused `name`, `builder`, `language`, `file`, `export`, ranges and `...` with E006; now E006 is only `...` outside a range bound. The golden tests (`tests/it/golden.rs`) skip a source written in stage 2 (`common::stage2`), which has no golden, and two mutant hashes were changed by hand because a union case's field may now have no name. Stage 2 is tested in `tests/it/modules.rs`, formatter round trips included. A list type may carry `, <case> max <m>` entries after its limits (`TypeKind::List::cases`, `[port.case-max]`; any list parses, the checker says where one may stand); the JS parser never had stage 2, so there is nothing to keep in parity. **`gpu (<P>) -> <R>`** (`TypeKind::Func::gpu`, `tests/it/gpu_word.rs`): `gpu` is a word only when `(` follows it on the same line, wherever a type is written (a builder field, a union case field, a parameter, inside `[...]` or `?`); what follows must be a function type, else E001. The formatter keeps it, and the test dump (`tests/common/dump.rs`) adds a `gpu` property to a `FuncType` only when it is set, so no golden changed.

The goldens leave these out, and tests state the Rust behavior:

- **A character the source cannot spell in ASCII is one diagnostic.** JS reports an astral character (an emoji) outside a string as two E003 diagnostics, `"\ud83d"` and `"\ude00"`, each one UTF-16 unit wide; Rust gives one E003 naming the character, `Unexpected character "😀".`, four bytes wide. The same split shows in the "is not an escape" message after a backslash.
- **A range never passes the end of the source.** JS's lexer can end a range one past the end (a source ending in a backslash inside a string); Rust clamps.
- **Strings nested in interpolations are depth-capped at 200 in both parsers** (the same constant; past it the scan gives up as an unterminated string, E002). Before 2026-12-04 JS had no cap and `parseBench` threw `RangeError` on `"{` repeated 100,000 times.
- **Not covered:** a lone UTF-16 surrogate in source (a Rust `&str` cannot hold one; the boundary turns it into a diagnostic), and JS's `RangeError` fallback.

## Tests

Integration tests are one binary, `tests/it/main.rs` (`cargo test -p bench-syntax --test it [<file name>]`; the file name filters by module). **To add a test file:** put it in `tests/it/`, add `mod <name>;` to `tests/it/main.rs`, and reach a helper folder (`tests/common/`, declared there with `#[path = "../common/mod.rs"]`) as `use crate::common;`, never `mod common;`. A file left loose in `tests/` still builds, as its own binary, but costs a link and runs serially: keep one there only if it needs its own process (a `#[global_allocator]` or process-wide state) and say why in its header. A test over about 2 s goes behind `#[ignore = "prerelease"]`.

## Traps

- **A golden test fails on a source that uses a module word** → `common::stage2` decides which sources the JS goldens cannot cover; widen it (a skipped source loses one parity check), never edit the golden. (confirmed 2026-12-04)
- **A mutant golden is `null`** → the JS reference marked a result with a lone surrogate or an astral-split range as `null` and the test skips it; the JS side is gone, so leave those entries alone. (confirmed 2026-12-04)
- **`cargo test` takes 12 s instead of 1 s** → the parity tests need the crates optimized; the root `Cargo.toml` sets `opt-level = 3` for `bench-syntax` and `wb-base` under `[profile.dev.package]`. Keep it. (confirmed 2026-12-04)
- **A golden test overflows its stack in a debug build** → dumping a 150-deep tree recurses deeper than a test thread's 2 MiB; wrap the test in `common::big_stack`. (confirmed 2026-12-04)
- **`tests/it/golden.rs` says a corpus file changed since the golden was written** → someone edited a `.bench` file under `scripts/bench-lang-trial/legs`; restore it from git. Nothing regenerates the golden. (confirmed 2026-12-04)
