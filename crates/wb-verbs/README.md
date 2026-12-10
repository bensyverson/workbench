# wb-verbs: the one command table

One command set serves the book's `wb:` links, headless `wb run`, the live-page bridge and the in-page agent. This crate holds it: the verbs with their arguments and surfaces, a typed `Command`, and the two spellings of a command, a script line and a `wb:` URL. It parses and prints; it executes nothing (an argument value stays text, and resolving it against the workbench is the executor's). Depends on `wb-base` only; builds for `wasm32-unknown-unknown`. Design and rulings: [the wb run design](../../project/2026-12-08-wb-run-design.md) (sections 1 to 3, "Ben's rulings" and the paper dogfood's correction) and [the findings](../../project/2026-12-08-wb-run-paper-dogfood-findings.md).

```rust,ignore
let cmd = wb_verbs::parse_line("@1.5 control name=gain value=0.5", Surface::Headless)?.unwrap();
assert_eq!(cmd.to_url(), "wb:control?name=gain&value=0.5");
```

## The forms

A line is `[@<T>] <verb> <arg>=<value>...`: every argument named, in any order; a value with a space, `=`, `"` or `\` (or empty, or starting `#`) is double-quoted, with `\"`, `\\` and `\n` as the escapes; `#` begins a comment (a whole line or the end of one); a token beginning `wb:` is read as the URL form. `@<T>` is seconds (`1.5`) or `n/d`; it belongs to the line only. The URL is `wb:<verb>?<arg>=<value>&...`, values as `encodeURIComponent` writes them.

## API

| Item | Does |
|---|---|
| `VERBS`, `Verb`, `VerbSpec` | the table: name, summary, `required`, `groups` (`Need::ExactlyOne` or `AtMostOne`), `optional`, `surfaces`, and a `rule` for what counts cannot say |
| `Surface`, `Surfaces::allows` | `Link`, `Headless`, `Bridge`, `Agent` |
| `Command { at, verb, args }`, `Command::new(verb, &[(k, v)])` | a command that satisfies its verb's rules, or the refusal; `get`, `fence`, `has` |
| `parse_line(line, surface)` | `Ok(None)` for a blank line or comment |
| `parse_url(url, surface)`, `parse_url_with(url, surface, fence_args)` | the URL form; `#<id>` is a fence reference only for `fence_args` (the book's rule, given by the book) |
| `Command::to_line()`, `to_url()`, `Display` | the canonical forms; `parse(print(c)) == c` in both |
| `decode(s)` | `decodeURIComponent` |
| `VerbError { code, message, tip, refused_by }`, `CODES` | every refusal teaches: an unknown verb or argument names the nearest. `refused_by` names the verb whose argument rules refused it; `is_assertion_refusal()` is true for an `expect` (a script reports that as a failed assertion, not a line that does not parse) |
| `docs::{ARG_DOCS, VERB_NOTES, page}` | what each verb and argument means (units, windows, naming); `page()` is `wb help run-verbs`, generated from `VERBS` plus these. A test fails for a verb or an argument with no words, or words for what the table lacks |

## The verbs

The book's thirteen, arguments unchanged: `open name`, `set value` + `param`|`path`, `control name` + one of `value`, `press`, `index`+`hold`, or a `.record` Control's fields as bare `<field>=<value>` arguments (any name the verb does not name, `fields` in the table), `show pane`, `reveal file` + `name`|`find`, `book page [at]`, `edit file find with`, `action name`, `seek t`, `pause`, `resume`, `play log`, `ask q`. The run verbs: `wait for`; `press`, `hold [for]`, `release`, `drag` (an element, and for `drag` one of `to`, `by`, `path`; `steps`); `key code [for]`; `print [pane]`; `diagnostics`; `layouts [size]`; `audio`; `shot file [pane]`; `expect`; `names`; `record file`.

An element is one of `el=<view>/<key>/...`, `label=`, `grip=<key.path>` or `at=<x>,<y>` (which needs `view=`; `view=` also qualifies `label=`). `expect` takes one subject (`out`, `text`, `pane`, `path`, `state`, `audio`, `diag`) and at most one comparator (`value` with `within`; `above` and `below`, which together are a range; `has`; `lacks`; `changed=yes|no`); every subject but `audio` and `diag` needs one.

Surfaces: a link never sends `shot`, `expect` or `record`; the agent never sends `ask` (it is the one asked), `shot` or `record` (no files); headless and the bridge carry every verb (headless answers `ask` with a note).

## Codes

`U001` unknown verb; `U002` unknown argument; `U003` argument twice; `U004` not `name=value` (or not a `wb:` URL); `U005` required argument missing; `U006` none of a one-of group; `U007` more than one of it; `U008` the arguments do not fit (control's forms, an element's `view=`/`at=`, `expect`'s comparator); `U009` malformed percent-encoding; `U010` a malformed quoted value; `U011` a bad `@T`; `U012` the verb is not carried by this surface; `U013` a fence reference where there is no page.

## Invariants

- **One table.** Every surface reads `VERBS`; nothing else names a verb or an argument.
- **Round trip.** A command printed as a line parses back to itself, and as a URL too (the instant, which a URL cannot carry, aside); a test runs every verb in both forms.
- **Text stays text.** Nothing here reads a number or a name; only the shapes the grammar fixes (`@T`, `changed=yes|no`, which arguments go together) are checked. A record Control's fields keep this: the table admits any name they carry, and the executor judges the fields.
- **A line has no fences.** `value=#id` is refused with the reason; a fence is a book page's, and `wb-book` allows it on `value`, `find` and `with` of a link.
- **Arguments keep the order written**, and printing keeps it.

## Traps

- **A book link to `press` or `wait` is refused** though the table carries them → `wb_book::link::BOOK_VERBS` is the list its resolver checks; extend it with the resolver's arms, not here. (confirmed 2026-12-08)
- **A URL printed from a command with `at` loses the time** → only a line carries `@T`; keep the line for scripts. (confirmed 2026-12-08)
