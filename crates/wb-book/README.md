# wb-book: a workbench's book

A book is Markdown pages in `book/` beside the entry file (`quick-start.md`, and chapters), whose links act on the page: `[stop down](wb:set?param=fnumber&value=8)`. This crate reads the pages and checks every link against the built workbench. It has no rendering, no checker and no page: the page's renderer (`wb-core`'s `markdown`) and `wb check` both read the one tree here, so the check sees what the page will do. Design and rulings: [the book design](../../project/2026-12-08-book-design.md) and [the trial findings](../../project/2026-12-08-book-trial-findings.md). The reference an author reads is [bench/BOOK.md](../../bench/BOOK.md).

```rust,ignore
let book = wb_book::Book::new(&[("book/quick-start.md".into(), text)]);
let findings = wb_book::check_book(&book, &names, &probe);
```

## API

| Item | Does |
|---|---|
| `reader::parse(text)` | Markdown into `Block`s and `Inline`s: h1 to h6, paragraphs, lists, block quotes, tables, fences (with `id=`, `file=`, `name=`), links. No HTML, no images |
| `link::classify(target)` | `Target::Wb(Ok(WbLink))`, `Target::Wb(Err(why))`, `Target::Https`, or `Target::Text` (every other scheme and every relative target). The renderer asks this and nothing else |
| `link::BOOK_VERBS` | the thirteen verbs a link may name; the table, the URL parser and `Verb` are [`wb-verbs`](../wb-verbs/README.md)' (`link::Verb` re-exports it), and this crate adds the fence references (`link::FENCE_ARGS`) |
| `Book::new(files)` | pages in reading order (Quick Start, `contents`, then file name) and the `book/*.json` logs |
| `Page::command(target)` | the `wb_verbs::Command` a link of the page names, a fence reference (`with=#<id>`) made the fence's text: the page's click and `wb run --book` read a link by it |
| `Page` | `title`, `summary` (the paragraph right after the title), `headings` (anchors in document order; a repeated text gets `-1`, `-2` from `reader::Anchors`, which wb-core's renderer uses too, so the check and the page agree), `blocks`, `links()`, `fences()`, `words()` |
| `names::parse_number(text)` | a number as Bench writes it (decimal, hex `0x`/`0X`): no padding, no `_`, no trailing `.` |
| `names::Names` | the addressable names, as plain data, spelled as the page spells them |
| `names::Probe` | the questions that need the built workbench: a write's result, an edited file's check, a declaration's count |
| `check_book(book, names, probe)` | every finding of the book |
| `check_command(book, command, names, probe)` | the findings for one `wb_verbs::Command`, as a link of a page would get them: `wb run` asks it before it acts |
| `CODES` | the `M` family (M001 to M018; the adapter gives M017 and M018) |

## Invariants

- **Safe by construction.** Only `wb:` and `https:` are ever links (`link::classify`); a leading space or control character, `http:`, `javascript:`, `data:`, `//host` and a relative target are text.
- **A value is `decodeURIComponent`'d**; one written `#<id>` (raw) names a fence of the same page, whose body is the value.
- **Names are the page's names.** The adapter (in `wb-commands`) spells them: bare in a single Program, `<part>.<name>` in a workbench file. The resolver only tests membership.
- **No writes.** A `Probe` answers "would this work"; the resolver never changes a file.
- **`view` is reserved** as a fence word for the inline component fast-follow; it is shown as source for now and not checked.
