# The host: files, photos, today, memory, saving

The `host` package is built in. `use host`, `csv`, `json`, `png` and `date` need no folder; a Program declares nothing.

    First:  the block for your need, below
    Learn:  `wb help run-verbs`
    Help:   `wb help <code>`; rules `[host.<name>]` in reference/HOST.md

    a person's own file       a `.file` Control into a `[File max <n>]` input of `step`
    a person's photo          `Decode` and `Encode`, below
    a file the package ships  `file <c>: String` or `: Bytes` (data-files.md)
    today, the time           a `WallTime` parameter of `step`
    kept between visits       `persist` on a state field; `keep`: through edits
    save a file               a `Save` output of `step`, or a view `action`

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

Like `Save`, with `Decoded` and `Encoded` inputs. A pixel loop in `step` fits about 2 megapixels: set `fit`.

- `Decode(blob: f.blob, fit: <longest side>)`: `.done(request, picture)`, a `Picture {width, height, rgba}`
- `Encode(picture: <p>, format: .jpeg, quality: 90)` or `.png`: `.done(request, bytes)`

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

## The packages

    csv   parse(text) -> [[String]] fails; parseTable(text) -> Table{header, rows} fails; write(rows);
          past about 2 MB keep a Reader in state, one next a step (up to about 5 MB):
          begin(text), next(&r, <rows>) fails, isDone(r), progress(r)
    json  parse(text) -> Json fails; field(v, key), at(v, i), asString, asNumber, asBool, asList (all optional);
          print(v), pretty(v, indent). Build: Json.null, .bool(b:), .number(n:), .string(s:), .array(items:),
          .object(fields: [Field(key:, value:)])
    png   decode(bytes) -> Image{width, height, rgba} fails; encode(Image) -> Bytes fails; show pixels
          with `image(w, h, rgba)` from `view`.
    date  fromDay(day) -> Date{year, month, day} fails; toDay(date) fails; weekday(day) (1 is Monday);
          iso(date), parseIso(text) fails; addMonths, monthName, weekdayName fail. A day is an `i64`: add with `+`.

`csv` and `json` both export `parse`: rename one with `as`. A `step` call has 10,000,000 steps and cells: `png` runs out near a megapixel (`begin`, `advance`, `isDone`, `image` slice it).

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
