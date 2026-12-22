# The host: files, photos, today, memory, saving

The `host` package is built in. `use host`, `csv`, `json`, `png`, `date` and `wav` need no folder; a Program declares nothing.

    First:  the block for your need, below
    Learn:  `wb help run-verbs`
    Help:   `wb help <code>`; rules `[host.<name>]` in reference/HOST.md

    a person's own file       a `.file` Control into a `[File max <n>]` input of `step`
    a person's photo          `Decode` and `Encode`, below
    a file the package ships  `file <c>: String` or `: Bytes` (data-files.md)
    today, the time           a `WallTime` parameter of `step`
    kept between visits       `persist` on a state field; `keep`: through edits
    save a file               a `Save` output of `step`, or a view `action`
    call an origin            a `Fetch` output of `step`; simulated only, below
    ask a model               an `Ask` output, below

## A person's file, and saving one

```bench
bench 1
use host { File, Save, Saved, asText }
use csv { parse, write }
use view { Node, View, el, text, send, pick, drop }

pub builder Sheet {}

record Export {}

record State { rows: [[String]] = [], said: String = "" }

pub language Sheet {
  fn clock(p: Sheet) -> Clock {
    return .demand
  }

  fn init(p: Sheet) -> State {
    return State()
  }

  fn step(st: inout State, p: Sheet, source: [File last 1], export: [Export max 1], asks: inout [Save max 1], answers: [Saved max 4]) {
    for f in source {
      let content = f.blob.asText()
      if content == none {
        st.said = "{f.name} is not UTF-8 text"
        continue
      }
      match parse(content) {
        .failed(e) => { st.said = e }
        .ok(rows) => { st.rows = rows }
      }
    }
    for e in export {
      asks.push(Save(name: "rows.csv", media: "text/csv", bytes: write(st.rows).utf8))
    }
    for a in answers {
      st.said = match a {
        .done(request) => "saved {request.name}"
        .refused(request, why) => "not saved: {why}"
        .failed(request, why) => "not saved: {why}"
      }
    }
  }
}

pub ui Sheet {
  /// Open a CSV
  control source = .file(accept: [".csv"])
  /// Export
  control export = .record()

  fn rows(st: State, p: Sheet, v: View) -> Node {
    return el(.div, .(drop: drop(source)), [
      el(.button, .(on: pick(source)), [text("Open")]),
      el(.button, .(on: send(export, Export())), [text("Save")]),
      text("{st.rows.count} rows {st.said}"),
    ])
  }
}
```

- `.file(accept: [<".ext" or "type/*">], multiple: <bool>)`: no `max:`, so check `f.blob.size` (bytes). A picker opens only on a click (`pick`), not from `step`.
- A `Blob` reads as `asText()` (a `String?`), `asBytes()` or `window(<from: i64>, <count>)`, each imported from `host`. It may sit in the state; no code makes one.
- `Save` leaves from `step`, and its outcome arrives later on a `Saved` input, which the Program must take; a person may say no, so handle `.refused`.
- There is no `catch` and no `if let`: `match` a call that fails (`.ok`, `.failed`).

## A photo: PNG and JPEG

Like `Save`, with `Decoded` and `Encoded` inputs. A pixel loop in `step` fits 2.5 megapixels, 10 with the channels written out (no inner `for`): set `fit`.

- `Decode(blob: f.blob, fit: <longest side>)`: `.done(request, picture)`, a `Picture {width, height, rgba}`
- `Encode(picture: <p>, format: .jpeg, quality: 90)` or `.png`: `.done(request, bytes)`

**Full size, in slices.** Show a `fit` copy; to save, `Decode fit: 0` and loop across steps:

```bench-shape
// Decoded.done: st.src = picture.rgba; st.out = st.src; st.at = 0; st.phase = .work
// each step in .work: for i in st.at ..< min(st.at + <slice>, <pixels>) { <pixel i: src to out> }; st.at += <slice>
// at the end: asks.push(Encode(picture: Picture(width: <w>, height: <h>, rgba: st.out), format: .png))
```

- Empty `Bytes` is `Bytes(count: 0)`. `st.out = st.src` copies free; `Bytes(count: <n>)` costs `<n>` / 16 cells (a second full buffer fits to about 40 megapixels). Size a slice to the frame (`wb help limits`). `wb run` plays the tree interpreter unless `--engine c` (batch.md), slower than the page.

## Today, and memory

```bench
bench 1
use host { WallTime, localDay }
use date { fromDay, iso }

pub builder Log {}

record Mark {}

record State {
  persist days: [i64 max 366] = [],
  today: String = "",
}

pub language Log {
  fn clock(p: Log) -> Clock {
    return .tick(seconds: 1)
  }

  fn init(p: Log) -> State {
    return State()
  }

  fn step(st: inout State, p: Log, mark: [Mark max 4], now: WallTime) {
    let day = localDay(now)
    for m in mark {
      if !st.days.contains(day) {
        if st.days.count == 366 {
          st.days.removeFirst()
        }
        st.days.push(day)
      }
    }
    match fromDay(day) {
      .ok(d) => { st.today = iso(d) }
      .failed(e) => { st.today = e }
    }
  }

  fn text(st: State, p: Log) -> String {
    return "{st.today}: {st.days.count} marked"
  }
}
```

- Only `step` sees `WallTime`; a view reads the state. A `.demand` clock steps only on input, so "today" stays empty until a click: tick, as above.
- Kept values arrive **after** `init`: derive from them in `step` or a view, never in `init`.
- `persist`: plain data (no `Blob`, `File`), every list and map with a `max` (a `push` past a list's traps), 64 KiB of JSON in all. Renaming the Program's `let` starts empty.

The `csv`, `json`, `png` and `date` packages: `guide/topics/data-files.md`.

## Call an origin

Simulated: nothing reaches the network, and a page refuses every fetch.

```bench-shape
// use host { Endpoint, Auth, Secret, Fetch, Fetched, Started, get, asText }
// top level only (A070), never in step or what it calls:
let <api>: Endpoint = Endpoint(origin: "https://<origin>", auth: .bearer(key: Secret(name: "<name>")))  // a name, never a key
// step(..., <s>: [Started max 1], <asks>: inout [Fetch max <n>], <got>: [Fetched max <m>])   // Started: once, with no click
<asks>.push(<api>.get("<path>", "<tag>"))          // or Fetch(to:, method:, path:, query:, headers:, body:, tag:)
// .done(request, response): response.status (a 404 is .done), response.body.asText()
```

Answer it with `respond to=<asks> outcome=done status=<n> body=<file>`, or `--responses <file>` (rows: `wb run --help`).

## Ask a model

```bench-shape
// use host { Model, Tier, Ask, Answered, Message }
let <ai>: Model = Model(tier: .<fast|balanced|best>)  // top level (A070); search: true
// step(..., <asks>: inout [Ask max <n>], <got>: [Answered max <m>])
<asks>.push(Ask(to: <ai>, system: "<how>", messages: <turns>, format: .<text or json>, tag: "<which>"))
// .done(request, answer): .text, .truncated
```

- `<turns>`: `.(from: .user or .assistant, text: <t>)`, last `.user`. A 33rd `push` traps: `if <turns>.count == 32 { <turns>.removeFirst() }` first.
- `.json`: `answer.text` is the reply's JSON value. Simulated: `respond … text="<answer>"`.

## Test it headless

`wb run <program>.bench --store <file> --out <dir> --now <iso> < <script>.txt`; run twice with one store to come back later; `--deny host.file.save` refuses saves. The script lines the host's tasks need (`wb help run-verbs` for the rest):

```bench-shape
pick input=<control> path=<file>                // or: drop el=<element> path=<file>
now at=<date>T<time>Z
wait for=<seconds>                              // a tick first steps after one period
respond to=<port> outcome=refused why=declined  // answers the next request
expect saved=<name> has="<text>"
expect store=<field> has="<text>"               // an i64 is kept as a string of digits
```
