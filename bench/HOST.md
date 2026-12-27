# The `host` package

**This is the spec** of the built-in `host` package: how a Bench Program reaches outside itself. A file a person gives it, the wall clock, values kept between visits, and requests the host performs for it (save a file, decode or encode a picture, fetch from an origin). It was drafted in [`scripts/host-draft/`](../scripts/host-draft/README.md) (superseded by this file), argued in [the Chapter 2 converge](../project/2026-12-08-chapter-2-converge.md), tried on paper by four blind legs ([the findings](../project/2026-12-09-host-paper-dogfood-findings.md)) and cut to stage 2 by [the stage 2 plan](../project/2026-12-09-stage-2-host-contract-plan.md) ("Decisions made here").

**Everything here is built** (stage 2, leaves `vjP0RS`, `ksOMyy`, `KgLeO2`, `4xbe9f`, `w84dDN` and `LT9DZh`; the dogfood that closed it: [findings](../project/2026-12-10-stage-2-dogfood-findings.md); pictures, leaf `qT2QV1`: [the plan](../project/2026-12-10-host-pictures-plan.md)). `Fetch`, its destinations and `Started` came after (stage 8a, slice 1: "Calling out", below), and **its requests are simulated everywhere but `wb run --live`** ([host.live]). `Invoke` came after those ("Calling a tool", below): headless `wb run` answers it, and a page in a Claude artifact calls it.

Rule ids are `[host.<name>]`, unique across all the spec files (README.md, "Codes", says how ids and codes are kept). A code in `A<nnn>` is a checker refusal, `N<nnn>` the run's, both in `wb help codes`. Syntax shown as `<name>` is a placeholder (LANGUAGE.md `[guarantee.placeholders]`): take names and numbers from your task, never from a snippet.

## A Program declares nothing

**[host.by-use]** A Program never says "I use the host". It uses a type of `host` in `step`'s parameters, a `.file` Control, a `persist` field or a request on an event output, and the kit derives the set from that, as it finds `t: Time` by its type. `wb check` prints the set (`uses: <capability>, …`). A workbench's set is the union of its parts'. Each place compares the set with what it offers before the run starts ([host.refuse-up-front]). A workbench file's `wb check` prints one `uses:` line per workbench (`uses: none` for a set with nothing), and `--json` carries them as `uses`. A capability with a scope is printed with it: `host.net.call <origin>`, once for each origin, and `host.model <tier>`, `host.model <tier>, preferring <name>` or `host.model <name> only` ([host.model]; then ` with search` where the model searches), once for each model, and `host.tool <server>/<name>` (then ` that writes` or ` that reads`), once for each tool ([host.destination]). A Program file's check prints none: `wb check` refuses a file with no workbench in it, and `wb bench check` answers only `ok <file>`, so before running such a file a person sees no origins. `wb run` of one that calls out says its `uses:` line, as a `note:` on stderr, as it starts, before any fetch is answered; `wb bundle` prints what the set of its files means to an artifact host as its `artifact declaration:` line; `sample`, which every page declares, is `{"webSearch": true}` there when a `Model` constant searches. After `uses:`, `wb check` prints one line for each place that cannot perform all of it, and nothing where every place can: `refused on a plain page: <what>`, `refused in a Claude artifact: <what>`, ``refused by `wb run --live`: <what>``, and `in a Claude artifact its own model answers for <name>` for a `Model` whose `prefer` may fall back there. `<what>` is a capability's name where the place performs none of it, else each model it refuses (`host.model` and its words above): one with `fallback: .refuse` is refused in an artifact, and one that searches by `wb run --live`. `--json` has them as `places`, by workbench: `{page?, artifact?, live?, artifactModel?}`, each a list. `wb bundle` prints the lines of the plain page and the artifact. The set is found from the checked tree, per `language` block, by the finders of `crates/wb-host` (its README); a part found by its `let`'s name.

| Capability | A Program uses it by | Kind |
|---|---|---|
| `host.file.pick` | a `.file` Control, its `File` input, `pick` and `drop` | input |
| `host.date` | a `WallTime` parameter of `step` | input |
| `host.store` | a `persist` field of the state | input at the start, kept from the live end |
| `host.file.save` | an event output of `Save` | effect |
| `host.image` | an event output of `Decode` or `Encode` | effect |
| `host.net.call` | an event output of `Fetch` | effect |
| `host.model` | an event output of `Ask` | effect |
| `host.tool` | an event output of `Invoke` | effect |

`use host { <name>, … }` imports the names, as `use view { … }` does; `host` is built in and needs no folder. The text calls (`host.text`) are not in this table: see "Where the draft's parts went".

**[host.kinds]** Everything the host does for a Program is one of four kinds:

- **An input** enters the run's log at its instant, as every Control's record does: a file a person gave, the wall clock, the kept values at the start. A replay reads it from the log.
- **An effect** is a request the Program pushes on an event output. The host performs it after the instant, and its outcome comes back as an input.
- **A resource** is something the host holds that the Program names by a handle: `Blob`, bytes that never change.
- **A call** is a host function that answers at once, mid-step, whose result is logged. Stage 2 has none (the text calls are stage 5); the kind is named so a later capability has a place.

There are no affine types and no ids to count: a failure outside the Program is a value (`.refused`, `.failed`), never a trap.

## The package's names

The text of the package, as `wb` will hold it built in. The blob reads call two functions of the core file, `hostBlobRead` and `hostBlobText` (bench-rt `blob`: the one narrow interface a C build answers with a platform function); a body marked `// host` is the host's, its text a stand-in so the file checks. Rules cite these names as `[host.<rule>]`.

```
bench 1

/// Bytes the host holds and never changes ([host.blob]). `size` is in bytes; `hash` is the sha256
/// of the bytes, as 64 hex digits. Opaque: code never makes one.
export record Blob { size: i64, hash: String }

/// The whole content as `Bytes` ([host.blob-read]).
export fn asBytes(b: Blob) -> Bytes { return hostBlobRead(b.hash, 0, b.size) }

/// `<count>` bytes from byte `<from>`: fewer at the end, none past it ([host.blob-read]).
export fn window(b: Blob, from: i64, count: int) -> Bytes { return hostBlobRead(b.hash, from, i64(count)) }

/// The content read as UTF-8 (a leading byte-order mark is dropped); `none` when it is not valid UTF-8.
export fn asText(b: Blob) -> String? { return hostBlobText(b.hash) }

/// A file a person picked or dropped: what a `.file` Control plays ([host.file-control]). `name` is
/// the file's name without its folder; `media` its media type as the place reports it (`""` when unknown).
export record File { name: String, media: String, blob: Blob }

/// The wall clock and the person's zone as they stand when the step runs ([host.date]).
/// `offsetMinutes` is east positive (`-300` is five hours behind UTC).
export record WallTime { epochMs: i64, offsetMinutes: int }

/// Milliseconds from 1970-01-01T00:00 local time.
export fn localMs(w: WallTime) -> i64 {
  return w.epochMs + i64(w.offsetMinutes) * 60000
}

/// Whole days since 1970-01-01 in the person's zone; changes at local midnight.
export fn localDay(w: WallTime) -> i64 {
  let ms = localMs(w)
  let day = ms / 86400000
  if ms < 0 && day * 86400000 != ms {
    return day - 1
  }
  return day
}

/// Why the host did not perform a request ([host.refused]).
export enum Refusal {
  /// This place does not offer the capability, or the run was told `--deny`.
  notOffered,
  /// The person said no when asked.
  declined,
  /// The request or its result is past a limit of this place.
  tooLarge,
  /// Past a limit the Program or the place sets on how many requests a destination takes.
  limited,
}

/// Save a file to the person ([host.save]). `name` has its extension and no `/` or `\`.
export record Save { name: String, media: String, bytes: Bytes }

/// What became of a `Save`: each outcome carries its request ([host.outcome]).
export union Saved {
  done(request: Save),
  refused(request: Save, why: Refusal),
  failed(request: Save, why: String),
}

/// Rows of pixels, top row first, four bytes a pixel (red, green, blue, alpha; alpha not
/// premultiplied): `rgba.count` is `width * height * 4` ([host.picture]).
export record Picture { width: int, height: int, rgba: Bytes }

/// Decode the PNG or JPEG in a blob ([host.decode]); `fit` above 0 bounds the longer side.
export record Decode { blob: Blob, fit: int = 0 }

export union Decoded {
  done(request: Decode, picture: Picture),
  refused(request: Decode, why: Refusal),
  failed(request: Decode, why: String),
}

export enum PictureFormat { png, jpeg }

/// Encode a picture as a file's bytes ([host.decode]). `quality` is read for `.jpeg` alone.
export record Encode { picture: Picture, format: PictureFormat = .png, quality: int in 1...100 = 90 }

export union Encoded {
  done(request: Encode, bytes: Bytes),
  refused(request: Encode, why: Refusal),
  failed(request: Encode, why: String),
}

/// A secret's name ([host.secret]), never its value. Made by build-time code alone (A070).
export record Secret { name: String }

export union Auth {
  none,
  bearer(key: Secret),
  header(name: String, key: Secret),
}

/// The most requests a destination takes ([host.limit]). Counted by the minute over the last hour and the last day.
export record Limit { perHour: int? = none, perDay: int? = none }

/// One origin a Program may call ([host.endpoint]). Made by build-time code alone (A070).
export record Endpoint { origin: String, auth: Auth = .none, limit: Limit = Limit() }

export enum Method { get, head, post, put, patch, delete }

export record Header { name: String, value: String }

export record Query { name: String, value: String }

export record Fetch {
  to: Endpoint,
  method: Method = .get,
  path: String,
  query: [Query max 16] = [],
  headers: [Header max 32] = [],
  body: Bytes = Bytes(count: 0),
  want: [String max 32] = [],
  tag: String = "",
}

/// A GET of `path` at `e`.
export fn get(e: Endpoint, path: String, tag: String) -> Fetch { return Fetch(to: e, path: path, tag: tag) }

export record Response { status: int, headers: [Header max 32], body: Blob }

export union Fetched {
  done(request: Fetch, response: Response),
  refused(request: Fetch, why: Refusal),
  failed(request: Fetch, why: String),
}

export enum Tier { fast, balanced, best }

/// What happens where a preferred model cannot be reached ([host.model]).
export enum Fallback { tier, refuse }

/// A model a Program may ask ([host.model]). Made by build-time code alone (A070).
export record Model {
  tier: Tier = .balanced,
  search: bool = false,
  prefer: String? = none,
  fallback: Fallback = .tier,
  limit: Limit = Limit(),
}

export enum Speaker { user, assistant }

export record Message { from: Speaker, text: String }

export enum Format { text, json }

export record Ask {
  to: Model,
  system: String = "",
  messages: [Message max 32],
  format: Format = .text,
  tag: String = "",
}

export record Source { title: String, url: String }

/// Which of a `Model`'s two answered ([host.ask]).
export enum AnsweredBy { tier, preferred }

export record Answer {
  text: String,
  truncated: bool,
  tier: Tier,
  model: String = "",
  tokensIn: int? = none,
  tokensOut: int? = none,
  sources: [Source max 16] = [],
  by: AnsweredBy = .tier,
}

export union Answered {
  done(request: Ask, answer: Answer),
  refused(request: Ask, why: Refusal),
  failed(request: Ask, why: String),
}

/// The run's first instant ([host.started]).
export record Started {}

/// Whether a tool changes something. `.reads` is the Program's word ([host.invoke]).
export enum Effect { reads, writes }

/// One tool of one server a Program may call ([host.tool]). Made by build-time code alone (A070).
export record Tool { server: String, name: String, effect: Effect = .writes, limit: Limit = Limit() }

/// One call of a tool ([host.invoke]). `input` is one JSON object.
export record Invoke { to: Tool, input: String = "\{\}", tag: String = "" }

/// What a tool answered: its texts in order, and `left`, how many things are not among them. Outside text.
export record ToolResult { texts: [String max 64], left: int = 0 }

export union Invoked {
  done(request: Invoke, result: ToolResult),
  refused(request: Invoke, why: Refusal),
  failed(request: Invoke, why: String),
}
```

A name the Program calls is imported, as any package function is (`[call.ufcs]`): without `use host { <name> }` a method call such as `<blob>.asBytes()` is A010. **Built** (`bench/packages/host/host.bench`, built in as `view` is): `Blob`, `File`, `asBytes`, `window` and `asText` (leaf `ksOMyy`), and `WallTime`, `localMs` and `localDay` (the wall clock's), `Refusal`, `Save` and `Saved` (leaf `w84dDN`), and `Picture`, `Decode`, `Decoded`, `PictureFormat`, `Encode` and `Encoded` (leaf `qT2QV1`), each leaf's names in a block of its own, the fetch names and `Started` (leaf `wKkFqm`), and the ask names (leaf `RlpcJ2`), and `Limit` (leaf `ShfozL`).

## A file a person gives the Program

**[host.file-control]** A `.file` Control in the `ui` block plays a file into an Event input of `step`, as any Control plays its record:

```
pub ui <B> {
  /// <label>
  control <input> = .file(accept: [<"media/type" or ".ext">, …], multiple: <bool>)
}

fn step(st: inout <State>, p: <B>, <input>: [File max <n>]) {
  for <f> in <input> { … <f>.name … <f>.blob … }
}
```

- Every argument is optional: `accept` (media types, `<type>/*`, or extensions; empty takes any file) and `multiple` (`false`: one file per pick). `perFrame` and `latency` work as on every Control. **There is no `max`:** a `Blob` is a handle, so a large file costs nothing until it is read (but no file over 128 MiB is taken: `[host.blob-cap]`), and the Program checks `<f>.blob.size` itself and says what it wants in its own words. A `.file` Control has no `to:` and no `shows:` (A096).
- Its input is `<input>: [File max <n>]` (or `last <n>`), named as the Control is (A096).
- **`accept` filters the picker, and a file it refuses is never played.** The page says why beside the Control (the name and the types accepted), since the Program never hears of it: nothing is logged and nothing comes back. A Program that wants to refuse by content reads the file and answers in its own text.
- **One rule, the browser picker's, in every place.** An extension takes a name that ends with it, whatever its case (a file named just `.csv` ends with `.csv`). A media type or `<type>/*` takes a file whose reported type matches **or** whose extension names a matching type, since a place may report another one (Windows with Excel calls a `.csv` `application/vnd.ms-excel`). The file's `media` is the type the place reports, and, where it reports none, the one the extension names (`""` for an extension the kit does not know). The files of one pick or drop are taken or refused together: one file past `multiple: false`, or one `accept` refuses, and none is played.
- The generated `controls` view draws it as a button that opens the place's file picker, with the last file's name beside it, or why the last one was refused; a file dropped on that row is played too.
- Each file is one input of its own, a millisecond after the one before it.

**[host.gestures]** A view may offer the same Control two more ways, both from the `view` package (`use view { pick, drop, … }`):

- `on: pick(<input>)`: a click on the element opens the picker for the `.file` Control `<input>`.
- `drop: drop(<input>)`: files dropped on the element play into `<input>`, held to its `accept`. It is its own attribute, so an element may take both: `.(on: pick(<input>), drop: drop(<input>))`.

Each names a `.file` Control of the file (A097). A refusal is said beside the Control and, for a pick or drop on a view's element, over the page too. A panel's box takes `on: pick(<input>)`, and no `drop:` (a box has no such attribute yet). A browser opens a picker only inside a person's own click, which is why picking is a Control and a gesture, and never something `step` asks for. **A click opens the nearest element saying `pick`, and only when it says one**: inside a picker element, a child with `on:` or `drag:` or a native form control (`button`, `input`, `option`, `select`, `textarea`) is the sender of its clicks, and a click on one opens nothing.

**[host.blob]** A `Blob` is bytes the host holds and that never change: a file's content, today. It is a handle: copying one is free, `==` compares contents (by hash), and it may sit in the state, a record, a port or a map key. Hashing a state that holds a `Blob` reads its 32-byte digest, not its bytes. A `Blob` prints as `blob <first 6 digits> (<size> bytes)` where the kit shows a value (the Debugger, a preview); an interpolation takes no record, so a Program never puts one in a string. Code never makes one, nor writes a field of one (`Blob(…)`, `.(…)` where a `Blob` goes, and `<blob>.size = …` are A100). A run that took a file is portable: the record stores every blob its log names (`blobs`: hash to base64, each checked against its hash when read), so a replay on another machine and another engine reaches the same hashes. **A `Blob` is the record `{ size, hash }` in every engine** (the bytes live in bench-rt's blob store, found by hash), so a state that holds one hashes its size and its 64-digit hash text, the same on every engine.

**[host.blob-read]** Reading it is a pure call, never logged (the hash fixes the content), imported with `use host { asBytes, window, asText }`: `<blob>.asBytes()` (all of it, as `Bytes`), `<blob>.window(<from>, <count>)` (part of it; `<from>` is an `i64`), `<blob>.asText()` (`String?`: `none` when it is not UTF-8). `<blob>.size` is its length in bytes, an `i64`. Each read charges memory cells for the `Bytes` or text it makes, as any `Bytes` does (LANGUAGE.md `[decide.budgets]`). `Bytes` and its accessors are LANGUAGE.md's (`[decide.bytes-accessors]`), `i64` and `u64` its `[num.wide]`, and a file shipped with the Program, as `Bytes`, MODULES.md's `[file.bytes]` (a `file` constant is `Bytes`, never `Blob`): this page does not restate them.

**[host.blob-cap]** A blob has a size cap, and so does a record's set of them, so a file can neither fill the page's memory nor make a record the page cannot save (N028). **One blob is at most 128 MiB (134,217,728 bytes)**: a 32-megapixel picture decodes to exactly that (4 bytes a pixel), a 24-megapixel JPEG weighs about 10 MB and the largest CSV the kit reads in slices about 5 MB (`project/2026-12-10-stage-2-dogfood-findings.md`, `project/2026-12-11-photo-rerun-findings.md`), so no file the kit's own trials used comes near it. **The blobs one record carries are at most 256 MiB together**: base64 makes them 4/3 as long (about 342 MiB of text with the rest of the record), and the page's save and any `JSON.parse` need the whole record as one JavaScript string, which holds at most 536,870,888 characters (Node 26 `buffer.constants.MAX_STRING_LENGTH`; V8's `2^29 - 24`). **Refused whole, never partly:** a pick or drop is refused when any file is over the blob cap or all of them with the blobs the run's log already names pass the record cap (nothing is played, the form and `wb run`'s `pick` say N028 with the size and the cap); `wb run` reads a file up to one byte past the cap, so a larger one (or one that grows while read, or a stream with no end) is judged without being held; the page reads each file's `size` first and copies none over a cap; a record read holds every blob of its `blobs` map or none, and judges each blob's size from its base64 text before decoding it. A Program that wants a bigger file takes part of it: it has no `max`, so the Program checks `<f>.blob.size` itself (`[host.file-control]`). What a `Decode` or `Encode` answers is a blob too, held to the blob cap: a picture whose pixels (`width * height * 4`, `[host.picture]`, at the size `fit` gives) pass 128 MiB, or a file an `Encode` makes that passes it, answers `.refused(why: .tooLarge)` and is held nowhere; a 32-megapixel picture is the cap exactly and answers `.done`. A PNG or JPEG is judged by its header, before any decoder allocates its pixels; another format a browser reads is judged once the browser has it, before its pixels are copied out. **A record is judged again when it is written.** No answer is refused for the record's total, and the bytes a request carries (a `Save`'s, an `Encode`'s `rgba`) are logged as they are, so a run can still pass a cap: two 32-megapixel pictures and their files are past 256 MiB. `record file=` (and every writer of a record) then writes nothing and says N028 with the size and the cap, since no `wb` would read the file back.

## The wall clock

**[host.date]** `step` takes a parameter of type `WallTime`, at most one and never `inout` (A095), found by its type as `t: Time` is:

```
fn step(st: inout <State>, p: <B>, <w>: WallTime) {
  let <day> = localDay(<w>)
}
```

- `<w>.epochMs` is milliseconds since 1970-01-01T00:00Z, an `i64`; `<w>.offsetMinutes` is the person's zone's offset from UTC now. `localMs(<w>)` and `localDay(<w>)` turn it into local time and a local day number; calendar math (the date of a day number, the weekday) is the `date` package's, written in Bench.
- It is the time **when the step runs**. On a `.demand` clock a step runs only when an input arrives or a param changes, so nothing steps at midnight by itself: a Program that must notice a new day runs on a `.tick(seconds: <n>)` clock, or checks the day whenever it steps. **A `.tick` clock steps on its own grid and on nothing else, so every input waits for the next tick**: a `.record` Control played at T = 5 on a `.tick(seconds: 60)` Program is seen by `step` at T = 60, so a slow tick that catches the day makes every other input lag up to that long.
- It is read only in `step`. A view does not see it: keep what a view shows in the state.
- A `WallTime` needs no default: the run gives it the clock. A default, if one is written, is only what a step reads when the place keeps no clock for the run (a place or `--deny` without `host.date`, or a session told none); without one, that step reads the fixed date, 2026-01-01T12:00:00Z, advancing with T.
- **[host.date-log]** The run logs the wall clock once, at the start, and again only when it drifts more than a second from start plus T for a reason other than the run's own slowness (a laptop slept, a person changed the clock, a pause or an idle `.demand` Program) or its zone changes. A replay reads those entries, so it sees the same `WallTime` at every step, a year later. **Built.** The host tells the run what its clock reads (`Run::observe_wall`, before each frame, event and job, and as a workbench's first instant is made); the run logs a reading only when it is the first, the zone changed, or it is more than a second from the last logged reading advanced by T and by what the run itself has lost since. A run slower than the clock (a page that manages 5 frames a second, with a frame moving T by at most 1/15 s) loses time at every frame: the host adds up, between the frames of a clocked run that plays, over each gap of at most a second in which T advanced, the gap less the advance, and that much is no drift (a `.demand` or paused run is not measured: its T moves with its inputs). So such a run logs nothing new and **its `WallTime` lags real time until something else logs** (a gap over a second, a clock moved by more than a second, a new zone), whose entry holds the clock as it is. An entry is a `Value` input named `host.date` (`<part>.host.date` in a workbench's log) whose value is the clock at its stamp, `{"epochMs": "<digits>", "offsetMinutes": <n>}` (a 64-bit integer is a string of digits in the kit's JSON), and an entry a step at the same T already ran at is stamped a millisecond later. The run holds it as the clock at T = 0, so a step at `t` reads that plus `t` (whole milliseconds) and a rewind brings back what the moment had. The clock never wakes a `.demand` Program: a step that is not made for an input does not run for it.

## Values kept between visits: `persist`

**[host.persist]** A field of the state record marked `persist` is kept between visits: closing the page and opening it tomorrow finds it as it was.

```
record <State> {
  persist <field>: <T> = <default>,
  <other>: <T>,
}
```

- **Only on the state record**, the type `init` returns (A092), and only on its own fields (not inside a record the state holds). Not together with `out` (A094).
- **Plain data only**: numbers, text, lists, maps, records, enums and unions of those. Not a `Blob` or anything holding one (a `File`), a function or a `Node` (A093). Keep what you need of a file (its name, its text, numbers read from it), not the file.
- **[host.persist-size]** **What a Program keeps is bounded, and the cap is 64 KiB of JSON** (65,536 bytes) for the whole of what is written, the store's document: well under the 137 KB the artifact `db` was seen to accept (its document limit lies between 137 KB and 956 KB: [the probe](../project/2026-12-09-artifact-host-probe-findings.md)). Two checks hold it:
  - **At check time (A101)**, from the types: every list and map has a `max` (`[<T> max <n>]`, `[<K>: <V> max <n>]`), no `Set`, `Bytes` or type that holds itself, and the most JSON the types allow is within the cap. A number counts its longest text, and a `String` counts **64 bytes**, since the language gives text no `max`. So `[String max 500]` passes and `[i64 max 5000]` does not.
  - **At each write**, since longer text can pass the first, and a document holds more than one Program's types say (a workbench's parts together; fields no longer kept): a document past the cap is **not written**, the store keeps what it had, and the person is told, once until a write fits again. The values that waited go with that write. Nothing is ever truncated. One exception, and only then: a document past the cap because it holds fields the Program no longer keeps has those fields **dropped**, the write goes, and the person is told once which names were dropped. While the document fits, a field no longer kept stays ([host.store-places]).
- **At the start**, after `init`, the kept value replaces the field's value, before the first instant. That the store was read enters the log as an input (a `Value` input named `host.store` at T = 0, `<part>.host.store` in a workbench's log, whose value is `{"read": [<field>, …], "kept": {<field>: <value>}}`: every `persist` field looked up, and those the store held), so a replay restores the same on every engine. It is logged on a first visit too, with nothing in `kept`, and not at all when the store was not read (no `--store`, a denied or unreadable store). When nothing is kept for a field, it keeps what `init` gave it. A kept value of another shape than the field's type now (the Program changed) is dropped, with a note (N027). A record field with a default may be added to a kept record without losing it. A rebuild that runs `init` again carries the kept fields into its state, as the state held them.
- **[host.persist-read]** **A run writes a field only if its log says the store was read for it.** So nothing is written over a value that was not seen: not by a field that an edit marks `persist` while the run plays, and not by a recovery of a run whose store could not be read.
- **After each step at the live end**, the kit keeps the field's value when it changed, coalesced: written once the state settles, never every step (a playing clocked Program is asked at most twice a second; an artifact writes a document at most once a second, one write at a time). Nothing is asked and nothing comes back: the Program writes the field and the kit keeps it. A replay and a recovery write nothing. A page that is hidden or left writes what waits at once: what the page holds, then what the run had not yet said (the second takes a round trip to the run's worker, so a page closed outright may lose the last half second of a playing run). An artifact's write that fails as `unavailable` is tried once more; a text that was not written waits for the next value or for the page to be hidden, and the person is told.
- **[host.persist-rewind]** Scrubbing back writes nothing. Resuming from a moment a person scrubbed back to is a new branch, and it keeps that branch's values from then on.
- **[host.store-places]** **Where the store lives, by place.** One store per Program per place, an object by field name (a workbench's by `<part>.<field>`); two Programs never share one. The Program is its `let`'s name (a workbench, its file's name), so renaming it starts an empty store. A field the object holds that the Program no longer keeps stays in it — except when it fills the cap and blocks the write, when it is dropped and the person is told which names went (`[host.persist-size]`). Two copies of one page open at once: the last write wins.

  | Place | The store |
  |---|---|
  | headless `wb run` | `--store <file>`: a JSON object, one key per field, read at the start (a missing file is an empty store; one that is not a JSON object is refused and left as it is) and written when a command's live end keeps a value. Without it nothing is kept |
  | a Claude artifact | the `db` capability under the person's own path, one document a Program (`data/users/<id>/persist:<program>`, the values as one JSON string), written after the state settles (about 300 ms a round trip), so the value follows the person across browsers and devices. A `Blob` never goes there. Where there is no store for this person (`claude.use` answers null for `db` or `user`, or the person has no id), the page keeps in the browser's own storage instead, as a plain page does, and says once that the values are kept in this browser only |
  | a plain page, from a file or a server | the browser's own storage, on that origin, keyed by the page's path |
  | the native app | not designed yet |

  A page that cannot read its store (a call for `db` or `user` that is refused, a read the store has not confirmed, no answer in 10 s, or a refused browser storage with no `db` to fall back from) **keeps nothing that visit** and says so: it is never taken for an empty store, which the next change would write over. A page reads its store before the first run of a Program that has `persist` fields. A field that an edit marks `persist` while its run plays keeps the run's value and is not written (`[host.persist-read]`): what was stored for it is read at the next new run. A recovered worker reads the store again before it writes.

  The artifact's declaration adds `db` and `user` (the person's id, which the per-person path needs) when the set has `host.store`: `wb bundle` prints it as its `artifact declaration:` line, computed from the set by `wb_bundle::capabilities` and `declaration`. With `--allow-errors` and a file that does not check, no line is printed: what it uses is not known. And `host.file.save` adds `downloads`, which every page already declares.

## Values kept through an edit: `keep`

**[host.keep]** An edit that rebuilds a Program and runs `init` again gives each field of the state marked `keep` the value it had, after `init`, when the field's name and type are unchanged. It is how a person's picked file outlives an edit of the Program's code.

```
record <State> {
  keep <field>: <T> = <default>,
  <other>: <T>,
}
```

- **Only on the state record**, the type `init` returns (A092), and only on its own fields. Not together with `out`, and not with `persist` on the same field (A094).
- **Any type the state can hold**, a `Blob` and a `File` included, with no size cap. The value is held in memory only: nothing is written to a store. It is not a host capability (`[host.by-use]`).
- **When it applies**: any rebuild from an edit that runs `init`, on any clock (on `.demand`, every edit; on a tick, frame or audio clock, an edit that changes the state record's type; a param that build-time code reads, which builds the Program again). A field with another name or type, and a new field, take what `init` gave. A field whose value holds a name the edited Program no longer declares loses only what no longer reads, with a note (N027), since a read by a name never fails (MODULES.md `[name.read]`): a list or a set drops the entries holding such a name and keeps the rest in order, a map drops the entries whose key or value is one, and anything else — a single value, or a name held deeper, as a name inside a record inside a list or a list inside a list — takes what `init` gave as a whole. The edit that adds `keep` to a field keeps it. A state kept whole (the same type on a clocked Program) stands as it was, except that a field holding such a name follows the same rule, with the same note (N027).
- **An edit, not a first load**: a first load, a reset and a rewind take what `init` gave. So does an edit that changes the page's views or Controls, which starts a new run.
- **No step runs for it.** On a `.demand` clock the new state is `init`'s plus the kept fields until an input steps it, so derive what is shown from the kept fields in a view, or keep the derived field too. `init` ran before the values were put back, so nothing `init` computed saw them.
- The values are a function of the state before the edit, so a replay of a log that spans an edit lands the same on every engine. A workbench part keeps its own.
- The generated form stops naming a picked file when an edit leaves the state without it (neither its bytes nor its name).

## Requests and their outcomes

**[host.effect]** A request is a record a step pushes on an event output (MODULES.md `[port.event-out]`). Its outcome arrives on an event input of the request's outcome union:

```
fn step(st: inout <State>, p: <B>, <asks>: inout [<Request> max <n>], <answers>: [<Outcome> max <m>]) {
  <asks>.push(<Request>(<field>: <value>, …))
  for <a> in <answers> {
    match <a> {
      .done(request) => …
      .refused(request, why) => …
      .failed(request, why) => …
    }
  }
}
```

| Request | Outcome | `.done` carries | Capability |
|---|---|---|---|
| `Save { name, media, bytes }` | `Saved` | the request | `host.file.save` |
| `Decode { blob, fit }` | `Decoded` | the request and `picture: Picture` | `host.image` |
| `Encode { picture, format, quality }` | `Encoded` | the request and `bytes: Bytes` | `host.image` |
| `Fetch { to, method, path, query, headers, body, want, tag }` | `Fetched` | the request and `response: Response` | `host.net.call <origin>` |
| `Ask { to, system, messages, format, tag }` | `Answered` | the request and `answer: Answer` | `host.model <tier>` |

A second request type is a row here (and in `bench_check::EFFECTS`, with its arm where the host performs it), not a second path: the effect kind is built once.

- **[host.effect-when]** The host performs a step's requests **after the step's instant commits**, in the order pushed. A step that traps performs none. A replay performs none (their outcomes are in the log), and neither does a worker recovered after a loss. **A run an edit starts does not repeat a write** ([host.outcome]; under `wb run --live server:<name>` that includes a `.reads` the server does not vouch for, [host.live-tools]). **A request that changes something** (a `Fetch` whose method is not `.get` or `.head`, an `Invoke` of a tool that does not say `.reads`) goes to whoever performs it only once the store has confirmed the `persist` values kept up to that instant ([host.persist]). A store that is denied, that cannot be read, or that fails or does not answer the write (and values past the cap, [host.persist-size]) makes the request `.failed` with the reason, unperformed. A Program that keeps nothing waits for nothing, as does a headless run with no `--store`. Before a live write, `wb run --live` writes the file itself and waits for that ([host.live]). **It then waits for the person to say yes to it** ([host.approval]). A read waits for neither, so it may be performed before a write pushed ahead of it. A code edit that derives a part's state anew and puts a Control's last pick back asks nothing of the host: a request that step pushes is dropped and never answered. **A rewind never undoes one**: a file saved stays saved, and playing the held history again performs nothing. Resuming from a scrubbed-back moment performs that branch's requests. A `persist` document the page hands back counts as unconfirmed until the store takes it once, since the page may hold a write that failed. A request on an event output is performed whether or not a wire also reads it.
- **[host.outcome]** Each request gets exactly one outcome, on a later instant than its request (at least a millisecond later), and **the outcome carries the request**: compare `request` with what you sent to tell answers apart. The outcome is a logged input like any other, addressed by its port's name; the `Bytes` of the request and of what came back (a picture's `rgba`, a file's `bytes`) are logged by their hash, and the record stores them once (`blobs`). An answer that comes while the run is scrubbed back waits until the run is at its live end. A branch from before the request drops its answer; a branch from between the request and its outcome logs the outcome again in the new branch (the file was saved). A `Save`, `Decode` or `Encode` still unanswered when a worker is lost is never answered. A `Fetch` or an `Invoke` still unanswered then gets one outcome in the recovered run, after the replay of the log, and is not performed again. One that was handed over to be performed is `.failed(why: "interrupted")`: it may or may not have landed. A write that was not (it waited for the store or for the person) never left, and is `.refused(why: .declined)`. A read is `interrupted` either way (for an `Invoke`, one that says `.reads`, whether or not it was vouched for), and so is every `Fetch` and `Invoke` headless, where nothing is remembered. Every `Invoke` is remembered and counted as handed over, a read too, so that a call a person said no to is never taken for an equal one that did leave. That holds for one whose step the log never heard of (a tick's push after the last logged input, a `Started` push whose log tail was lost): **the side that performs remembers each request, outside the run's worker, before it performs it.** The recovered run goes on to the last instant remembered, nothing it pushes up to there is performed, and a remembered request it does not push again is answered all the same. A new run a person started, and a branch from an earlier moment, forget what was remembered of what they leave (what a restart holds back is kept through a branch). **A worker is recovered however it was lost** (a trap, a stopped worker, one that hung): the next text replays the kept log. Where the recovery is lost too, the page has given up on it, it opens no run, or the editor core itself was restarted (its memory gone with it), no new run of a Program that fetches starts by itself: it is held on the card until the person runs it. **A run an edit starts does not repeat what an earlier run of the file wrote.** When a new run starts because the text changed, not because a person asked for one, each write it pushes that equals (the request alone, whatever port or part it leaves by) a write an earlier run of the same file handed over in this session is not performed by itself, whether or not its outcome was logged. Where a person can be asked, they are: each such write is said to be already sent ([host.approval]) until they say yes to an equal one in this run and state. Headless there is nobody to ask, and such a write gets `.failed(why: "interrupted")`, once for each time an equal one was handed over. A page's `Fetch` that never left it (the browser would not send it as written, no key was held, or it could not be recorded first) was not handed over, and an equal one is not said to be already sent; one whose answer the run did not live to hear still counts. Reads go again, and a write that differs in any field of the request is new; headless, an equal write from another part may be held once. That memory is the file's, not the run's: it outlives further restarts, a text with no run and a lost worker, and it is kept outside the worker too. A run a person started forgets it: opening the file (again too, which starts a new run), choosing a Program, or the press on the card after a loss. Where the open or the choice starts no run yet (the text does not check), what was handed over before it is forgotten and what the old run hands over after it is held. A worker lost before it took such a job starts the person's run, not the old one. Approving an edited endpoint on the card judges an edit, so it does not. A book's `play` link performs nothing and forgets nothing. A job made for a worker since thrown away is never given to the next one: the page drops it and the editor core makes it again. A fresh worker in a page whose first job comes without that memory (an empty one counts as come) holds a Program that fetches on the card, as after a loss, and the press lets it go. **A state that starts over is a restart.** Whenever a Program's state is made by `init` again with no person having started a run (an edit taken in place that derives it anew, a param or target that rebuilds it, so for one part of a workbench), what that Program handed over before counts as an earlier run's, for this rule and for asks ([host.ask]); a recovery holds what the run in force held. An edit that keeps the state changes nothing. Headless follows the same rule. **Recovery holds for a single Program only:** a workbench's run is not recovered, so its unanswered requests, a part's fetch too, are never answered. However its worker was lost, it opens anew from the text in force (one that does not check opens nothing until it is mended), and a write equal to one handed over says it was already sent (its asks: [host.ask]). **The answers the run makes itself go a bounded run at a time.** An answer with no performer and no person behind it (a refusal the run or the place decides alone, a `.failed` for a request no place may perform) is logged at once, and on a `.demand` clock it steps the Program, which may ask again. So at most 64 are given in a row with nothing from outside between them: an input a person or a script gives, the answer of a performer or of the store, or an edit. Past that the rest wait, in order, none lost and none given twice, and the run is at rest; they go on after the next such thing. The page lists this once in Diagnostics, and `wb run` notes it on the command (WB011); at a script's end what waits gets the same few rounds as other unanswered requests, and then the run fails saying how many were unanswered. A clock that ticks paces its Program by itself, so nothing is held on one. An `interrupted` answer is never held: there are no more of those than were asked before.
- **[host.outcome-port]** **An outcome is routed by the port its request left on.** The outcome goes to the one event input whose union is the outcome type of that port's request type (`Saved` for a port of `Save`), and the host feeds it, never a wire: `[port.union]`'s one input per case does not apply there, and two outcome unions may share `.done`. The cases of an outcome union are no inputs of their own, so they clash with no other input's names (A072 does not apply), and nothing but the host sends one. **A step has at most one event output of each request type and one event input of its outcome union** (A098), so the pairing is never ambiguous. **Two requests on one port that are equal records** have equal outcomes you cannot tell apart by `request`: make the requests differ by a field the Program owns (a counter in the state, a purpose tag) when it must know which was answered; there are no ids to count.
- **[host.outcome-needed]** A Program that pushes a request takes its outcome union as an input (A098): a failure outside the Program is a value it handles. A request type is never an input, and an outcome never an output (A099).
- **[host.refused]** `.refused(why: <Refusal>)` is the host declining: `.notOffered` (this place has no such capability, or the run was told `--deny`), `.declined` (the person said no, or a policy file did ([host.policy]), or a write was lost before it left ([host.outcome])), `.tooLarge` (the request or its result is past a size limit of this place), `.limited` (past a limit on how many requests are made, the destination's ([host.limit]) or the place's). `.failed(why: <String>)` is the attempt going wrong (a full disk, a name the place cannot write, an answer from the place that the Program's input cannot hold). Neither is a trap.
- **[host.approval]** **A write is held until the person says yes to that exact request.** A write is a `Fetch` whose method is not `.get` or `.head`, an `Invoke` of a tool that does not say `.reads`, and any request of a kind not known to read; a read never asks, an `Ask` among them, except a tool call the Program says only reads and the tool's server does not ([host.invoke]). In the order a write goes: answered for a lost worker, denied, malformed or not on the run's list, not offered, (a tool call: its server's listing), held for the store ([host.effect-when]), the limit ([host.limit]), **held for the person**, handed over. One whose store failed is never shown.
  - **The dialog is the host's**, drawn over the page whatever panes are open, never through a Program's view. It shows one write at a time, oldest first, with how many wait: the Program (for a workbench file, the file) and the port that ask, and for a fetch the origin, the method, the path, the query, the **whole** body (as text when it is UTF-8, else its size and SHA-256), then every header the Program set and the name of the secret sent (never a value). The body comes ahead of the headers so that a long list cannot push a short body out of sight. The path, each query name and value and each header value are quoted, so that a space at an end shows. A tool call shows the server, the tool and the whole input written out over lines, as it is sent; a read nothing vouches for has the warning *The Program says this tool only reads. The tool’s server does not say so.* A request of a kind it does not know is shown as its canonical JSON (its destination's limit left out), and each `Bytes` in it as a body is.
  - **A character that would read differently from what is sent** is shown as its code point in `⟨ ⟩`: controls; every space but U+0020; format, bidirectional and invisible characters and variation selectors; private-use and noncharacter code points; U+16FE4, U+1D159 and U+FFFC, which draw nothing; and the marks that draw over the character before them, U+0334 to U+0338 and U+20D0 to U+20FF. Ordinary accents are left as they are. A body with right-to-left text is shown a second time in the order it is sent.
  - **What there is to read is always said:** above the box that scrolls, and always in sight, a line says what the request holds in all (`30 headers and a body of 27 bytes`), and while the box holds more than it shows, *There is more below: scroll to read all of it*, until the end has been in view. The box's scrollbar is drawn where the browser lets a page say so.
  - **The buttons** are *Send*, *Don't send* (Escape too; Enter is none's default), *Send all to `<destination>` until the run ends* and *Send none until the run ends*. They take no press in the first half second a write is shown. A destination is the kind of request and the endpoint without its limit (origin, auth, secret name), or the tool (its server, name and effect). A write joins the line of those shown once its key ([host.page-fetch]), or its server's listing, is there, so it may be shown after one pushed later that needed neither. A tool's *Send none* holds for its later calls too, a read the server has since vouched for among them; *Send all* changes nothing for a read that goes unasked. *Send all* and *Send none* end with any new text, a new run, a state that starts over ([host.outcome]) and a recovery.
  - **Only a person's press in the page answers it.** No verb of the page's agent, book link, Program gesture or message from a view does.
  - A no is `.refused(why: .declined)`, logged as any outcome, so it replays. The request performed on a yes is the one shown.
  - A held write stays through an edit the run takes in place and while the run is scrubbed back (a yes then performs it at once, and its outcome waits as any does). A branch from before it, an edit that starts its state over, or a new run takes it off the dialog unperformed, and it is never answered; so too a request that still waits for the store or a listing.
  - A write equal to one an earlier run or state of the file handed over says it was already sent until the person has said yes to an equal one in this run and state, and *Send all* does not cover it. After that yes it is an ordinary write, so a Program that polls by `post` is not asked for ever. It is judged when the write is about to be shown or let through by *Send all*, not when it was pushed.
- **[host.save]** `Save` gives a file to the person. `name` has its extension and no `/`, `\` or control character; a name that breaks that is `.failed`, and nothing is offered. Places: the browser's downloads on a plain page; in a Claude artifact, the `downloads` capability, which asks the person each time (the probe measured 2 to 3 s with the click), so `.declined` is common there; headless, the `--out <dir>` folder (without it, a save is listed and not written, and is `.done`). In the page, `media` picks the download's class (HTML, text, ZIP or bytes), the extension is what the system opens it by, and an extension the artifact refuses is offered again zipped. The place's refusal `declined` is `.declined`, `too_large` is `.tooLarge`, and any other word is `.failed` with that word.

## Pictures: `Decode` and `Encode`

**[host.picture]** A `Picture` is `{ width, height, rgba }`: rows of pixels, top row first, four bytes a pixel (red, green, blue, alpha, not premultiplied), so `rgba.count` is `width * height * 4`. It has the shape of the `png` package's `Image` and what `view`'s `image(w, h, rgba)` takes. It may sit in the state; `persist` refuses it, as any `Bytes`.

**[host.decode]** `Decode { blob, fit }` answers `.done(request, picture)`; `Encode { picture, format, quality }` answers `.done(request, bytes)`, the content of a file, ready for a `Save`. Neither costs the step any budget; reading the pixels in a Bench loop does (a call's budget is 10,000,000 steps and a `for` pass is one: a loop over every pixel with an inner `for` over the three color channels costs 4 steps a pixel and fits 2.5 megapixels; with the channels written out it costs 1 and fits about 10; a helper called per pixel adds a step a pixel. Measured by `wb bench run scripts/interp-speed/invert-<loop|flat>.bench invert '[<pixels>]' --stats`, [the README](../scripts/interp-speed/README.md); tree and `--engine c` agree), so ask for the size wanted.

- **Formats.** PNG and JPEG, both ways, in every place that offers `host.image`; the bytes' content says which, not a name or `media`. A browser may read more (WebP, say); elsewhere any other content is `.failed` with a reason.
- **`fit`** above 0 scales the picture down, keeping its shape, until its longer side is at most `fit`; 0, or a picture already inside it, keeps its size. Each side is the nearest whole number, at least 1.
- **A camera's orientation** (EXIF) is applied to a JPEG, so `width` and `height` are as a person sees the photo.
- **`quality`** (1 to 100) is read for `.jpeg` alone. A JPEG keeps no alpha: a clear pixel is written as over black.
- **A file that breaks a codec** is `.failed`, in headless `wb` too.
- **Limit.** A picture of more than 2^26 pixels (about 67 megapixels), encoded or a `Decode`'s source, is `.refused(why: .tooLarge)`. What is answered is one blob besides, at most 128 MiB (`[host.blob-cap]`): a `Decode`'s pixels at the size `fit` gives (32 megapixels; a larger source that `fit` shrinks is `.done`), and an `Encode`'s file. An `Encode` whose `rgba` is not `width * height * 4` bytes is `.failed`.
- **Not the same pixels everywhere.** A decoded picture is logged, so a replay reads the log and decodes nothing; two places may still decode one file differently (a JPEG's rounding; a color profile, which a browser applies and headless `wb` does not; the resampling of `fit`). In a browser a partly transparent pixel passes through a canvas, which keeps colors premultiplied: opaque pixels are exact, and the clearer a pixel the more its color is rounded, both ways.
- **Who does it.** A page: the browser (`createImageBitmap`, `OffscreenCanvas`). Headless `wb run` and `wb play`: pure-Rust codecs in `wb` (`png`, `zune-jpeg`, `jpeg-encoder`), in no wasm core and no export. The headless page the in-page agent runs has none, so it answers `.refused(why: .notOffered)` and says so in a note.

## Calling out: `Fetch`

**[host.fetch]** A `Fetch` is a request like any other (`[host.effect]`): a step pushes it on an event output, and its `Fetched` outcome arrives later as a logged input.

```
let <api>: Endpoint = Endpoint(origin: "https://<origin>", auth: .bearer(key: Secret(name: "<name>")))

fn step(st: inout <State>, p: <B>, <asks>: inout [Fetch max <n>], <answers>: [Fetched max <m>]) {
  <asks>.push(Fetch(to: <api>, method: .<method>, path: "<path>", query: [.(name: "<name>", value: "<value>")], tag: "<purpose>"))
  <asks>.push(<api>.get("<path>", "<purpose>"))
  for <a> in <answers> {
    match <a> {
      .done(request, response) => …        // response.status, response.headers, response.body
      .refused(request, why) => …
      .failed(request, why) => …
    }
  }
}
```

- **A status is data**: a response of any status is `.done`; read `response.status`. `.failed` is a request no place may perform ([host.fetch-request]) or an attempt that went wrong.
- `response.body` is a `Blob` (`[host.blob-read]`); a body past one blob's cap is `.refused(why: .tooLarge)` (`[host.blob-cap]`).
- `path`, `query`, `headers`, `body` and `tag` may be computed while the Program plays. `tag` is the Program's own, to tell outcomes apart.
- **A plain page calls out** ([host.page-fetch]), and headless `wb run --live <origin>` ([host.live]). Without `--live`, `wb run` answers from `respond` or a response file ([host.responses]). An artifact refuses `.notOffered`, so no write is held for the person there ([host.approval]).

**[host.destination]** Where a request may go is a constant. An `Endpoint`, a `Secret`, a `Model` ([host.model]) and a `Tool` ([host.tool]) are made by build-time code alone (A070): a top-level `let`, `check`, `describe` and the functions only they call, never `step`, a view or anything they call. A builder field's default is such code too, so put the `Endpoint` in a top-level `let` and use its name as the default. `step` reads the `let`. So what a Program can reach is read from its build: `wb check` prints, on each workbench that fetches, `host.net.call <origin>` for every `Endpoint` among the built constants, used or not, followed by `secret <name>` when it is sent one and `in header <header>` when that is not `Authorization: Bearer` (`--json`: `scopes`, by workbench; an endpoint with no auth is its origin's text, another is `{origin, secret?, header?, limit?}`). A limit is printed after those, as `, at most <n> an hour`, `, at most <n> a day` or `, at most <n> an hour and <m> a day`.

**A run is locked to the endpoints of the Program as it was opened**, each whole but its limit (origin, auth kind, header, secret name): that list. **The list covers** an endpoint, a model or a tool equal to one it holds in all but `limit` whose limit is no tighter, window by window. So an edit that adds or lowers a limit asks nothing, and one that raises or removes a limit is held on the card, which says the limit it had and the one it asks for. An `Endpoint` may be computed from a `param` or chosen at build time, and nothing that rebuilds the constants while the run plays (a slider, a param wire, an edit of the text) adds to the list or alters it. An edit that starts a new run of the same file in the same session is held to the first run's list as well. **The list lives with the run's log** (its start entry), so a recovered run has it too; a log that names no list recovers to none. **A person widens it:** in the page, an edit that names a destination the run may not call is held on the card ([host.refuse-up-front]), which lists it, while the run keeps its last text; *Run anyway* makes the new text's list the run's. Each file's list is kept outside the worker, an empty one too, a workbench's as well as a Program's. Headless there is nobody to ask: run the file again. A request whose `to` none of them covers is `.failed` and not performed: that holds too for one a function kept in a builder's field makes while the Program plays, or one a changed store file holds. An endpoint no build of the Program made shows neither its origin nor its secret's name: its `to` is written, in the outcome's `request`, the rows and the record, as `Endpoint(origin: "", auth: .none)`.

**[host.limit]** A destination (an `Endpoint`, a `Model` or a `Tool`) takes at most `limit.perHour` requests in an hour and `limit.perDay` in a day; `none` is no limit. A request past either is `.refused(why: .limited)` at once: never queued, never a trap.

```
let <api>: Endpoint = Endpoint(origin: "https://<origin>", limit: .(perHour: <n>, perDay: <m>))
let <ai>: Model = Model(limit: .(perHour: <n>))
```

- **A Program that asks again on `.limited`** is held as any that answers the run's own answers with a request ([host.outcome]).
- **A limit below 1** stops the Program, as a bad `Endpoint` does ([host.endpoint]).
- **Both windows roll**, counted in whole minutes of the run's wall clock (headless: the simulated one, which `now` moves). A request is let go once 60, or 1440, whole minutes follow its own, so no span that long holds more than the limit. A clock set back moves later counts to now: it frees nothing, and blocks nothing for longer than the window. A clock set forward lets go as time passing would. A place that denies the Program `host.date` still counts by the real one.
- **The count is the file's and the destination's**, the limit left out: changing a limit empties nothing, and two constants that differ only in `limit` share one count, each held to its own. Every request to a destination is counted, one with no limit too.
- **What counts** is a request that is about to be performed: the limit is the last thing asked of it. In order: a request a lost worker may have performed, one the place denies, a write held back as already sent (headless; where a person is asked it goes on, and is counted), one no place may perform, one this place does not offer, then for a write the store's confirmation of the kept values ([host.effect-when]), then the limit, then whoever performs it. One stopped before the limit is not counted (a write whose store failed, or that a new run left waiting), and neither is one refused `.limited`. Check and count are one act, so writes the store releases together cannot pass one limit.
- **Nothing in the page resets it**: an edit, a restart, a lost worker or a new run a person starts leaves it, kept outside the run's worker as the writes are ([host.outcome]). **Closing the page forgets it**, and so does a restart of the editor core.

**[host.secret]** A secret is a name, never a value: `Secret(name: "<name>")`, 1 to 64 letters, digits, `_` or `-`. It goes in an endpoint's `auth:`, written there or in a top-level `let` of its own. Code may read the name; no Bench expression, record or output holds the value. **The person gives the value, and says which one origin it may be sent to**, since the Program writes both the name and the origin ([host.live], [host.live-models] and [host.page-fetch] alone read one). Never write a key as text: a header or a body is logged as it is.

**[host.endpoint]** `origin` is `https://<host>` or `https://<host>:<port>`, lowercase, with no path, user or trailing `/`, and with the scheme's own port left out. `http` is for `localhost`, `127.0.0.1` and `[::1]` alone. `auth` is `.none`, `.bearer(key: <secret>)` (`Authorization: Bearer <value>`) or `.header(name: "<header>", key: <secret>)`. A constant that breaks this or has a limit below 1 ([host.limit]), or a `Secret` whose name is none, stops the Program: `wb check` refuses the file, and a run does not open (N022). The message names the `let` and its line, and repeats no value, since it may be a pasted key.

**[host.fetch-request]** A request a place may not perform is `.failed` with words, and performs nothing:

- `path` starts with exactly one `/` and has no `\`, `?`, `#` or control character; a `%` starts two hex digits. The query goes in `query`. No segment is `.` or `..`, `%2e` in any case standing for a dot: a browser resolves them before it sends, so `/a/../admin` would be asked as `/admin`.
- A header's name is an HTTP token, and its value is visible ASCII characters, spaces and tabs: no line break, control character or character past ASCII, which a browser and `curl` send as different bytes. The words name the header. The host's own are refused: `Authorization`, `Connection`, `Content-Length`, `Cookie`, `Cookie2`, `Expect`, `Forwarded`, `Host`, `Keep-Alive`, `Origin`, `Referer`, `TE`, `Trailer`, `Transfer-Encoding`, `Upgrade`, `X-HTTP-Method`, `X-HTTP-Method-Override`, `X-Method-Override`, `X-Original-URL`, `X-Original-URI`, `X-Original-Host`, `X-Rewrite-URL`, `X-Rewrite-URI`, `X-Override-URL`, `X-Host`, `X-HTTP-Host-Override`, `X-Backend-Host`, `Accept-Encoding` (a compressed reply could not be searched for a secret) (in any case, and with `_` for `-`), any `Proxy-`, `Sec-` or `X-Forwarded-` name, and the header the endpoint's `auth` fills. An endpoint with an `auth` takes no `Range` and no `If-Range`: part of an echoed secret would pass the search.
- A `.get` or a `.head` has no body.

**[host.response-headers]** `response.headers` holds, lowercased and in order, at most 32 of: `cache-control`, `content-length`, `content-type`, `date`, `etag`, `last-modified`, `location`, `retry-after`, and the names the request's `want` asks for. Never a credential (`authorization`, `cookie`, `proxy-authorization`, `proxy-authenticate`, `set-cookie`, `set-cookie2`), nor the header the endpoint's `auth` fills.

**[host.live]** `wb run <file> --live <origin>` performs the Program's fetches to `<origin>` for real. The flag repeats, and there is no word for all origins: a Program edited to call one more does not reach it until the person names it. A workbench's fetches too.

- **Order.** A request is answered by a queued `respond`; else, for a live origin, by the network; else by a row of `--responses`; else `.notOffered`. `--deny host.net.call` wins over `--live`.
- **A write needs a `--policy` row** ([host.policy]): with no file, or no row that allows it, a write to a live origin is `.refused(why: .declined)`, and a note gives the row that would allow it.
- **The store first.** With `--store`, the kept values are in the file, and the file synced to the disk, before a write leaves; a file that cannot be written makes the write `.failed`, unperformed ([host.effect-when]).
- **The opening.** What the Program asked for as the run opened waits for the script's first line, or for its end where it has none, `--diagnostics` or `--layouts` before it or not: a `respond` there answers it.
- **At most 100 requests** are handed to `curl` in one run, reads and writes, over the opening, every command and the script's end; `--live-most <n>` (1 or more, with `--live`) changes it. Past it a request is `.refused(why: .limited)`, nothing leaves, and one note says so. A request that was never handed to `curl` (declined, a store that failed, a `respond`) does not count. That refusal is one of the run's own ([host.outcome]), so a Program that asks again with it comes to rest; at the script's end what waits is left, and the run fails saying how many.
- **The clock** starts at the real time (offset 0), unless `--now` says otherwise. A request takes no T.
- **Secrets.** The settings are `$XDG_CONFIG_HOME/wb/settings.json`, else `~/.config/wb/settings.json`, or the file `--settings <file>` names: `{"secrets": {"<name>": {"origin": "https://<origin>", "env": "<VARIABLE>"}}, "models": {…}, "servers": {…}}` (`models`: [host.live-models]; `servers`: [host.live-tools]). The file holds no value, and a key it does not know refuses it. A value is 8 to 8,192 visible ASCII characters.
- **A script line that fails** (one that does not parse, a `respond` to a port that is none, any command that acts and fails; not an `expect`) ends what is sent: from there on a live request is `.refused(why: .notOffered)`, and a note says so. At a terminal each line stands alone.
- **Refused before anything runs**, by exit code: an origin that is none, or `--settings` without `--live` (2); an origin the Program has no endpoint for; settings that do not read; for a live origin's secret, no entry, an entry for another origin, or a variable that holds no value (4); no `curl` (5). `curl` is looked for in the absolute folders of `PATH` alone, never the folder `wb` runs in by an empty or relative entry, and run by its whole path. A message names the secret, the origin and the variable, never a value.
- **The request** is the judged one: the origin, the path and query percent-encoded, the Program's headers, the endpoint's `auth`, `user-agent: wb/<version>` unless the Program sets one, `accept: */*` where the Program sets no `accept`, and `accept-encoding: identity` where the endpoint has an `auth`. The system's `curl` sends it as a child process (`curl -q -K -`, its config on stdin): no file of the person's configures it, no value is in its command line, and of the environment it gets `PATH`, `HOME`, the `https`, `all` and `no` proxy variables and the certificate ones. An `http` origin goes to no proxy. Certificates are always checked.
- **No redirect is followed**: a 3xx is `.done` with its `location`, and a Program that wants it asks again.
- **Limits:** 30 s to connect, 120 s for a fetch, 256 KiB of URL and headers (past it `.refused(why: .tooLarge)`), one blob of response body ([host.blob-cap]).

| What happened | Outcome |
|---|---|
| a response, whatever its status | `.done` |
| a host not found, a connection or a TLS handshake that failed | `.failed`; nothing was sent |
| a time limit, a broken or empty reply, a reply that is not HTTP, any other failure | `.failed`; for a write, `; it may have been done` |
| a body past the limit | a read: `.refused(why: .tooLarge)`; a write: `.failed`, saying that it may have been done |
| the value of a secret anywhere in the response's headers or body | `.failed(why: "the response held the secret")`, for a write with `; it was sent`; nothing of the response is kept |
| a body with a `content-encoding` other than `identity`, from an endpoint with an `auth` | `.failed`, as it cannot be searched, for a write with `; it was sent`; nothing of the response is kept |

The words are the kit's own: what `curl` or a server says is never in them. **The search is for the value whole, as it is**: a server that sends it back encoded, compressed or in part is not caught. A run's record is as without `--live`: a replay calls nobody, and a recorded live run is a response file.

**[host.live-models]** `wb run <file> --live models` asks the Program's models for real, beside any `--live <origin>`. It names no origin: the person's settings ([host.live]) say under `models` where a model is served, `{"models": {"<key>": {"api": "<chat or messages>", "url": "<base>", "model": "<the provider's name>", "secret": "<name>"}}}`. A key is `fast`, `balanced`, `best`, or a model's name as a `prefer` holds it. `url` is the base with its version; its origin follows [host.endpoint], and its path has no `?`, `#` or `\`. `chat` (Chat Completions) adds `/chat/completions`, `messages` (Anthropic's) adds `/messages`. `model` may be left out where the key is the provider's name, never in a tier's row. `secret` is left out for a server that wants no key; its `secrets` entry names `url`'s origin, and no other is sent it.

- **Order.** An ask is answered by a queued `respond`; else by the row the `Model`'s `prefer` names; else by the row of its tier. No row of `--responses` is reached. `--deny host.model` wins, and then no model needs a row.
- **Fallback.** The tier's row is asked after the preferred one only where the preferred model is known not to have answered (nothing was sent, or 404), and never for `fallback: .refuse`. Each fallback leaves a note naming the row and why. A connect that times out is a time limit, not nothing sent. Every other failure is the ask's own outcome. `answer.by` is `.preferred` only where the preferred row answered.
- **Counts.** Each request handed to `curl` counts toward `--live-most`, one that finds no server included, a fallback's too (where the most is reached between the two, the ask is `.refused(why: .limited)`); the `Model`'s `limit` counts the ask once. An ask is a read and needs no `--policy` row. The opening, a failed script line, `--settings`, `--live-most` and the real clock are as in [host.live], and no redirect is followed.
- **Refused before anything runs** (exit 4): a `Model` none of whose rows can be used, with the row to add (`fallback: .refuse` needs its `prefer`'s row, and one that searches has none); a Program with no `Model`; settings that do not read; for a row the run can reach, a secret that does not bind. A `prefer` with no row and `fallback: .tier` starts, with a note.
- **The request** is a POST with `Authorization: Bearer` where the row has a secret, and `anthropic-version: 2026-10-21` for `messages`. `system`, and for `.json` the instruction to reply with one JSON value, go as a `system` turn (`chat`) or the `system` member (`messages`). Neighboring turns of one speaker are joined by a blank line, and a list from `.assistant` is led as in [host.ask]. `messages` asks for at most 16,000 output tokens; `chat` sends no limit. No sampling, reasoning, format or streaming setting is sent. An ask that searches is `.refused(why: .notOffered)`.
- **The answer** is the reply's text parts, never its reasoning: a leading `<think>` block that closes is left out. Where the server does not give the reasoning apart (a field or a block of its own), a leading block that never closes is left out of a reply that was cut short, and kept in one that ended of itself; and `chat` leaves out all up to the first line that is `</think>` alone, where no block opens before it (`messages` does not). A server whose prompt opens the block, and that gives nothing apart, sends reasoning cut short with no tag at all: turn its reasoning parser on, or it is the answer (`truncated: true`). 600 s for an answer, 4 MiB of reply. Ollama drops the oldest turns past its context window without saying so, and its `/v1` cannot set the window.
- **Outcomes:** a model that would not is `.failed(why: "the model declined to answer")`; 413, and 400 with a context-exceeded code, `.refused(why: .tooLarge)`; 429 `.refused(why: .limited)`; 401 and 403 `.failed`, naming the row; 404, once no fallback is left, `.failed`, no such model. Any other status, or an error inside a 200, is `.failed` with the status and the provider's code where it is a short word. A secret anywhere in the reply fails it, as for a fetch. The provider's own sentence is never repeated.

**[host.live-tools]** `wb run <file> --live server:<name>` calls the tools of the server `<name>` for real, beside any origin and `models`. The flag repeats, and there is no word for all servers. `<name>` is what a `Tool`'s `server:` says. The person's settings ([host.live]) say under `servers` where each one is:

```
"servers": {
  "<name>": {"command": ["<program>", "<argument>"], "env": ["<VARIABLE>"]},
  "<other>": {"url": "https://<host>/<path>", "secret": "<name>"}
}
```

**A settings file names programs that `wb` runs: use only one you wrote or have read.** A row has `command` or `url`, never both, and a key it does not know refuses the file.

- **`command`** runs with no shell, in the person's home folder, never the workbench's. The program is an absolute path, or a name looked up in the absolute folders of `PATH`.
- **`env`** names the person's variables that the server is given. Each is a secret: 8 to 8,192 visible ASCII characters, searched for in every reply of the run. Beside them it gets `PATH` (absolute folders), `HOME`, `USER`, `LOGNAME`, `SHELL`, `TERM`, `LANG`, `LC_ALL`, `TMPDIR` and the proxy and certificate variables; never a variable that holds a secret of the settings, or one another row names, unless its own row names it. Another row naming one of those listed here takes it from none.
- **`url`** follows a model row's ([host.live-models]): `http` is for this machine alone. `secret` is sent as `Authorization: Bearer`, to its own origin alone, by the rules of [host.secret]. No other header carries a key, and no one is signed in (no OAuth).
- **Order.** A call is answered by a queued `respond`; else, for a live server, by the server; else by a row of `--responses`; else `.notOffered`. `--deny host.tool` wins, and then no server is started or reached.
- **Before the run opens** each named server is started or reached and its tools are listed. This stops the run (exit 4): a server the Program has no `Tool` of, or with no row; a variable or a secret that does not bind; a tool of the Program's that the server does not list. A server that does not start, answer or read exits 5.
- **A `.reads` goes unasked only where that listing has `readOnlyHint: true`** for the tool. Else it is a write from the first look: it needs a `--policy` row, the note saying that the Program calls it a read and the server does not; it waits for the store as any write does ([host.effect-when]), leaves in the order pushed among writes, and is not repeated by a run an edit starts; and its reply is read as a write's. A queued `respond` still answers it, as nobody is then called.
- **As for a fetch** ([host.live]): a write needs a `--policy` row and the kept values in the store; the opening waits for the script's first line; nothing is sent after a script line fails; each call counts toward `--live-most` (starting and listing do not); a replay starts and calls nobody; a run's record is a response file.
- **Limits:** 60 s to start and list, 120 s for a call, 4 MiB for one line or reply, 1 MiB of text in a result.
- **A local server** is one child for the run. It is ended by closing its input, waiting 2 s and killing it. Only the child itself is ended: a process that a package runner or a shell started for it, and that ignores its closed input, survives. Its stderr is dropped, so where it does not start, run its command by hand. One that ends during the run is not started again.
- **A remote server** that keeps its event stream open ends at the time limit, and one that closes it before the answer is not asked to resume. Its session, where it gave one, is ended with the run. A legacy server that answers 404, or 400 with an error under no id, has dropped the session: the call is `.failed`, and the next one opens another.
- **An interrupted `wb`** (Ctrl-C, a signal) runs nothing on the way out: no remote session is ended, and a local server is left to end by itself as its input closes.
- **Which MCP:** 2026-07-28, else one with `initialize` (2025-11-25, 2025-06-18, 2025-03-26).

| What happened | Outcome |
|---|---|
| a result | `.done` |
| the tool's own error | `.failed(why: "the tool failed: …")` |
| a result that asks for more input | `.failed`: the tool wants input that this place cannot give |
| the JSON-RPC error -32021 (the tool needs a capability `wb` does not have) | the same words; for a write, `; it may have been done` |
| any other JSON-RPC error | `.failed` with its code; for a write, `; it may have been done` |
| over 1 MiB of text, or a reply past 4 MiB | a read: `.refused(why: .tooLarge)`; a write: `.failed`, may have been done |
| 401, 403 | `.failed`, naming the server |
| 429 | `.refused(why: .limited)` |
| nothing was sent (no connection, a server that had ended) | `.failed`, saying so |
| any other status, a time limit, a broken or unreadable reply | `.failed`; for a write, may have been done |
| a secret's value in the reply, raw or in a text of it once decoded | `.failed(why: "the response held the secret")`, for a write with `; it was sent` |

A server's words are never repeated, but for a tool's own error. A *write* is a tool that says `.writes`, or a `.reads` the server does not vouch for.

**[host.page-fetch]** A plain page performs a `Fetch`, a workbench part's too: the browser sends it. **It calls the origins of the Program as it was opened** ([host.destination]), with no further grant. A write is held for the person ([host.approval]), and `?deny=host.net.call` takes fetches away. An artifact calls nothing.

- **A key is asked for by its request**, the first time one to an endpoint with an `auth` is about to go: before the store, the limit and the approval. The dialog is the page's, over everything, and names the file, the secret and the origin; no agent verb, book link, view or message opens, fills or presses it, and no key pressed in it reaches the Program or the kit. A value is 8 to 8,192 visible ASCII characters, spaces around it cut.
  - The dialog has the focus, not its field; a write's dialog that opens beneath takes it from neither. Once the last key asked for is answered, the focus is back where it was, or on a write's dialog that is open.
  - Neither its buttons nor Escape answer it in its first half second; a browser that closes it then has it shown again. For half a second after it goes, a press that begins or a click lands nowhere (a release does), so a double click on its button presses nothing beneath.
- **It is held under the file, the origin and the secret's name, in the page alone**: not stored, not in the record, a log, a saved page or a message, and gone when the page is closed. Another file is asked again; a person opening a file (a Preset, by its button or a book link, too) forgets the keys of its name, and a restart of the editor core forgets every key.
- ***Not now*** makes that request, and later ones that need the key, `.refused(why: .declined)`, until a new run starts; after the first it is an answer of the run's own ([host.outcome]).
- **A 401** to a request that carried the key drops it, and the next request asks again, saying the server refused the last one.
- **The request** is the judged one: the URL, the Program's headers, the endpoint's `auth` and the body, with no cookie, stored login or referrer, and no cache. The browser adds its own, and its `User-Agent` goes whatever the Program set. **Any other header the browser would drop or change, or a URL it would read another way, stops the request**: `.failed`, naming it, and nothing is sent. It is sent once, and nothing is retried.
- **No redirect is followed**, and a browser does not say where one leads: `.failed`.
- **No readable reply** (no such host, no connection, a refused certificate, or a server that does not let a page call it) is `.failed`. **A write may have reached the server all the same**: a browser sends a POST with no header of its own before it knows whether the page may read the answer.
- **Limits:** 120 s for a fetch, one blob of response body ([host.blob-cap]). Of a response's headers, the page has only those the server lets a page read.
- **A response that holds a key's value** is `.failed`, and nothing of it is kept.
- **For a write**, `.failed` after it may have left says `it was sent` or `it may have been done`; a body past the limit is `.failed` there, `.refused(why: .tooLarge)` for a read.

## Asking a model: `Ask`

**[host.model]** A `Model` says which model an ask goes to: a `tier` (`.fast`, `.balanced` or `.best`), whether it may `search`, the name of a model it prefers (`prefer`), what happens where that one cannot be reached (`fallback`), and how many asks it takes (`limit`, [host.limit]). It is a destination, as an `Endpoint` is ([host.destination]): made at build time, listed by `wb check` as `host.model <tier>`, `host.model <tier>, preferring <name>` or `host.model <name> only` (`.refuse`), with ` with search` after it when it searches (then its limit, `host.model fast, at most 20 an hour`; `--json`: `scopes`, `{tier, search, prefer?, fallback?, limit?}`, the two together), and the run is locked to the models it opened with. An edit that names another, a higher tier, another `prefer` or `fallback`, `search: true` or a looser limit included, is held on the card (WB009).

- **`prefer` is a model's name and nothing else**: 1 to 200 visible ASCII characters, and none of `fast`, `balanced` and `best`. No origin, key or protocol is in a Program's text, so no Program chooses where a person's words are sent.
- **`fallback: .tier`**, the default: where the preferred model cannot be reached, the place's own model for `tier` answers, and `answer.by` says so. **`fallback: .refuse`**: nobody else is asked, for what may be sent to the preferred model alone. It needs a `prefer`. A `Model` that breaks either rule stops the Program (N022).

**[host.ask]** An `Ask` is a request like any other (`[host.effect]`): a step pushes it on an event output, and its `Answered` outcome arrives later as a logged input.

```
let <ai>: Model = Model(tier: .<tier>, search: <bool>)

fn step(st: inout <State>, p: <B>, <asks>: inout [Ask max <n>], <answers>: [Answered max <m>]) {
  <asks>.push(Ask(to: <ai>, system: "<how to answer>", messages: [.(from: .user, text: <words>)], format: .<text or json>, tag: "<purpose>"))
  for <a> in <answers> {
    match <a> {
      .done(request, answer) => …        // answer.text, answer.truncated, answer.tier, answer.by
      .refused(request, why) => …
      .failed(request, why) => …
    }
  }
}
```

- **The turns** are `messages`, oldest first, the last from `.user`: a Program that holds a conversation keeps them in its state and sends them all. `system` says how to answer. A `push` past 32 traps: before each one, `if <turns>.count == 32 { <turns>.removeFirst() }`, so the last pushed, from `.user`, stays last.
- **The answer**: `text`; `truncated`, the model was cut short; `tier`, the one that answered, which a place may lower; `model`, its name where the place says it, else empty; `tokensIn` and `tokensOut` where the place gives them; `sources`, at most 16 pages a searching model read, which are outside text; `by`, `.preferred` where the `Model`'s `prefer` answered and `.tier` where the model for its tier did. `tier` is the one asked for where the preferred model answered. What a place says past these (a seventeenth source, a token count past `int`) is left out.
- **`format: .json`** asks for one JSON value, and `answer.text` is that value's text when the reply holds one: the whole reply; else from its first `{` or `[` to its last `}` or `]`, unless its one code fence holds a value those are inside; else what that fence holds. Otherwise it is the reply as it came, so the Program's own parse fails as a value.
- **An ask is limited as a fetch is** ([host.limit]), a workbench part's too; the place is never told the limit.
- **An ask is a read.** It waits for no store (`[host.effect-when]`) and asks for no approval, and it goes again when an edit restarts the run. One still unanswered when a worker is lost is `.failed(why: "interrupted")` in the recovered run and is not asked again by it: as for a `Fetch`, the side that performs remembers it, outside the run's worker, before it asks ([host.outcome]). **A workbench's run is not recovered**: the lost run's ask is never answered, and the new run starts over and asks again what it pushes, held to the run's list, which is kept outside the worker.
- **An edit does not spend the person's usage twice.** An artifact can keep a viewer's answer. A new ask is sent with `cache: {gcTime: 3600000, refresh: true}`: it always asks, and stores. An ask equal in every field to one an earlier run of the file made since a person last started one (an edit restarted the run, or a lost workbench run started over) is sent with `cache: {gcTime: 3600000}`, so the stored answer comes back; a state that starts over counts as a restart ([host.outcome]). Equal asks pushed at one instant after it all take the stored answer, and one pushed at a later instant asks afresh, however many came before the restart. No ask is held back. A searching ask is always sent with `cache: false`.
- **An ask no place may perform** is `.failed` with words: a `to` that is not on the run's list, no messages, a last message not from `.user`, or a message that is empty or only white space. More than 256 KiB of text in `system` and `messages` together is `.refused(why: .tooLarge)`.
- **A model never calls a tool.** The Program is the loop, and an answer is data it reads.
- **Where it is asked.** In a Claude artifact, the page calls `claude.use("sample")` for each ask and passes it no tools. Headless `wb run` answers from `respond` or a response file ([host.responses]), or with `--live models` asks the person's models ([host.live-models]). A plain page offers no model ([host.refuse-up-front]) and refuses `.notOffered`. **An artifact names no model**: an ask of a `Model` with a `prefer` goes to `sample` as any other and is answered `by: .tier`, and one with `fallback: .refuse` is `.refused(why: .notOffered)`, neither sent nor counted against its limit.
- **What `sample` is given.** `sample` has no system role, so `system` and, for `.json`, the instruction to reply with one JSON value lead as `user` turns; with neither, a list that starts from `.assistant` is led by a user turn saying earlier messages were left out. The tier is `quick`, `default` or `complex` for `fast`, `balanced` or `best`, and a searching model adds `webSearch: true`. The call has no time limit, since the first one may wait for the person's consent. Do not count on that prompt: the first live run (2026-12-22, the page's owner) showed none, so a `limit` ([host.limit]) is what holds a loop.
- **What it says.** An answer's `tier` is the one `sample` says it applied, else the one asked; `model` is empty and tokens are absent. `not_granted` is `.refused(why: .declined)`; `sampling_disabled`, `not_declared`, `capability_disabled`, `capability_removed`, no `sample` from the host within 10 seconds, and a `search` where `limits()` offers no `webSearch` are `.refused(why: .notOffered)`; `prompt_too_large` is `.refused(why: .tooLarge)`; `rate_limited` is `.refused(why: .limited)`; any other code is `.failed` with that word. Partial text is not kept, and nothing is retried.

## Calling a tool: `Invoke`

A tool is something a server offers by name: it takes a JSON object and answers with texts. What the server is, and how a place reaches it, is the place's business. **Built:** the types, the checks, the run, headless `wb run` (simulated, or for real: [host.live-tools]), `wb check` and the call from a Claude artifact. A plain page calls no tool.

**[host.tool]** A `Tool` names one tool of one server. `server` is the name the place knows the tool's server by. `name` is the tool's own. `effect` says whether the call changes something: `.reads` or `.writes`. A `Tool` that gives no `effect` is one that writes. It is a destination, as an `Endpoint` and a `Model` are ([host.destination]): made at build time, on the run's list, and counted against its `limit` ([host.limit]).

```
let <tool>: Tool = Tool(server: "<server>", name: "<name>")
let <other>: Tool = Tool(server: "<server>", name: "<name>", effect: .reads, limit: .(perHour: <n>))
```

- **What no Program may hold** (N022, and `wb check` refuses the file): a `server` that is empty, over 100 characters, or has a control character or a space at an end; a `name` that is not 1 to 128 letters, digits, `_`, `.` or `-`; a limit below 1. The message repeats no value.
- **`wb check`** prints `host.tool <server>/<name>` (a character in the server's name that would not be seen is written as `⟨U+…⟩`; `--json` keeps the name), then ` that writes` or ` that reads`, then the limit, for every `Tool` among the built constants, used or not. `--json` has `{server, tool, effect, limit?}` under `scopes`.
- **The card.** An edit that adds a tool, changes a tool's `effect` or loosens its limit is held (WB009), as for any destination.

**[host.invoke]** An `Invoke` is a request like any other ([host.effect]).

```
fn step(st: inout <State>, p: <B>, <calls>: inout [Invoke max <n>], <answers>: [Invoked max <m>]) {
  <calls>.push(Invoke(to: <tool>, input: <json>, tag: "<purpose>"))
  for <a> in <answers> {
    match <a> {
      .done(request, result) => …        // result.texts, result.left
      .refused(request, why) => …
      .failed(request, why) => …
    }
  }
}
```

- **`input` is one JSON object.** What a place sends, and shows a person, is the value the core read, written again by the core. So a text that writing again would change the meaning of is `.failed` and not sent: one that is no object, that has a key twice in one object, or that has a number which would not come back the same (a long id written as a number; give it as a string). More than 256 KiB is `.refused(why: .tooLarge)`. Where a brace stands in a Bench string, write `\{` and `\}`.
- **`result.texts`** is what the tool answered, in order. A tool may answer in several texts, one for each item, so loop over them. There are at most 64, and `result.left` counts what is not there. All of it is outside text.
- **A tool that writes goes the way of a write** ([host.effect-when], [host.approval], [host.outcome]). `.failed` can mean that it was done: do not take it for a no.
- **`.reads` is the Program's word, and the tool's server must agree.** A page asks what the server lists before anything is shown. A `.reads` call goes unasked only where the server itself says the tool only reads (`readOnlyHint: true`); otherwise it is held for the person like a write ([host.approval]), and its reply is read as a write's. That hint is the server's own claim and nobody checks it. A listing that proves a read is kept until the run ends; any other is asked for again. Calls to one server wait for one listing and go on in the order pushed. Headless `wb run --live server:<name>` asks the listing too ([host.live-tools]). Without it there is no server to ask, and `wb run` takes the Program's word, so a page may ask where `wb run` did not.
- **A place with no tools** is `.refused(why: .notOffered)`, with no dialog.
- **A call no place may perform** is `.failed` with words: a `to` that is not on the run's list, or a bad `input`.
- **A workbench file may call a tool.** A workbench's run is not recovered ([host.outcome]).
- **No tool is offered to a model.** The Program is the loop ([host.ask]).

**In a Claude artifact.** This paragraph is true only there. A server is one of the viewer's connectors. `wb bundle` prints what the page must declare, as `"mcp": {"servers": [{"server": "<server>", "tools": ["<name>"]}]}` in its `artifact declaration:` line: each server and tool once, sorted, from the `Tool` constants of every bundled Program that calls a tool. A tool no page may call (one of `artifacts_data`) is left out, with a line that says so, and a page left with none declares no `mcp`. The connector is asked first: its listing comes before any dialog, and one of Claude's own servers, or `artifacts_data` (the page's own store, which asks nobody), is `.refused(why: .notOffered)`. The viewer may see the kit's dialog and then Claude's own for the same call, and a first read may show both. A tool the page's declaration lacks (`not_in_manifest`) cannot be told apart from the viewer's no: both are `.refused(why: .declined)`.

| What the connector says | Outcome |
|---|---|
| no `mcp`, or it is not granted, disabled or blocked | `.refused(why: .notOffered)` |
| `not_in_manifest`, `consent_required`, `approval_required`, `cancelled` | `.refused(why: .declined)` |
| `rate_limited` | `.refused(why: .limited)` |
| sign in again, not connected, not found, more than one | `.failed`, in words naming the connector |
| the tool's own error | `.failed(why: "the tool failed: …")` |
| an answer over 1 MiB of text | a read: `.refused(why: .tooLarge)`; a write: `.failed` |
| any other code, or an answer that does not read | `.failed`; for a write it says that it may have been done |

A *write* here is a tool that says `.writes`, or a `.reads` the connector does not vouch for.

## The run's first step: `Started`

**[host.started]** A `step` that takes `<s>: [Started max 1]` gets one `Started` at the run's first instant, with no person doing anything; a `.demand` clock has that instant at 0 for it. It is an event input, taken once (A072 otherwise), and the run alone gives it: a Control on it is refused (A086), and so is a wire into it, a page wire too (S112). It is logged, so a replay reads it. It arrives exactly once: a recovery whose log holds none gives it after the replay, and an edit that adds it to a run that has had no instant yet gives it at the edit's. A run that has had its first instant gets none from an edit. The `persist` values are already in the state (`[host.persist]`): the start order is the kept values, then `Started`. An interrupted outcome comes later, after a recovery's replay (`[host.outcome]`). In a workbench each part that takes it gets its own, which is not in the composed record: a replay of the workbench gives it again.

## Refusing up front, and the headless defaults

**[host.refuse-up-front]** Before a run starts, a place compares the Program's set with what it offers. **A missing call refuses the run** (N026: the page says which capability, and where it is offered); the editor and the checker still work. No capability of stage 2 is a call, so today the rule has no case. **A missing input or effect does not**: the page lists it with *Run anyway*, and then a `.file` Control is disabled, requests are refused `.notOffered`, `persist` keeps nothing, and the wall clock is a fixed date. So a Program always handles `.refused`. **Built:** the decision (`wb_host::Offers::decide`), N026 at a run's start (`RunOptions::offers`), and in the page the Timeline pane's card with *Run anyway* (`WB009`; a page tells the core its place, a published artifact or a plain page, and `?deny=<capability>` takes a capability away to see the offline behavior; a name that is none is refused with the known names, as `--deny` refuses it; every new text is judged, an edit that newly uses a missing input or effect, or that names a destination the run may not call, a limit raised or removed included ([host.destination]), is held while the run keeps its last text). No capability of stage 2 is a call, so N026 is tested with a test table; a capability's own offline behavior is its leaf's (the card lists what the Program gets, `Def::without`).

**[host.headless]** **Headless (`wb run`, `wb play`, an agent's checks), every capability is simulated, with fixed defaults**, so a run is a pure function of its arguments. The verbs below vary them:

| Capability | Headless default |
|---|---|
| `host.file.pick` | no file is given until `pick` or `drop` gives one |
| `host.date` | `2026-01-01T12:00:00Z`, offset 0, advancing with T; `now` moves it |
| `host.store` | nothing kept; `--store <file>` reads and writes the kept values |
| `host.file.save` | `.done`, the file written into `--out <dir>` when given; `respond` and `--deny` vary it. `--out` writes each save under its name: the first replaces a file of that name from before the run; a second save of one name within the run is numbered (`report-2.csv`, then `report-3.csv`), skipping any number the run has used, so a run's own output is never lost; the run's output then says where the numbered file landed (`wrote files/report-2.csv for "report.csv"`) |
| `host.image` | `.done`, the work done by `wb`'s own codecs; `respond` and `--deny` vary it |
| `host.net.call` | `.refused(why: .notOffered)`; `respond` or `--responses` answers ([host.responses]), for the network and the person both; `--live` calls the origins it names ([host.live]); `--policy` declines the writes it does not allow ([host.policy]); `--deny` refuses whatever they say |
| `host.model` | `.refused(why: .notOffered)`; `respond` or `--responses` answers, a canned answer being by the `Model`'s `prefer` where it has one ([host.responses]); `--live models` asks the person's models ([host.live-models]); `--deny` refuses whatever they say |
| `host.tool` | `.refused(why: .notOffered)`; `respond` or `--responses` answers ([host.responses]); `--live server:<name>` calls that server's tools ([host.live-tools]); `--policy` declines the writes it does not allow ([host.policy]); `--deny` refuses whatever they say |

The defaults live in the core (`wb_host::Settings`), so `wb run` and tests share them. Built: the fixed clock, `--now` and the `now` verb, and `--deny`; each other capability's leaf adds its simulator. The headless clock starts at `2026-01-01T12:00:00Z` (or `--now`), in a zone, and reads that plus T from then on, so a run is the same however the clock is chunked. Headless never holds a run for *Run anyway* (nobody to ask): a missing input or effect is noted (`WB009`) and the run goes on without it. Fetches made as `wb run` opens a run (on `Started`) are answered at the first command that is neither `respond` nor `names`, so both can answer them. One command answers at most 64 saves and picture requests, and apart from them 64 fetches, asks and tool calls; those past them are answered by the next. When the script ends, all that still waits is answered then, however long the queue (an `end of script` block), before the exit code is chosen. A round that brings new requests is followed by another, so a Program that asks again with every answer is left after a few rounds (or 20,000 new requests), and the run fails saying how many were unanswered. `wb play` and `wb bench play` perform no request, and say so in a `note:` when a run pushed one.

**[host.responses]** `wb run <file> --responses <responses.json>` answers fetches, asks and tool calls from a JSON array of rows:

```
[
  {"request": "fetch", "to": "<origin>", "method": "<method>", "path": "<path>", "tag": "<purpose>",
   "outcome": "done", "status": <n>, "headers": {"<name>": "<value>"}, "body": "<file>"},
  {"request": "fetch", "outcome": "refused", "why": "<notOffered, declined, tooLarge or limited>"},
  {"request": "fetch", "outcome": "failed", "why": "<words>"},
  {"request": "ask", "tier": "<fast, balanced or best>", "contains": "<words>", "tag": "<purpose>",
   "outcome": "done", "text": "<answer>", "truncated": <bool>, "by": "<tier or preferred>", "model": "<name>"},
  {"request": "invoke", "server": "<server>", "tool": "<name>", "contains": "<words>", "tag": "<purpose>",
   "outcome": "done", "result": <JSON>}
]
```

- A fetch to an origin `--live` names takes no row, nor does any ask under `--live models` or a call to a server `--live` names: they are performed ([host.live], [host.live-models], [host.live-tools]).
- A request takes the first unused row of its kind that matches it, and uses it up. `to`, `method`, `path` and `tag` are what a fetch row matches, each optional; the query is not matched. An ask row matches `tier`, `contains` (words in `system` or in any message) and `tag`, each optional.
- An ask row with `done` needs `text`; `truncated` is `false` when left out. The tier that answers is the one asked for, and `format: .json` reads the value out of `text` ([host.ask]). `by` left out is `preferred` for a `Model` with a `prefer` and `tier` for any other; `model` left out is the `prefer` name where `preferred` answers, else empty. A `respond` on an ask's port takes the same two. An effect line shows a `Model`'s `prefer` and `fallback`, and an answer's `by`, where they are not the default. Refused and failed rows are as a fetch's.
- An invoke row matches `server`, `tool`, `contains` (words in `input`, as the Program wrote it) and `tag`, each optional. A `done` row needs exactly one of `result` (one JSON value, which is one text: a string as it is, anything else as JSON), `results` (an array, a text each) or `body` (a file's text, found as a fetch row's `body`). A tool's own error is a `failed` row. A long id is safe in a row as a string; a `result` with a number that would be rounded is refused (give it as a string).
- `status` (100 to 599) goes with `done` and is needed there; `body` is a file beside the response file, or a path from its folder, and is empty when left out. `headers` pass [host.response-headers].
- A request no row matches is `.refused(why: .notOffered)`, listed at the end, and the run exits 1. A file that does not read (a key a row does not have, a body file that is not there) exits 4 before anything runs.
- A run record is a response file too: each fetch, ask and tool call gets the outcome the record holds for an equal request, once. A field of a request that has a default may be left out of the record: it equals its default.
- A `respond` queued for the port is used before a row.
- A request past its destination's limit is `.refused(why: .limited)` before either, and uses no `respond` up ([host.limit]). It uses up the first unused equal row of a record whose outcome is `limited`, so a record of a run that met its limit answers the same script again. Where the run's limit does not refuse, such a row answers as any other (a place's `rate_limited`).
- A record's request is compared without its destination's `limit`, so it serves after a limit is added or changed.
- A response stands for the network **and** the person: `outcome=refused why=declined` plays a no ([host.approval]).

**[host.policy]** `wb run <file> --policy <policy.json>` plays a place with nobody to ask.

```
{"allow": [
  {"request": "fetch", "to": "<origin>", "method": "<method>", "path": "<path>"},
  {"request": "invoke", "server": "<server>", "tool": "<name>"}
]}
```

- A write no row allows is `.refused(why: .declined)`, even where a row of `--responses` or a queued `respond` would answer it (neither is used up), and a `note` lists it; the exit code is not changed by it. A write a row allows is answered as without the flag. A read is not judged. Where a server is live, a `.reads` it does not vouch for is a write here, except that a queued `respond` answers it ([host.live-tools]).
- A fetch row needs `to`; `method` (`get`, `head`, `post`, `put`, `patch`, `delete`) and `path` narrow it and match whole. An invoke row needs both `server` and `tool`. **The query, the headers, the body, the endpoint's secret and a call's `input` are not matched.**
- An unknown key, a `to` that is no origin, or a file that does not read exits 4 before anything runs.
- Without `--policy`, the responses answer every write, but a write to a live origin or a live server is declined ([host.live], [host.live-tools]).

### The places

What each place does with each capability, from [the artifact probe](../project/2026-12-09-artifact-host-probe-findings.md) (Safari 27.2 and Chromium 159, in and out of an artifact). A Claude artifact's installed desktop app is not a place to design for (Ben, 2026-12-09).

| Capability | Plain page | Claude artifact | Headless `wb run` |
|---|---|---|---|
| `host.file.pick` | the browser's file input and drop (22 MB read in about 14 ms) | the same; nothing artifact-specific | `pick`, `drop` |
| `host.date` | the browser's clock and zone, read with `Date.now()` and the zone's offset before each job, frame and event (`web/host.js`, `live_wall`) | the same | `--now`, `now` |
| `host.store` | the browser's storage | the `db` capability, per person | `--store` |
| `host.file.save` | a download | the `downloads` capability | `--out` |
| `host.image` | the browser's codecs | the same; nothing artifact-specific | `wb`'s codecs |
| `host.net.call` | the browser's `fetch` ([host.page-fetch]) | not offered: `.notOffered` | `respond`, `--responses`, `--live` |
| `host.model` | not offered: `.notOffered` | the `sample` capability, on the viewer's account | `respond`, `--responses` |
| `host.tool` | not offered: `.notOffered` | the viewer's connectors (`mcp`) | `respond`, `--responses`, `--live` |

## `wb run`'s host verbs

`wb run <file.bench>` opens a Program with no browser and runs commands from stdin, one a line: `[@<T>] <verb> <arg>=<value> …` (a value with a space is double-quoted). `wb run --help` has the rest of the grammar. Each verb ships with the capability it serves: no capability without its simulator. The two general verbs, `control name=<c> <field>=<value> …` (plays a `.record` Control's fields) and `expect state=<path> value=<v>` (compares a state field), are leaf `LT9DZh`'s and are not specified here.

| Verb | Arguments | Does | Leaf |
|---|---|---|---|
| `pick` (built) | `input=<control>` `path=<file>` (several: `path=<file>,<file>`; a comma in a name is written `\,`); `media=<type>` | plays the `.file` Control as if the person picked the file(s): one `File` record each, `name` the file's name, `media` from `media=` (what a place would report) or else the extension, `blob` its bytes. Held to the Control's `accept` and `multiple`: a file they refuse is an error, and nothing is played. | `ksOMyy` |
| `drop` (built) | an element (`el=<view>/<key>`, `label=…` or `view=<view> at=<x>,<y>`, as `press` takes); `path=<file>` (as `pick` takes, `\,` for a comma in a name); `media=<type>` | drops the file(s) on the element; it, or an element around it, must carry `drop: drop(<control>)` (the generated form's file row does), and the Control's rules hold as for `pick`. `names` lists the elements that take a drop | `ksOMyy` |
| `now` | `at=<yyyy>-<mm>-<dd>T<hh>:<mm>:<ss><zone>` (`Z` or `±<hh>:<mm>`) | sets the wall clock: from this instant, `WallTime` is `at` plus the T that has passed since, in `at`'s zone. It changes no state by itself; the next step reads it. The run logs the move (a drift past a second, or a new zone), so a record replays it; it prints `wall <instant>`. **Built**; a place that denies `host.date` ignores it and says so in a note | `KgLeO2` |
| `respond` | `to=<port>` (an event output of `step`); `outcome=done\|refused\|failed`; with `refused`, `why=notOffered\|declined\|tooLarge\|limited`; with `failed`, `why="<text>"`; with `done` on a `Fetch` port, `status=<n>` (200 when left out), `body=<file>`; with `done` on an `Ask` port, `text="<answer>"`, `truncated=true`, `by=<tier or preferred>`, `model=<name>` ([host.responses]); with `done` on an `Invoke` port, `text="<answer>"` (one text) | (**built**) sets how the host answers the **next** request on `<port>` (`<part>.<port>` in a workbench file). Answers queue up: two `respond` lines answer the next two requests. A request with no answer queued gets the default | `w84dDN` |

| Flag | Does | Leaf |
|---|---|---|
| `--store <file>` | the kept `persist` values ([host.store-places]). Run twice with the same file to reopen the Program the next day. **Built** (`wb run --help`) | `4xbe9f` |
| `--responses <file>` | the answers to fetches, asks and tool calls ([host.responses]). **Built** (`wb run --help`) | `wKkFqm` |
| `--policy <file>` | the writes a place with nobody to ask allows ([host.policy]). **Built** (`wb run --help`) | `ShfozL` |
| `--live <origin>`, `--live models`, `--live server:<name>` | fetches to `<origin>` are performed ([host.live]), the models are asked ([host.live-models]) or the server's tools are called ([host.live-tools]); repeatable. **Built** (`wb run --help`) | `NOtoh0` |
| `--live-most <n>` | the most requests one run sends for real, 100 without it ([host.live]). **Built** (`wb run --help`) | `NOtoh0` |
| `--settings <file>` | the settings `--live` reads secrets' places, models and servers from ([host.live]). **Built** (`wb run --help`) | `NOtoh0` |
| `--out <dir>` | where `Save` writes its files. Without it, a save is listed and not written. **Built** (`wb run --help`) | `w84dDN` |
| `--now <iso>` | the wall clock at the start, as `now at=`. **Built** (`wb run --help`) | `KgLeO2` |
| `--deny <capability>` | the place does not offer the capability, for the whole run: `pick` and `drop` are refused, requests get `.refused(why: .notOffered)`, `persist` keeps nothing, the wall clock stays at its default; repeatable. **Built** (`wb run --help`) | `vjP0RS` |

**What a command prints.** Beside today's rows (`text`, `out`, `view`, `diag`, …), the host adds four, each line starting with its kind so a script can grep it (the leaf of its capability adds each):

```
  input <port> <record as Bench text>                 a File played, an outcome arrived
  effect <port> <request as Bench text>               a request the step pushed, performed after the instant
  store <field> = <value as JSON>                      a persist field kept
  wall <yyyy>-<mm>-<dd>T<hh>:<mm>:<ss><zone>           the wall clock `now` set (built); the clock a step read, when it moved, is not printed yet
```

**`expect` subjects.** Beside today's (`text=`, `value=`, `has=`, `lacks=`, `above=`, `below=`, `changed=`), `expect` takes three more:

| Subject | Is | Leaf |
|---|---|---|
| `store=<field>` | the value the store keeps for `<field>` | `4xbe9f` |
| `effect=<port>` | the requests pushed on `<port>` since the last `expect` of it, as text, one a line; `value=<n>` compares their count | `w84dDN` |
| `saved=<name>` | the file a `Save` wrote, by its name; `has=` searches its text, `value=<n>` compares its size in bytes | `w84dDN` |

A script's shape: `now at=<date>T<time>Z`, then `pick input=<control> path=<fixture file>`, `expect text=<part> has="<words>"`, `respond to=<port> outcome=failed why="<text>"`, `expect store=<field> value=<json>`; run it with `wb run <program>.bench --store <file> --out <dir> < <program>.wbrun`, and again with the same `--store` and a later `now` to see what a person finds the next day.

## The rules and their codes

**[host.rules]** Each rule, and what refuses or checks it. **A-codes** are the checker's (`wb check`, registered in `crates/bench-check/src/codes.rs`), **N-codes** the run's, **run** is a behavior with no refusal. Registered codes are listed in `wb help codes`; the draft's `HD<nn>` names, which the paper dogfood used, are the second column's.

| Rule | What | Draft | Code | Built by |
|---|---|---|---|---|
| [host.by-use] | the capability set is what the Program uses; nothing declares it | | `wb check` prints it | `vjP0RS` |
| [host.persist] | `persist` only on the state record's own fields | HD01 | A092 | `4xbe9f` |
| [host.keep] | `keep` only on the state record's own fields, not `out`, not with `persist` | (new) | A092, A094 | `LOhQVB` |
| [host.keep] | `keep` fields cross a rebuild that runs `init` | | run | `LOhQVB` |
| [host.persist] | a `persist` field holds no `Blob`, function or `Node` | HD02 | A093 | `4xbe9f` |
| [host.persist] | a `persist` field is not an `out` field | HD03 | A094 | `4xbe9f` |
| [host.date] | at most one `WallTime` in `step`, never `inout` | HD04 | A095 | `KgLeO2` |
| [host.file-control] | a `.file` Control plays `<input>: [File max <n>]`; it takes `accept`, `multiple`, `perFrame`, `latency`, no `to:` or `shows:` | HD05 | A096 | `ksOMyy` |
| [host.gestures] | `on: pick(<input>)` and `drop: drop(<input>)` name a `.file` Control | HD06 | A097 | `ksOMyy` |
| [host.outcome-needed] | a request output has its outcome input | HD07 | A098 | `w84dDN` |
| [host.outcome-needed] | a request is never an input, an outcome never an output | HD08 | A099 | `w84dDN` |
| [host.blob] | code never makes a `Blob` | HD09 | A100 | `ksOMyy` |
| [host.persist-size] | the persist fields' bounded size is within the cap | (new) | A101 | `4xbe9f` |
| [host.refuse-up-front] | a missing call refuses the run, the capability named | (new) | N026 | `vjP0RS` |
| [host.outcome-port] | a shared `.done` of outcome inputs is accepted (A072 lifted) | | run | `w84dDN` |
| [host.date-log], [host.outcome] | what is logged: inputs at their stamp (a `File`'s bytes by hash), the wall clock once plus drift, the kept values at the start, every outcome | | run | `KgLeO2`, `4xbe9f`, `w84dDN` |
| [host.effect-when] | effects after the instant commits, in push order; none on a trap, none on replay, never undone by a rewind | | run | `w84dDN` |
| [host.approval] | a write waits for the person's yes to that request, in the host's dialog | (new) | run | `ShfozL` |
| [host.policy] | with nobody to ask, a file says which writes are sent | (new) | run | `ShfozL` |
| [host.persist-rewind] | a scrub writes nothing; a branch keeps its own values | | run | `4xbe9f` |
| [host.persist-read] | only a field the log says was read is written | | run | `zPxHfW` |
| [host.refused] | a refusal is a value, never a trap | | run | `w84dDN` |
| [host.destination], [host.model], [host.tool] | an `Endpoint`, a `Secret`, a `Model` or a `Tool` is made by build-time code alone | (new) | A070 | `wKkFqm` |
| [host.destination] | the run's list takes a limit lowered and no limit raised or removed | (new) | run | `ShfozL` |
| [host.limit] | a request past a destination's limit is `.refused(why: .limited)`; a limit below 1 stops the Program | (new) | run, N022 | `ShfozL` |
| [host.started] | `Started` is taken at most once, as an event input, and no Control or wire gives it | (new) | A072, A086, S112 | `wKkFqm` |
| [host.endpoint], [host.fetch-request] | what a place may perform; anything else is `.failed` | (new) | run | `wKkFqm` |
| [host.ask] | what a place may perform; a model not on the run's list is never asked | (new) | run | `RlpcJ2` |
| [host.tool] | a `Tool` no Program may hold stops the Program | (new) | N022 | `R58u7u` |
| [host.invoke] | what a place may perform; a tool not on the run's list is never called | (new) | run | `R58u7u` |
| [host.fetch], [host.secret], [host.response-headers], [host.responses] | a fetch and its simulator; a secret is a name | (new) | run | `wKkFqm` |
| [host.picture], [host.decode] | pictures are decoded and encoded by the place, as requests; the outcome is logged | (new) | run | `qT2QV1` |

Three refusals have no code of their own here. A `.file` Control given `max:` is the ordinary refusal of a label a Control kind lacks. `file <c>: Bytes` with a path outside the Program's folder (the draft's HD10) is A061 and one that names no file A060, both built (MODULES.md `[file.bytes]`, `[file.constant]`). A verb that names a Control or port the Program lacks is `wb run`'s own error, in leaf `LT9DZh`'s and each verb's leaf.

## Where the draft's parts went

Every rule id of the draft, and where it is now.

| Draft id | Now |
|---|---|
| `[host.by-use]`, `[host.kinds]`, `[host.file-control]`, `[host.gestures]`, `[host.blob]`, `[host.blob-read]`, `[host.blob-cap]`, `[host.date]`, `[host.date-log]`, `[host.persist]`, `[host.persist-rewind]`, `[host.effect]`, `[host.effect-when]`, `[host.outcome]`, `[host.outcome-port]`, `[host.outcome-needed]`, `[host.refused]`, `[host.save]`, `[host.refuse-up-front]`, `[host.headless]`, `[host.rules]` | kept, above (`[host.file-control]` without `max`; `[host.outcome-port]` routes by port) |
| `[host.bytes]` | LANGUAGE.md `[decide.bytes-accessors]` (the accessors, `Bytes(count: <n>)`, `fill`, `copy`); the draft's `setBytes` is that page's `copy(from:, at:)` |
| `[host.i64]` | LANGUAGE.md `[num.wide]` |
| `[host.file-bytes]` | MODULES.md `[file.bytes]` |
| `[host.image-node]` | VIEWS.md `[node.reserved]` (the `image` node, built by leaf `PicRC4`) |
| `[host.decode]`, `[host.picture]` | kept, above, built after stage 2 (leaf `qT2QV1`). The paper dogfood's change 5 (pixels answered as a `Blob`) is not taken: a `Picture`'s `rgba` is `Bytes`. The `png` kit package stays: it is exact on every target and needs no host |
| `[host.call]`, `lower`, `upper`, `host.text` | **cut to stage 5**, with the text calls (regex, Unicode; the case-mapping-as-a-core-function option is weighed there) |
| HD01 to HD09 | A092 to A100, above |
| HD10 | A060 and A061, built |

## Not in stage 2

Live resources (a stream, a device, a socket) and their handles; live network requests (`Fetch` is simulated: "Calling out"); MIDI out; text calls (stage 5); the `csv` and `json` packages are Bench, not host; a picked file kept across visits; a `max` on `.file` (the Program checks `size`).
