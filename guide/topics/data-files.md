# Data files: catalogs, tables, text, and saving a file

A package may read files: a JSON catalog, a table, text in its own format. Each is a constant, read once when the workbench loads, and any function may read it (`reference/MODULES.md` "Files", `[file.*]`).

```bench-shape
file <constant>: String = "<path>"                  // a file's text
file <constant>: <T> = "<path>.json"                // JSON decoded into <T>
file <constant>: [String: <T>] = "<dir>/*.<ext>"    // every matching file, keyed by its name without the extension
name <Name> from <constant>.<items>[].<id>          // the ids in a file, as names a Program writes bare
```

```bench
bench 1

record Entry { id: String, title: String, weight: f64 = 1.0 }

record Catalog { entries: [Entry] }

file catalog: Catalog = "data/catalog.json"

export name Kind from catalog.entries[].id

export builder Board {
  kind: Kind,
}

record State { title: String }

pub language Board {
  fn init(p: Board) -> State {
    return State(title: p.kind.entry.title)
  }
}
```

With `data/catalog.json` beside the file, `{"entries": [{"id": "<id>", "title": "<title>"}]}`, a Program writes `Board().kind(<id>)` and the page offers every id.

## The rules

- **Paths are relative to the declaring file**, and may not leave the package. Each data file is in the manifest's `files`, hashed like a module (`wb package hash` adds it), but not in `modules`.
- `<T>` may hold records, lists, maps, strings, numbers and booleans. A missing JSON key reads as `none` for an optional field and as the default for a field with one; missing anywhere else, or a value of the wrong type, is a load error naming the file and the path (`[file.missing]`). `wb bench check` reads the files and reports both.
- **Use a name kind wherever a Program picks something a file lists**, so no string stands for it: a typo is refused with the nearest name (`[dataname.kind]`). `<n>.entry` gives the record the name came from, never `none` (`[dataname.entry]`).
- In the package's own code a name is `<Name>.<id>`, or `.<id>` where the type is known (`[dataname.in-module]`). From text a person typed: `<Name>(<text>)` gives a `<Name>?`.
- A `.pick` Control plays such a name (`guide/topics/views-and-controls.md`).
- A glob's map is keyed by `String`, not by a name kind: read it with `<map>[String(<name>)]`.
- Big data costs load time: every file is read and decoded when the workbench loads.

## Text a person writes

For a source a person edits in the page (a grammar, a table they paste), keep it in the Program (`.source("…")`) or in the state through a `.text` Control, and parse it in `step` or a helper: see the text box in `guide/topics/views-and-controls.md`. A file is for what the package ships.

## Save a file

For a button in your own view, or to learn whether the file was saved, see `guide/topics/host.md`. An action is a button the page draws in its Run pane; it returns a file (`reference/VIEWS.md` "Actions"):

```bench
bench 1
use view { Node, View, Gives, el, text }

export builder Table {
  row: [f64 max 64],
}

record State { shown: bool = true }

pub language Table {
  fn init(p: Table) -> State {
    return State()
  }
}

fn csv(p: Table) -> String {
  var out = "index,value\n"
  for (i, v) in p.row.indexed() {
    out = out + "{i},{v}\n"
  }
  return out
}

pub ui Table {
  /// Rows
  fn rows(st: State, p: Table, v: View) -> Node {
    return el(.p, .(), [text("{p.row.count} rows")])
  }

  /// Save as CSV
  action save(st: State, p: Table) -> Gives {
    if p.row.count == 0 {
      return .nothing(why: "there are no rows")
    }
    return .text(name: "{p.name}.csv", type: "text/csv", text: csv(p))
  }
}
```

Build the text in a plain `fn` you can test with `wb bench run`. `.nothing(why: "<reason>")` says why there is nothing to save. Work that is long returns `Step` and is done in slices (`[action.slices]`).

## Write a WAV headless

An offline render — a sweep, a phrase — is encoded with `wav` and written by `wb bench run --out` (`topics/batch.md`):

```bench-shape
bench 1
use wav { encode }

pub fn sweep(secs: f64, rate: int) -> Bytes fails {
  var samples: [f64] = []
  for i in 0 ..< rate * int(secs) {
    samples.push(0.5 * sin(2.0 * pi * <hz> * f64(i) / f64(rate)))
  }
  return try encode(samples, rate, 1)
}
```

    wb bench run <file>.bench sweep '[<secs>, <rate>]' --engine c --out <name>.wav

## The built-in packages: csv, json, png, date, wav

    csv   parse(text) -> [[String]] fails; parseTable(text) -> Table{header, rows} fails; write(rows);
          past about 2 MB keep a Reader in state, one next a step (up to about 5 MB: a step has a 10,000,000 cell budget, and `begin` holds the whole text):
          begin(text), next(&r, <rows>) fails, isDone(r), progress(r)
    json  parse(text) -> Json fails; field(v, key) -> Json?, at(v, i) -> Json?, asString(v) -> String?,
          asNumber(v) -> f64?, asBool(v) -> bool?, asList(v) -> [Json]?: each takes a Json, not a Json?
          (`?? Json.null` chains them); print(v), pretty(v, indent). Build: Json.null, .bool(b:), .number(n:), .string(s:), .array(items:),
          .object(fields: [Field(key:, value:)])
    png   decode(bytes) -> Image{width, height, rgba} fails; encode(Image) -> Bytes fails; show pixels
          with `image(w, h, rgba)` from `view`.
    date  fromDay(day) -> Date{year, month, day} fails; toDay(date) fails; weekday(day) (1 is Monday);
          iso(date), parseIso(text) fails; addMonths, monthName, weekdayName fail. A day is an `i64`: add with `+`.
    wav   encode(samples: [f64], rate, channels) -> Bytes fails (16-bit PCM, interleaved, clamped to -1...1);
          decode(file) -> Wav{rate, channels, samples} fails; PCM 8, 16, 24-bit and 32-bit float in,
          unknown chunks skipped, a bad file a failure value that says what is wrong.

`csv` and `json` both export `parse`: rename one with `as`. A `step` call has 10,000,000 steps and cells: `png` runs out near a megapixel (`begin`, `advance`, `isDone`, `image` slice it).
