# The `host` package: a draft

**A draft for a paper dogfood. Nothing here is built.** It is how a Bench Program reaches outside itself: a file a person gives it, the wall clock, values kept between visits, and requests the host performs for it. Write your Program as if all of it existed; `check.sh` checks a Program against this draft. The package's text, with a doc comment on every name, is [`host.bench`](host.bench); this page is its rules. `wb run`'s verbs for testing it are [RUN-VERBS.md](RUN-VERBS.md).

Syntax shown as `<name>` is a placeholder (LANGUAGE.md `[guarantee.placeholders]`): take names and numbers from your task, never from a snippet. Rule ids are `[host.<name>]`; a code `HD<nn>` is a refusal `check.sh` reports.

## A Program declares nothing

**[host.by-use]** A Program never says "I use the host". It uses a type of `host` in `step`'s parameters, a `.file` Control, a `persist` field or a call, and the kit derives the set from that, as it finds `t: Time` by its type today. `wb check` prints the set (`uses: <capability>, …`, and so does `check.sh`); each place (the page in a browser, a native app, headless `wb run`) compares it with what it offers before the run starts ([host.refuse-up-front]).

| Capability | A Program uses it by | Kind |
|---|---|---|
| `host.file.pick` | a `.file` Control, its `File` input, `pick` and `drop` | input |
| `host.date` | a `WallTime` parameter of `step` | input |
| `host.store` | a `persist` field of the state | input at the start, kept from the live end |
| `host.file.save` | an event output of `Save` | effect |
| `host.image` | an event output of `Decode` or `Encode` | effect |
| `host.text` | a call of `lower` or `upper` | call |

`use host { <name>, … }` imports the names, as `use view { … }` does; `host` is built in and needs no folder.

## The four kinds

**[host.kinds]** Everything the host does for a Program is one of four kinds:

- **An input** enters the run's log at its instant, as every Control's record does today: a file a person gave, the wall clock, the kept values at the start. A replay reads it from the log.
- **An effect** is a request the Program pushes on an event output. The host performs it after the instant, and its outcome comes back as an input.
- **A resource** is something the host holds that the Program names by a handle. This draft has one, `Blob`: bytes that never change.
- **A call** is a host function that answers at once, mid-step, whose result is logged.

## A file a person gives the Program

**[host.file-control]** A `.file` Control in the `ui` block plays a file into an Event input of `step`, as any Control plays its record:

```
pub ui <B> {
  /// <label>
  control <input> = .file(accept: [<"media/type" or ".ext">, …], max: <bytes>, multiple: <bool>)
}

fn step(st: inout <State>, p: <B>, <input>: [File max <n>]) {
  for <f> in <input> { … <f>.name … <f>.blob … }
}
```

- Every argument is optional: `accept` (media types, `<type>/*`, or extensions; empty takes any file), `max` (the most bytes a file may have; a larger one is refused when picked, and nothing is logged), `multiple` (`false`: one file per pick). `perFrame` and `latency` work as on every Control. A `.file` Control has no `to:` and no `shows:` (HD05).
- Its input is `<input>: [File max <n>]` (or `last <n>`), named as the Control is (HD05). `File` is `{ name, media, blob }` ([`host.bench`](host.bench)).
- The generated `controls` view draws it as a button that opens the place's file picker, with the last file's name beside it; a file dropped on that row is played too.

**[host.gestures]** A view may offer the same Control two more ways, both from the `view` package (`use view { pick, drop, … }`):

- `on: pick(<input>)`: a click on the element opens the picker for the `.file` Control `<input>`.
- `drop: drop(<input>)`: files dropped on the element play into `<input>`, held to its `accept` and `max`. It is its own attribute, so an element may take both: `.(on: pick(<input>), drop: drop(<input>))`.

Each names a `.file` Control of the file (HD06). A browser opens a picker only inside a person's own click, which is why picking is a Control and a gesture, and never something `step` asks for.

## Bytes the host holds: `Blob`

**[host.blob]** A `Blob` is bytes the host holds and that never change: a file's content, today. It is a handle: copying one is free, `==` compares contents (by hash), and it may sit in the state, a record, a port or a map key. Hashing a state that holds a `Blob` reads its 32-byte digest, not its bytes. Code never makes one (`Blob(…)` is HD09).

**[host.blob-read]** Reading it is a pure call, never logged (the hash fixes the content): `<blob>.asBytes()` (all of it, as `Bytes`), `<blob>.window(<from>, <count>)` (part of it; `<from>` is an `i64`), `<blob>.asText()` (`String?`: `none` when it is not UTF-8). `<blob>.size` is its length in bytes, an `i64`. Each read charges memory cells for the `Bytes` or text it makes, as any `Bytes` does ([host.bytes]).

## The wall clock

**[host.date]** `step` takes a parameter of type `WallTime`, at most one and never `inout` (HD04), found by its type as `t: Time` is:

```
fn step(st: inout <State>, p: <B>, <w>: WallTime) {
  let <day> = localDay(<w>)
}
```

- `<w>.epochMs` is milliseconds since 1970-01-01T00:00Z, an `i64`; `<w>.offsetMinutes` is the person's zone's offset from UTC now. `localMs(<w>)` and `localDay(<w>)` turn it into local time and a local day number.
- It is the time **when the step runs**. On a `.demand` clock a step runs only when an input arrives or a param changes, so nothing steps at midnight by itself: a Program that must notice a new day runs on a `.tick(seconds: <n>)` clock, or checks the day whenever it steps.
- It is read only in `step`. A view does not see it: keep what a view shows in the state.
- **[host.date-log]** The run logs the wall clock once, at the start, and again only when it drifts more than a second from start plus T (a laptop slept, a frame ran long). A replay reads those entries, so it sees the same `WallTime` at every step, a year later.

## Values kept between visits: `persist`

**[host.persist]** A field of the state record marked `persist` is kept between visits: closing the page and opening it tomorrow finds it as it was.

```
record <State> {
  persist <field>: <T> = <default>,
  <other>: <T>,
}
```

- **Only on the state record**, the type `init` returns (HD01), and only on its own fields (not inside a record the state holds). Not together with `out` (HD03).
- **Plain data only**: numbers, text, lists, maps, records, enums and unions of those. Not a `Blob` or anything holding one (a `File`, a `Decode`), a function or a `Node` (HD02). Keep what you need of a file (its name, its text, numbers read from it), not the file.
- **At the start**, after `init`, the kept value replaces the field's value; it enters the log as an input, so a replay restores the same. When nothing is kept yet (the first visit, or a place that keeps nothing), the field keeps what `init` gave it. A kept value of another shape than the field's type now (the Program changed) is dropped, with a note.
- **After each step at the live end**, the kit keeps the field's value when it changed (written a moment later, not every step). Nothing is asked and nothing comes back: the Program writes the field and the kit keeps it.
- **[host.persist-rewind]** Scrubbing back writes nothing. Resuming from a moment a person scrubbed back to is a new branch, and it keeps that branch's values from then on.
- One store per Program per place: two Programs never share one. Two copies of one page open at once: the last write wins.

## Requests and their outcomes

**[host.effect]** A request is a record a step pushes on an event output (MODULES.md `[port.event-out]`). Its outcome arrives on an event input of the request's outcome union:

```
fn step(st: inout <State>, p: <B>, <asks>: inout [<Request> max <n>], <answers>: [<Outcome> max <m>]) {
  <asks>.push(<Request>(<field>: <value>, …))
  for <a> in <answers> {
    match <a> {
      .done(request, <result>) => …
      .refused(request, why) => …
      .failed(request, why) => …
    }
  }
}
```

| Request | Outcome | `.done` carries | Capability |
|---|---|---|---|
| `Save { name, media, bytes }` | `Saved` | the request | `host.file.save` |
| `Decode { blob, fit }` | `Decoded` | `picture: Picture` | `host.image` |
| `Encode { picture, format, quality }` | `Encoded` | `bytes: Bytes` | `host.image` |

- **[host.effect-when]** The host performs a step's requests **after the step's instant commits**, in the order pushed. A step that traps performs none. A replay performs none (their outcomes are in the log). **A rewind never undoes one**: a file saved stays saved. Resuming from a scrubbed-back moment performs that branch's requests.
- **[host.outcome]** Each request gets exactly one outcome, on a later instant than its request (at least a millisecond later), and **the outcome carries the request**: compare `request` with what you sent to tell answers apart, with no ids to count. The outcome is a logged input like any other; a large payload (a `Picture`'s bytes) is logged by its hash.
- **[host.outcome-port]** An input of an outcome union is one input, named by its parameter: the host feeds it, never a wire, so `[port.union]`'s one input per case does not apply and two outcome inputs may share `.done`. (`check.sh` shows today's checker's refusal of that as `accepted`.)
- **[host.outcome-needed]** A Program that pushes a request takes its outcome union as an input (HD07): a failure outside the Program is a value it handles. A request type is never an input, and an outcome never an output (HD08).
- **[host.refused]** `.refused(why: <Refusal>)` is the host declining: `.notOffered` (this place has no such capability, or the run was told `deny`), `.declined` (the person said no), `.tooLarge` (past a limit of this place). `.failed(why: <String>)` is the attempt going wrong (bytes that are no picture, a full disk). Neither is a trap.
- **[host.save]** `Save` gives a file to the person: their downloads in a browser, the run's `--out` folder headless. `name` has its extension and no `/` or `\`.
- **[host.decode]** `Decode` reads a picture from a `Blob` (PNG everywhere; JPEG, GIF and WebP where the place has them) into a `Picture`: `width`, `height`, and `rgba` (four bytes a pixel, rows from the top). `fit` above 0 scales it down so its longer side is at most `fit` pixels. `Encode` writes a `Picture` as PNG or JPEG bytes, ready for a `Save`.
- **[host.picture]** `Picture.rgba.count` is `width * height * 4`.

## Calls

**[host.call]** A call is a host function that answers mid-step, as any function does: `lower(<s>)` and `upper(<s>)` (Unicode case mapping, the same for every language). Its result is logged, keyed by the call and its arguments, so a replay reads the log and never asks the host; the same call with the same arguments costs one log entry however often it runs. (Calls of text functions are a later stage; these two are here so the kind is on paper.)

## Outside the package: the core and `view`

These are not in `host`: the core gains them for every Program.

**[host.bytes]** **`Bytes` is packed** (a byte costs a byte, not a list item), and its memory cells are charged one per 16 bytes. New, on any `Bytes`:

| Call | Gives |
|---|---|
| `Bytes(count: <n>)` | `<n>` zero bytes |
| `<b>.u16le(<at>)`, `<b>.u16be(<at>)` | a `u16` from the two bytes at `<at>`, little- or big-endian |
| `i16`, `u32`, `i32` (an `int`), `i64`, `u64`, `f32`, `f64`, each `le` and `be` | the same for that type: `<b>.u32be(<at>)`, `<b>.f32le(<at>)`, … |
| `<b>.setU16le(<at>, <v>)`, `setU32be`, `setF32le`, … (one for each reader) | writes `<v>` at `<at>`, on a `var` or an `inout` place, as `push` changes a list |
| `<b>.fill(<v>, <from>, <to>)` | bytes `<from>` up to `<to>` set to the `u8` `<v>` |
| `<b>.setBytes(<at>, <src>)` | `<src>` written over the bytes from `<at>` |

`<at>` is an `int`; a read or write past the end traps `index`, as `<b>[<i>]` does. `<b>[<i>]`, `<b>[<i>] = <v>`, `count`, `slice` and `+` work as before.

**[host.file-bytes]** **`file <c>: Bytes = "<path>"`** is the bytes of a file beside the Program, read at build time like any `file` constant (MODULES.md `[file.text]`): a file shipped with the Program, where `.file` is a file the person gives. The path stays inside the Program's folder and must exist (HD10). A `file` constant is `Bytes`, never `Blob`.

**[host.i64]** **`i64` and `u64`** join the integer types (`int` stays 32-bit). They follow every integer rule: no mixing without a conversion (`i64(<int>)` is exact; `int(<i64>)` traps `conversion` unless it fits), overflow traps, `+%` wraps, bit operators work. `f64(<i64>)` traps `conversion` unless the value is exact in an `f64` (any whole number up to 2^53 is). The run's JSON writes one as a string past 2^53. A `gpu` function refuses them. `check.sh` reads `i64` as `f64` and `u64` as `u32`, so it cannot catch every mix of the two with each other.

**[host.image-node]** **`image(<width>, <height>, <rgba>, .(<attrs>))`** is a view node of pixels (`use view { image, … }`): `<rgba>` is a `Bytes` of `<width> * <height> * 4` bytes, as `Picture.rgba` is. It is drawn at the attributes' `width` and `height` if given (in the view's units), else one CSS pixel per pixel, scaled without smoothing so pixels stay square. A changed `rgba` redraws it.

## The rules

**[host.rules]** Each rule, and what checks it: `HD<nn>` is `check.sh`'s draft checker, **wb** is today's checker through `check.sh`, **run** is the run (no check on paper).

| Rule | What | Checked |
|---|---|---|
| [host.by-use] | the capability set is what the Program uses; nothing declares it | `check.sh` prints it |
| [host.file-control] | a `.file` Control plays `<input>: [File max <n>]`; it takes `accept`, `max`, `multiple`, `perFrame`, `latency`, no `to:` or `shows:` | HD05 |
| [host.gestures] | `on: pick(<input>)` and `drop: drop(<input>)` name a `.file` Control | HD06 |
| [host.blob] | code never makes a `Blob` | HD09 |
| [host.date] | at most one `WallTime` in `step`, never `inout` | HD04 |
| [host.persist] | `persist` only on the state record's own fields; not with `out` | HD01, HD03 |
| [host.persist] | a `persist` field holds no `Blob`, function or `Node` | HD02 |
| [host.outcome-needed] | a request output has its outcome input; a request is never an input, an outcome never an output | HD07, HD08 |
| [host.file-bytes] | `file <c>: Bytes` names a file inside the folder | HD10 |
| [host.i64], [host.bytes], [host.image-node] | types, conversions, accessors | wb (with the stand-ins) |
| [host.date-log], [host.outcome] | what is logged: inputs at their stamp (a `File`'s bytes by hash), the wall clock once plus drift, the kept values at the start, every outcome, each call's result | run |
| [host.effect-when] | effects after the instant commits, in push order; none on a trap, none on replay, never undone by a rewind | run |
| [host.persist-rewind] | a scrub writes nothing; a branch keeps its own values | run |
| [host.refuse-up-front] | see below | run |
| [host.headless] | see below | run |

**[host.refuse-up-front]** Before a run starts, a place compares the Program's set with what it offers. **A missing call refuses the run** (the page says which capability, and where it is offered); the editor and the checker still work. **A missing input or effect does not**: the page lists it with *Run anyway*, and then a `.file` Control is disabled, requests are refused `.notOffered`, `persist` keeps nothing, and the wall clock is a fixed date. So a Program always handles `.refused`.

**[host.headless]** **Headless (`wb run`, `wb play`, an agent's checks), every capability is simulated, with fixed defaults**, so a run is a pure function of its arguments. [RUN-VERBS.md](RUN-VERBS.md) varies them:

| Capability | Headless default |
|---|---|
| `host.file.pick` | no file is given until `pick` or `drop` gives one |
| `host.date` | `2026-01-01T12:00:00Z`, offset 0, advancing with T; `now` moves it |
| `host.store` | nothing kept; `--store <file>` reads and writes the kept values |
| `host.file.save` | `.done`, the file written into `--out <dir>` when given; `respond` and `deny` vary it |
| `host.image` | PNG decoded and encoded by the kit; any other format `.refused(.notOffered)`; `respond` varies it |
| `host.text` | the kit's case mapping |

## Not in this draft

Live resources (a stream, a device, a socket) and their handles; network requests; MIDI out; text calls beyond `lower` and `upper` (regex, collation); the `date`, `csv` and `json` packages (write what you need in Bench); a picked file kept across visits.
