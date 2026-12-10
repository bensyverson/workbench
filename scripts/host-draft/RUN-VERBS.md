# `wb run`'s host verbs: a draft

**A draft for a paper dogfood. Nothing here is built.** `wb run <file.bench>` opens a Program with no browser and runs commands from stdin, one a line: `[@<T>] <verb> <arg>=<value> …` (a value with a space is double-quoted). Headless, every host capability is simulated with fixed defaults ([HOST.md](HOST.md) `[host.headless]`); these verbs and flags vary them, so a script can test every outcome a Program can see. `wb run --help` has the rest of the grammar (`control`, `press`, `wait`, `expect`, `print`, `names`, …), which works as it does today.

Syntax shown as `<name>` is a placeholder: take names from your Program.

## Verbs

| Verb | Arguments | Does |
|---|---|---|
| `pick` | `input=<control>` `path=<file>` (several: `path=<file>,<file>`); `media=<type>` | plays the `.file` Control `<control>` as if the person picked the file(s): one `File` record each, `name` the file's name, `media` from `media=` or the extension, `blob` its bytes. Held to the Control's `accept`, `max` and `multiple`: a file they refuse is an error, and nothing is played |
| `drop` | an element (`el=<view>/<key>`, `label=…` or `view=<view> at=<x>,<y>`, as `press` takes); `path=<file>`; `media=<type>` | drops the file(s) on the element; it must carry `drop: drop(<control>)`, and the Control's rules hold as for `pick` |
| `now` | `at=<yyyy>-<mm>-<dd>T<hh>:<mm>:<ss><zone>` (`Z` or `±<hh>:<mm>`) | sets the wall clock: from this instant, `WallTime` is `at` plus the T that has passed since, in `at`'s zone. It changes no state by itself; the next step reads it |
| `respond` | `to=<port>` (an event output of `step`); `outcome=done\|refused\|failed`; with `done`, `file=<path>` where the outcome carries bytes; with `refused`, `why=notOffered\|declined\|tooLarge`; with `failed`, `why="<text>"` | sets how the host answers the **next** request on `<port>`. Answers queue up: two `respond` lines answer the next two requests. A request with no answer queued gets the default ([HOST.md](HOST.md) `[host.headless]`) |
| `deny` | `cap=<capability>` (`host.file.pick`, `host.date`, `host.store`, `host.file.save`, `host.image`, `host.text`) | from this line on, the place does not offer it: `pick` and `drop` are refused, requests get `.refused(why: .notOffered)`, `persist` keeps nothing, the wall clock stays at its default. `deny cap=host.text` before the first step refuses the run, as a place without a call does ([HOST.md](HOST.md) `[host.refuse-up-front]`) |

With `respond … outcome=done file=<path>`: for `Decode`, the file is a picture the kit decodes into the `Picture` (PNG); for `Encode`, the file's bytes are the result; for `Save`, `file=` is not taken (the file is written to `--out`, or listed).

## Flags

| Flag | Does |
|---|---|
| `--store <file>` | the kept `persist` values: read at the start (a JSON object, one key per field; a missing file is an empty store) and written back whenever the live end keeps a value. Run twice with the same file to reopen the Program the next day |
| `--out <dir>` | where `Save` writes its files. Without it, a save is listed and not written |
| `--now <iso>` | the wall clock at the start, as `now at=` |
| `--deny <capability>` | as `deny cap=` before the first line; repeatable |

## What a command prints

Beside today's rows (`text`, `out`, `view`, `diag`, …), the host adds four, each line starting with its kind so a script can grep it:

```
  input <port> <record as Bench text>                 a File played, an outcome arrived
  effect <port> <request as Bench text>               a request the step pushed, performed after the instant
  store <field> = <value as Bench text>                a persist field kept
  wall <yyyy>-<mm>-<dd>T<hh>:<mm>:<ss><zone>           the wall clock a step read, when it moved
```

A `Blob` prints as `blob <first 6 hex digits> (<size> bytes)`, and `Bytes` past 16 bytes as their count.

## `expect` subjects

`expect` (today's comparators: `value=`, `has=`, `lacks=`, `above=`, `below=`, `changed=`) takes three more subjects:

| Subject | Is |
|---|---|
| `store=<field>` | the value the store keeps for `<field>` |
| `effect=<port>` | the requests pushed on `<port>` since the last `expect` of it, as text, one a line; `value=<n>` compares their count |
| `saved=<name>` | the file a `Save` wrote, by its name; `has=` searches its text, `value=<n>` compares its size in bytes |

## A script's shape

```
# <program>.wbrun: <what the script shows>
now at=<date>T<time>Z
pick input=<control> path=<fixture file>
wait for=<seconds>
expect text=<part> has="<words the text hook should show>"
respond to=<port> outcome=failed why="<text>"
control name=<another control> value=<value>
expect text=<part> has="<words for the failure>"
expect store=<field> value=<json>
```

Run it with `wb run <program>.bench --store <file> --out <dir> < <program>.wbrun`; run it again with the same `--store` and a later `now` to see what a person finds the next day.
