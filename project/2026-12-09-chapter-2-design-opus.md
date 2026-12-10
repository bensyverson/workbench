# Chapter 2 design, take `opus`: Bench as an application language (2026-12-09)

*2026-12-09, take `opus` for the chapter 2 converge, written to [the brief](2026-12-08-chapter-2-brief.md) independently of the other take. A design doc: nothing here is built, filed or decided. A fact checked in the code or the docs cites its file and line (as of `91f7da80`); a claim marked **(unverified)** was not checked. Inputs: the brief's reading list, [the limits doc](2026-12-08-workbench-limits.md) with its correction, [the foundations](2026-12-04-bench-language-foundations.md) §10 and §11, [the bench-wasm design](2026-12-05-bench-wasm-design.md), the backlog, and the artifact host's own `describe_capabilities` (contract 0.2.109, read 2026-12-08).*

## The recommendation

1. **A capability is kit code behind a typed surface in one built-in package, `use host { … }`.** A Program declares one by using it: a `host` type in a hook's signature (as `t: Time` and `inout Stereo` are found by type today), a Control kind, or a call. The checker derives each language's capability set, so there is no manifest to drift; `wb check` and `wb show` print it, the page shows it, and each place compares it with what it offers. Package code still runs no JavaScript: the providers are the kit's host code (Rust natively and headless, the thin layer's adapters in a browser, C files per OS for an export).
2. **Four kinds, not three.** *Inputs* are logged events and values. *Effects* are event outputs the host performs between instants; their outcomes come back as input events carrying the request. *Resources* are host-owned objects named by opaque handles. *Calls* are synchronous host functions whose results are logged: ruling 4's regex and Unicode cannot be event round trips, so they need a fourth kind.
3. **Refusing up front is hard where a Program has no way to go on, advisory where it does.** A missing call or a resource with no degraded form stops the run before it starts; a missing input or effect shows a card that lists it, with *Run anyway*, because every effect's outcome union already has `.refused` and an input that never arrives reads no records.
4. **Every capability ships with its simulator, or it does not ship.** Headless places default to deterministic fixtures (a fixed date, an empty store, no file picked, every request refused) and take `wb run` commands to vary them, so the agent tests every outcome a Program can see.
5. **Large data**: `Bytes` packed in the interpreters (today it is a list of 16-byte values), cells charged per 16 bytes, byte accessors, `file <c>: Bytes` constants, and a `Blob` handle for host-held immutable payloads, content-hashed once when it arrives, so it adds 32 bytes to a state's hash however large it is.
6. **Handles are copyable ids owned by the run's resource table**: no affine or linear types. This is Bench's existing idiom, "to share something, store an id".
7. **`i64` and `u64` join the integer types**; the JSON form writes them as strings, because the kit's JSON keeps numbers as `f64`.
8. **No catchable traps.** I/O failures are values in every outcome union; checked forms return optionals; a workbench part takes a trap policy.
9. **State is hashed at checkpoints, not every step.** Per-step hashing stays as a run option for the parity tests. A replay then guarantees the same state at every checkpoint and at the end, on any engine and host.
10. **Persistence is `persist` state fields**: restored at the start as a logged input, written by the kit from the live state.
11. **C comes from the LIR, delivered twice**: first as a fourth compiled engine inside `wb` (compiled by the environment's compiler and loaded in-process, under wb-run's engine chain and parity bar), then as `wb export c`, whose boundary is idiomatic C (a header of named structs, `init` and `step`) and whose body is generated and not meant to be edited.
12. **Stages**, after v1 closes: **1** Bytes, pixels and checkpoints (no host contract needed); **2** the host contract, with file in, date and store; **3** the C engine (in parallel from the start); **4** the C export as a command-line tool; **5** text calls; **6** native window and GPU; **7** devices and streams; **8** network. Stage 0 (a paper dogfood of the contract, a LIR-to-C spike, artifact probes) runs during v1's tail, since it touches no shipped code. **Pixels out ships first** because it needs no host contract; **file in is the first capability**.

## Where the brief's premises need adjusting

- **Recoverable errors exist.** `fails`, `try` and `match` are in the language (`kit/bench/LANGUAGE.md:167-197`); only traps are uncatchable (`[fail.no-throw]`, `LANGUAGE.md:195`). The real gaps are failures of I/O as values and what a long-running app does on a trap (§2.5).
- **Assignment already costs no copy.** Values are reference-counted and copied on write in every engine (`[values.copy]`, `LANGUAGE.md:55`; bench-lir's copy-on-write, `crates/bench-lir/README.md:179`). What large bytes cost is elsewhere: the interpreters hold `Bytes` as a `Vec<Val>` of 16-byte values (`crates/bench-rt/src/value.rs:30-31`), a cell per byte, a whole-state hash per step, and reading the state out for checkpoints (§2.2, §3).
- **The three kinds miss one.** Ruling 4 needs a synchronous call whose result is logged (§1.3).
- **MIDI is not a capability port.** It reaches a Program through Controls (`[control.devices]`, `kit/bench/VIEWS.md:256`); `web/devices.js:1-3` forwards raw bytes and the core maps them. That is the right precedent for person-initiated input (file pick becomes a Control kind) but not for program-initiated I/O, which needs effects.
- `WORKBENCH.md` is `kit/bench/WORKBENCH.md`.

## 1. The host interface contract

### 1.1 What a capability is

A capability is a named unit of host access (`host.file.pick`, `host.date`, `host.store`), defined once in the kit as four things:

1. **Its Bench surface**, in the built-in `host` package: records, unions, opaque handle types and call signatures, each with a `///` doc. `host` resolves before any `packages/` folder, as `workbench`, `view`, `shade` and `units` do (`[wb.kit-package]`, `kit/bench/WORKBENCH.md:37`), so one name is reserved, not one per capability.
2. **Its rules**: what is logged, when an effect is performed, which outcomes exist, and what a place without it does.
3. **Its simulator**, in Rust, with fixture commands for `wb run` and flags for `wb play`.
4. **Its providers**, one per place: a thin adapter that performs the access and reports bytes, deciding nothing ("every branch in it is about the browser, never about the workbench", the migration plan's rule for `web/`).

The decisions (the log, the handles, the blob store, refusals) live in one library crate, proposed as `wb-host`, which wb-run, wb-core and wb-commands use. The providers are thin, per the house's library-plus-thin-executable principle.

### 1.2 Declared, typed, versioned

**How a Program declares one.** Options:

| Option | For | Against |
|---|---|---|
| **D1. By use** (recommended): a `host` type in a hook's parameters or a state field, a Control kind, a call reachable from a hook, view or action; the checker derives the set | no new syntax; the precedent is exact (`t: Time` and `rng: inout Rng` are found by type, `[settle.port-names]`, `kit/bench/MODULES.md:579`; `inout Stereo` is already a host resource, `[audio.output]`, `MODULES.md:500`); reachability analysis already exists for `[decide.build-only-code]` (`MODULES.md:598`); cannot drift from the code | the set is not written at the top of the file for a reviewer to see; `wb check` must print it |
| D2. A `uses <capability>` declaration beside the ports | explicit, like an Android manifest | says twice what the types say; a checker rule must hold the two equal |
| D3. A list in `wb-package.json` | readable by tools that do not parse Bench | data beside code, unchecked; a loose module file has no manifest |

**Choose D1.** The set is printed by `wb check` (`uses: host.file.pick, host.date`), by `wb show` per part, in the page's Run pane, and in `wb help` for the language. A workbench's set is the union of its parts'. *What would change it*: blind legs that miss what their package can reach (the paper dogfood asks), or a reviewer's need to grep for network use; then D2, held equal to D1 by the checker.

**Typed.** Every value that crosses is a Bench type from `host`, so the checker, the log's binary form, the JSON form and the composition's shape compare treat it like any port record. Host-typed ports are fed by the host, never by a wire, in chapter 2 (a wire into one is refused); the composer routes them later if a need shows.

**Versioned, twice.**

- **The contract** (the types and rules) is versioned with the kit edition, as the other built-in packages are. Within an edition a type changes only additively (a new field with a default, a new union case a Program's `_` arm absorbs); a breaking change is a new type name. A record names the kit version it ran with, which build keys already do.
- **The provider** (the host's implementation) has its own version, logged at the run's start for every capability the Program uses: `"host.text": "icu 74.2, unicode 15.1"`, `"host.date": "tz 2025b"` **(examples, unverified)**. Ruling 4's host-versioned results are judged against it (§1.3, calls).

### 1.3 The four kinds

Sketches use placeholders; the names in `host` are proposals for the paper dogfood.

**Inputs: logged events and values.**

- *Person-initiated* inputs are Controls and gestures, because a browser opens a file picker only inside the person's own gesture **(unverified for the worker relay; it is why the page must own the picker)**: a new Control kind `.file(accept: [<media>], max: <bytes>)` plays `{ value: File }`, where `record File { name: String, media: String, blob: Blob }`, and a gesture `drop(<input>)` sends the same record from a view element. This is `[control.decl]`'s model (`VIEWS.md:231`) with one more kind in the closed list (`[control.kinds]`, `VIEWS.md:233`).
- *Spontaneous* inputs are event ports of `host` records (a MIDI message, a location fix, a chunk of a stream).
- *Values the host knows* are parameters found by type, as `Time` is: `w: WallTime` gives `w.epochMs: i64` and `w.offsetMinutes: int`. The run logs the wall-clock origin once at the start, and a correction only when it drifts past a second from origin plus T (a resume after a pause, a capped frame); so the date costs one log entry, not one per frame, and a replay reads the same wall time.

Every input is logged at its stamp, as every input is today. A payload over a few kilobytes is a `Blob`: the log holds its content hash, and the record's blob store holds the bytes when the record is portable (§1.7).

**A stream** (ruling 2) is a live resource whose chunks arrive on an event port, each chunk a `Bytes` or a `Blob`. **The port's `max` is the flow control**: the provider keeps at most a window of undelivered chunks (a few times `max`) and pauses a source that can pause (a file read, a socket); a source that cannot pause (a microphone) is declared `last <n>`, which keeps the latest and drops the rest, as `[port.last]` already does (`MODULES.md:294`). The Program writes no credit protocol: what waits past `max` waits, as `[decide.event-overflow]` says (`MODULES.md:603`).

**Effects: event outputs the host performs.**

```
fn step(st: inout <State>, p: <B>, <asks>: inout [<Request> max <n>], <answers>: [<Outcome> max <m>]) { … }
union <Outcome> { done(for: <Request>, <result>: <T>), refused(for: <Request>, why: Refusal), failed(for: <Request>, why: String) }
```

An effect is a record pushed on an event output (`[port.event-out]`, `MODULES.md:300`), which the run already collects with its instant (`crates/wb-run/src/run/instant.rs:216-225`). The host performs the requests after the instant, in order, and stamps each outcome at least a millisecond later, as a delayed wire delivers (`crates/wb-run/README.md:130`). **The outcome carries the request**, so a Program correlates by comparing records and keeps no id counter; a `tag` field is the Program's own if it wants one. Effects are not logged: they follow from the log. A replay performs none; their outcomes come from the log. An effect's outcome union always has `.refused`, so a place that lacks the capability, a declined permission and a quota are one path.

**Resources: host-owned objects named by opaque handles.** A resource has an identity and a lifetime: a stream, a device port, a GPU texture, a socket. (A framebuffer the CPU draws is not one: it is `Bytes` in the state, shown by the `image` node, §2.7; the store is `persist` fields, §2.7.) It is opened by an effect, named by a handle that arrives in the `done` outcome, used by effects that name it and by view nodes, and closed by an effect or by the end of the run. **The run assigns handle ids** (the k-th open is id k), and the provider maps them to its objects, so ids replay on any host. A handle whose resource was closed gets `.refused(.closed)`, never undefined behavior. Two classes:

- **Content resources** (`Blob`): immutable bytes (a picked file, a decoded image, a response body). The handle carries the content's sha256 and length; reading it is a pure call (`<blob>.bytes(<from>, <to>) -> Bytes`, `<blob>.text() -> String?`), because the content never changes. No lifetime: a blob lives while the state or the log names it.
- **Live resources**: the rest, in the run's table, which a checkpoint saves and a rewind restores.

**GPU resources are view-side.** Their contents are rebuilt from the state and never hashed, since a GPU agrees only within a tolerance (`[gpu.agree]`, `MODULES.md:437`); anything the CPU learns from the GPU (a readback) arrives as a logged input. That keeps the replay guarantee whole.

**Calls: synchronous host functions with logged results.** `<s>.upper()`, `<s>.normalized(.nfc)`, `<r>.find(<s>)` on a `Regex` whose pattern literal is checked at build time. A parser cannot wait an instant per match, so these are calls. Each result enters a **results table** in the run, keyed by the hash of (function, provider version, arguments); a replay reads the table first, recomputes on a host whose provider version matches, and reports the record *not portable to this host* when neither holds. Repeated calls with the same arguments cost one entry. This is ruling 4 made cheap enough to use in a loop.

### 1.4 Places: what each offers, and refusing up front

Each place answers an **offer**: the capabilities it provides, each with its provider version and limits. Before a run starts, the core compares the Program's set with the offer:

- **A missing call or resource with no degraded form** (a regex, a file path read in a native tool): the run does not start; the page shows which part needs what and where it is offered ("runs natively or in the installed app"). The editor, the checker and the book still work.
- **A missing input or effect**: a card lists it, with *Run anyway*; inputs never arrive and requests are refused. A GPU `surface` already draws nothing when it cannot (`[gpu.surface-not]`, `VIEWS.md:159`).

Options passed over: every capability hard (a to-do app that keeps prefs would not open where storage is refused, though it works in memory); every capability soft (no place ever refuses, against ruling 1); an author's `optional` mark (a fifth concept, and a Program must handle `.refused` anyway, since permissions can be declined per request). *What would change it*: legs that ship Programs which run anyway and silently do nothing; then the author marks which capabilities are essential.

**The places, for the chapter 2 set** (stage in brackets where the provider comes later):

| Capability (kind) | Claude.ai artifact | Installed artifact (`desktop`) | `file://` | Hosted (https) | Native export (C) | Headless (`wb run`, `wb play`, agent) |
|---|---|---|---|---|---|---|
| `host.file.pick` (input: `.file`, `drop`) | yes: the host's docs say "a picked file needs only `<input type=file>`" (not probed by us) | yes | yes | yes | argv or a dialog [4, 6] | `pick input=<c> path=<f>` |
| `host.file.save` (effect; today's action `.file`) | `downloads` | `desktop` fs **(unverified API)** | link download | link download | writes a path | into `--out <dir>` |
| `host.file.path` (effect: read or write by path, no picker) | refused | `desktop` fs **(unverified)** | refused | refused (File System Access is Chromium-only) | yes | a sandboxed fixture folder |
| `host.date` (input: `WallTime`) | yes | yes | yes | yes | `clock_gettime` and the zone | `--now <iso>`; default a fixed epoch |
| `host.store` (input at start, derived output: `persist`) | `db` per person (`data/users/<id>/`, per its docs) | `db` | `localStorage` | `localStorage` | a file in the app's support folder | `--store <file>`; default empty |
| pixels out (`image` node; not a capability, every display has it) | yes | yes | yes | yes | a window [6]; none in a CLI | a PNG in `shot` |
| `host.gpu` (resource: `surface`, later textures) | WebGL2 | WebGL2 | WebGL2 | WebGL2 | Metal on macOS, OpenGL elsewhere [6] | the CPU twin (exists: `wb gpu --pixel`) |
| MIDI, gamepad (Controls today), MIDI out (effect) | MIDI unprobed in the iframe | **(unverified)** | yes in Chromium; Safari has no Web MIDI **(unverified)** | same | CoreMIDI, ALSA [7] | a log or `control` commands |
| microphone (stream input) | unprobed; `dictation` gives speech as text | **(unverified)** | permission-gated | permission-gated | CoreAudio, ALSA [7] | a fixture file |
| `host.text` (calls) | `Intl`, `RegExp` | same | same | same | ICU on macOS; ICU or PCRE2 on Linux if present [5] | **the risk**: see §1.8 |
| network fetch (effect) | refused: the CSP allows its own origin only (`2026-12-08-claude-ai-probe-findings.md`) | **(unverified)** | CORS-limited | CORS-limited | libcurl or the OS's URL API [8] | `respond url=<u> file=<f>` |
| shared state, other viewers | `room`, `db` shared rows [8] | same | refused | refused (no server) | refused | a fixture of other viewers' events |
| a model (`sample`, effect with logged results) | `sample` | `sample` **(unverified)** | refused | refused | refused | a fixture of answers |

> **Corrected 2026-12-09 by the artifact probe** ([findings](2026-12-09-artifact-host-probe-findings.md)). Claude.ai artifact column: `host.file.pick` is probed, yes in Safari and Chromium (22 MB in about 14 ms; drop too). `host.file.save` is `downloads`, probed (it asks each time, 2 to 3 s). `host.store` is `db` per person, probed: about 300 ms a round trip, a document refused somewhere between 137 KB and 956 KB of JSON, and shared across the person's browsers. MIDI and microphone are **refused**: Chromium's frame policy disables `midi`, `microphone` and `camera`; Safari has no Web MIDI at all and refuses the microphone in the frame; no declarable capability grants them. Installed artifact column: the `desktop` fs API is now known from `desktop.d.ts` (`fs.readFile`, `writeFile` and so on, behind `full-access`, own-organization artifacts only), not yet run; it grants camera and microphone only if the capability list names them, which it does not today. Hosted and `file://` MIDI: Safari has no Web MIDI, confirmed.

### 1.5 Headless simulation

A capability without a simulator does not ship, because the agent and `wb run` are how a Program is tested. Each simulator has three modes: **fixture** (the content is given), **refuse** (`--deny host.<cap>`, so the refused path is tested), and **replay** (from a record). Defaults are deterministic: the date is a fixed epoch, the store is empty, no file is picked, and every request is refused until a fixture answers it. So a headless run is a pure function of its arguments, as a run is of its record. The commands join `wb run`'s grammar (`<verb> <arg>=<value>`, [the `wb run` design](2026-12-08-wb-run-design.md), decision 1): `pick input=<control> path=<file>`, `now at=<iso>`, `respond to=<request> file=<path>`, `deny cap=<name>`; `wb play` takes the same as flags. The in-page agent's world (`wb_core::session::agent_world`) gets the same fixtures, so the agent can try a file it has never been given.

### 1.6 The artifact host, mapped in

The artifact host lists `artifact`, `assets`, `comments`, `db`, `desktop`, `dictation`, `downloads`, `files`, `mcp`, `room`, `sample`, `tts`, `ui` and `user` (`describe_capabilities`, contract 0.2.109). A page must declare each one it uses or it does nothing (the limits doc's correction), so **the published page's declaration is computed from the workbench's capability set** by one function in `wb-host`; v1's leaf `8vGG9N` (declaring `downloads` and `sample`) should be built as that function over a fixed set, so chapter 2 extends it instead of replacing it.

| Artifact capability | Kit capability | Stage |
|---|---|---|
| `downloads` | `host.file.save` | v1, then 2 |
| `db`, per person (`data/users/<id>/`) | `host.store` | 2 |
| `assets` (Editors upload files kept with the artifact, 32 MiB) | keeps a picked file across visits, for Editors | after 2, if asked |
| `desktop` (an installed app: files without a picker, processes, notifications) | a place of its own: `host.file.path` there | after 4 (probe first) |
| `dictation`, `tts` | an input (speech as text), an effect (speak) | 7 |
| `sample`, `mcp` | effects whose results are logged, as calls are | 8 |
| `room`, `db` shared rows, `user` | other viewers' events as logged inputs; identity as an input | 8 |
| `artifact` (publish a new version) | edits saved back as a new version; v1's save-back territory, not a Program capability | — |

### 1.7 What the record holds

The run record (`RunRecord`, `WorkbenchRecord`) gains a `host` header (the capabilities used, each provider's version), a **blob store** (sha256 to bytes), the **results table** of calls, and `hashEvery` (§3). **A record is portable** when every blob and result it names is stored; a record that names a blob it did not keep replays on no host (ruling 5), and says so (a new N code, "not portable: blob <hash> was not kept"). The default keeps blobs up to a total size **(4 MiB proposed; measure)** and a record exported with `--portable` keeps all of them.

### 1.8 Risks, and what would change the contract

- **Text calls on native hosts.** Ruling 4 sends regex and Unicode to the host. A browser has `RegExp` and `Intl`; macOS has ICU but its C headers are not public **(unverified)**, so a provider may need an Objective-C shim over `NSRegularExpression`; Linux has ICU or PCRE2 only if installed; Rust `wb` has neither without a crate or FFI. And the engines differ in *which* match they find (a POSIX engine is leftmost-longest, JavaScript and ICU leftmost-first), so the portable dialect must exclude POSIX providers and be checked at build time. This is a correctness risk, not only a replay one. *What would change it*: if stage 5's probe shows the headless or native gap is large, the case to reopen ruling 4 is a kit regex engine in Bench for a checked portable subset.
- **The results table's size** for heavy text work (a parser calling a regex ten thousand times a step). Content addressing helps only when arguments repeat. Measure on a text leg before freezing.
- **Scope.** The matrix is a dozen capabilities by six places. The rule that keeps it honest: a capability ships with its simulator, its place row and its dogfood, or not at all.
- **Effects and rewinds.** An effect performed live is not undone by a rewind (a file saved stays saved). Rewinds re-perform nothing; resuming from a rewound moment performs that branch's effects. Say so in the guide.

## 2. Language gaps

### 2.1 Opaque host-owned handles

| Option | Verdict |
|---|---|
| **A kit opaque type per kind** (`Blob`, `Image`, `Stream`, `Port`) | **Chosen.** The precedent exists: `Site` and `Rng` are opaque kit types, and `Part`, `In` and `Out` are handles the checker makes (`[settle.kit-types]`, `MODULES.md:573`) |
| A generic `Handle<K>` with a phantom kind | a generic record for one use; Bench has one generic record and keeps it that way (`[gen.functions-only]`) |
| Plain `u32` ids | no type safety; agents would mix a stream's id with a port's |

A handle is copyable, compares with `==`, may be a map key and may sit in the state, a record or a port. It is never constructed by code; it prints as `blob 3f2a91 (12,400 bytes)` in `text`. The binary form gets a schema tag for a handle (its kind, its id, and for a `Blob` its hash), so hashing a state that holds a 40 MB blob reads 32 bytes of it.

### 2.2 Large bytes

The costs, measured or read: the interpreters hold `Bytes` as `List(Rc<Vec<Val>>)` with a 16-byte `Val` per byte (`crates/bench-rt/src/value.rs:30-31`; "`Val` stays 16 bytes", `crates/bench-rt/README.md:68`); each byte is a cell of the 10M-cell budget (`[decide.budgets]`, `LANGUAGE.md:485`), so one 1920×1080 RGBA buffer is 8.3M cells; a compiled state hashes at 7.7 to 7.9 µs per KB, 8.09 ms a step for 1 MB (the backlog's "a compiled step's fixed cost and state hash", 2026-12-08); and data files refuse `Bytes` (`[settle.file-types]`, `MODULES.md:568`). The compiled LIR already packs `Bytes` as a list of `u8` (`crates/bench-lir/README.md:102`).

| Option | Verdict |
|---|---|
| **Packed `Bytes` in bench-rt** (`Val::Bytes(Rc<Vec<u8>>)`), cells charged one per 16 bytes, byte accessors, `file <c>: Bytes` constants, `Blob` for host-held payloads | **Chosen.** 16 times less memory in the interpreters; the codec copies a block with no per-item walk; the cells rule matches what a byte costs. A charge rule changes `[decide.budgets]`, and every engine must count alike (the parity bar holds them) |
| A mutable host buffer outside the state | breaks rewind and replay unless snapshotted, which is the state again |
| A chunked persistent `Bytes` (4 KB chunks, each with a cached digest) | structural sharing and incremental hashing; three engines and a reader seam to change. *What would change it*: a workload that rewrites a few bytes of a multi-megabyte buffer at a high rate and still misses its frame after checkpoint hashing (§3) |

The accessors are core functions on `Bytes`: `Bytes(count: <n>)` (zeroed), `u16le`, `u32le`, `i32le`, `f32le`, `f64le` (and `be`), their setters on a `var`, `fill`, `copy(from:, at:)`. Each traps `index` out of range as a list read does. A packed `[f32]` for audio and GPU buffers is the same change for another item type; it waits for a workload.

### 2.3 Handle lifecycle

| Option | Verdict |
|---|---|
| Affine types (a handle used at most once; closing consumes it) | conflicts with `[values.copy]`; a new checker discipline for a resource the run can own |
| Linear types (must be closed) | the same, plus leak proofs across `match` and failure paths |
| **Copyable ids, the run's resource table owns them** | **Chosen.** A stale handle gets `.refused(.closed)`; the run closes every live resource at its end; a checkpoint saves the table and a rewind restores it; a rebuild that runs `init` again closes the resources the old state named |

This is `[values.share-by-id]` (`LANGUAGE.md:56`) applied to the host. *What would change it*: a real-time export with no run table (the CLAP template, foundations §11's "real-time-safe subset"); then the smaller step is a checker rule that such a target opens its resources in `init` and keeps them for the run, not full linearity.

### 2.4 64-bit integers

`i64` and `u64` beside `u8`…`u32` and `int` (`[types.table]`, `LANGUAGE.md:33-51`); `int` stays 32-bit. They are needed early: the date's epoch milliseconds pass `int`, and money in cents past $21M does (the limits doc). The work, by layer:

- **The IR** gains `IntTy::I64` and `U64` (`crates/bench-ir/src/types.rs:16-22` has five widths; its bounds are `i64`, so `U64`'s needs a wider type).
- **bench-rt** keeps `Val::Int(i64)` and reads a `u64` as its bits, by the checked type, as it already reads widths; `Val` stays 16 bytes.
- **The LIR** already has `I64` (`crates/bench-lir/src/lir.rs:17-22`); overflow traps need a check sequence on wasm, which has no overflow flag (a division-based test for `*`), and `__builtin_*_overflow` or the same test in C.
- **The GPU** refuses them (R002).
- **The JSON form writes 64-bit integers as strings**: the kit's JSON holds numbers as `f64` (`crates/wb-base/src/json.rs:13`), so a timestamp past 2^53 would lose digits in a log.

### 2.5 Recoverable errors

| Option | Verdict |
|---|---|
| Catchable traps (`recover { }`) | breaks `[guarantee.runs]`, the GPU's subset and a real-time target's "a trap cannot stop the host"; rejected |
| **I/O failures as values** | **Chosen.** Every effect's outcome has `.refused` and `.failed`; every call that can fail on its input `fails` (a bad pattern at run time, invalid UTF-8) |
| **Checked forms for every trapping operation** | **Chosen.** `get(<i>)` exists; add the rest where a program would test first (`<a>.addChecked(<b>) -> T?`, `<x>.toIntChecked() -> int?`) |
| **A trap policy per part** | **Chosen.** `.part(<p>, onTrap: .stop \| .restart \| .skip)` in a workbench: `.restart` runs `init` again (persisted fields restore), `.skip` rewinds to before the instant and drops the input that trapped (a branch, logged as one). A native export's platform has the same policy, `.stop` by default, writing the record for a bug report |

A trap already stops a part, not the workbench (`crates/wb-run/README.md:135`), and the page's timeline lets a person rewind and edit; the policy is for runs nobody watches.

### 2.6 Text

Ruling 4 holds: case mapping, normalization, collation, segmentation and regex are **calls** to the host, with logged results (§1.3); number and date formatting by locale are calls too. Everything deterministic is Bench in kit packages: padding, `lines`, a `json` package (a `Json` union, `parse`, `print`), `csv`, and `date` (Gregorian arithmetic in UTC; zone rules come from the host as calls). A typed run-time decoder (`decode<T>`) waits: it needs per-type generated code in C. Today's `[str.not-included]` (`LANGUAGE.md:133`) is rewritten when stage 5 lands.

### 2.7 Also needed

- **Persistence as `persist` fields**: `record <State> { persist <prefs>: <Prefs> = <Prefs>(), … }`. At the start the run applies the stored value as a logged input after `init` (decoded by the state type's schema hash, the machinery a rebuild uses to keep a state, `crates/wb-run/README.md:91`; a value of another shape is dropped with a note). The kit writes the field from the run's live end when it changes, debounced, as it derives a value output. No request and no response: it is a value output the host keeps, plus a value input at the start. Passed over: a `Store` resource with read and write effects, which is a state machine in every Program for what UserDefaults does in one line. Risks: two open copies of one page race, and the last write wins; a scrubbed moment is never written, only the live end, which a dropping rewind moves.
- **The `image` node**, the reserved `Node` case (`[node.reserved]`, `VIEWS.md:65`): `image(width: <w>, height: <h>, rgba: <bytes>)`, drawn with `putImageData`, the pixels carried in the frame's blob. Cost: a copy per changed frame across the boundary, fine at 256² and not at 1080p60, where a GPU texture is the path (stage 6).
- **Run-time parsing in Bench** (`json`, `csv`, a `png` decoder with inflate): deterministic on every backend and a showcase of the language. JPEG decoding differs by decoder, so it is a host effect with a logged result.
- **Requests in long steps.** A large decode inside `step` blocks the run worker. Actions already run in slices (`[action.slices]`); `step` code has no such help. Watch for it in the dogfood before designing one.

## 3. State hashing

Today every instant hashes the whole state (`crates/wb-run/src/run/instant.rs:239`), the record keeps one hash per step, `replay` compares each (N005), recovery re-steps from a base and compares each kept step's hash (`crates/wb-run/README.md:107`), and checkpoints are taken every second of T by default (`README.md:22`).

| Option | For | Against |
|---|---|---|
| H1. Every step (today) | a divergence names its step | O(state) per step: 8 ms a step for 1 MB compiled |
| **H2. At checkpoints** (recommended): the checkpoint cadence, every rebuild's `init`, and the stop or the end | the per-step cost goes to zero; a checkpoint already reads the state | a divergence is localized to an interval, not a step |
| H3. Incremental (Merkle) hashing over reference-counted blocks | per-step cost follows what changed | a new hash definition held equal across three engines and the compiled layout reader; a cache word per block |
| H4. Hash only when a record is exported, by replaying | the live run pays nothing | the record's hashes then come from the exporting host, and recovery loses its check |

**Choose H2**, with per-step hashing kept as `RunOptions { hash_every: Step }` and `wb play --hash-every step`, which the parity suite uses. The record carries `hashEvery`; replay compares at the same instants. Recovery compares the final hash only. Blobs and handles keep hashing cheap where the size usually is (§2.1).

**What replay then guarantees**: the same inputs apply at the same instants, and the state is equal at every checkpoint and at the end, on every engine and host; equality between checkpoints follows from determinism, which the parity suite checks step by step. A divergence is reported at the first checkpoint that differs, with the interval and the inputs applied in it; the host that found it can bisect the interval on its own engines with per-step hashing. *What would change it*: a cross-host divergence that cannot be reproduced on one host (then H1 for records exported with `--hash-every step`), or a state too large to hash once a second (then H3, for `Bytes` first).

The goldens with per-step hashes (`tests/golden/seeded.txt` and the composed ones) stay per-step: they run with the option on.

## 4. The C backend

### 4.1 From the LIR, not the IR

The LIR was designed to be shared with C: layout, reference counts, copy-on-write, budgets and traps are decided there once, and the runtime prelude is LIR (`crates/bench-lir/README.md:3`, `:131`; the bench-wasm design, `:49`: "C takes the LIR as wasm2c takes wasm"). Emitting from the IR would make readable struct-based C but decide every memory rule a second time, and the two would drift. **Choose the LIR.** A C emitter, like the wasm encoder, is close to one-to-one: structured control becomes C blocks and `goto`, a status-first function returns `int32_t` with results through pointers, memory is a base pointer plus `u32` offsets (loads and stores through `memcpy`, which compilers turn into one move), integer arithmetic is done unsigned so wrapping is defined, shifts mask their count, and `min`, `max`, `nearest` and the saturating float-to-integer conversion are small helpers with the LIR's meaning (`README.md:66`). Keeping the 32-bit offset memory keeps the layout function, the codec and the layout reader the same on every backend. *What would change it*: a need for more than 4 GB, which would need 64-bit pointers and a second layout.

### 4.2 The runtime in C

- **Budgets, traps, copy semantics**: generated, since they are LIR (the run block, the prelude's allocator, `rt_drop`, `rt_unique_<h>`). Only the imports need C.
- **`rt_chunk`**: the C runtime's, over a region it reserves.
- **bench-math**: a C port of the fdlibm code bench-math was ported from, held bit for bit to the Rust bench-math over its corpus. A few hundred lines, not a dependency; `-ffp-contract=off`, no fast-math and a check of `FLT_EVAL_METHOD == 0` as foundations §10 rules.
- **The primitive bridge** (`rt_prim`: `split`, `trim`, float `show`, `format`, `join`, … run as bench-rt's Rust code, `crates/bench-lir/README.md:207-217`): inside `wb` the C engine calls back into the same Rust bridge, so nothing waits on it. A standalone export cannot. Each bridged primitive is ported either natively in the LIR (as `startsWith`, `replace` and `slice` were) or as a Bench body in `crates/bench-ir/src/lower/core_bodies.bench` (64-bit integers make float printing writable in Bench), in the order the bridge's per-primitive counter ranks them over the gallery. That also speeds wasm: the compiler-toolkit study found compiled PEG's 300x was the bridge (the backlog's correction, 2026-12-06). Until a primitive is ported, `wb export c` refuses a Program that needs it, by name.
- **Budgets for exports**: on in `wb` (parity with the page: the same trap at the same span); strippable in an export, as bench-wasm's `Strip::charges` already is for timing (`crates/bench-wasm/README.md`, "Measurement switch"), and as the wasm design's *Later* list says ("budgets off for exports", `2026-12-05-bench-wasm-design.md:178`). Traps stay on: they are the language's meaning.

### 4.3 Two deliveries

**First, an engine inside `wb`** (stage 3). `wb` writes the C for a Program's hooks, compiles it to a shared library with the environment's compiler, loads it, and runs it as a resident session through bench-lir's backend-neutral `session::Resident` over a `ResidentHost` (`crates/bench-lir/src/session.rs:41-52`), as the wasm engine does through its `Backend` (`crates/bench-wasm/src/engine.rs:65-90`). It joins wb-run's fallback chain as `EngineKind::C` (C, then the IR interpreter, then bench-eval) and the parity bar (`same_on_all`). Loading a library needs `dlopen`, so one `unsafe` seam in one small crate (`wb-native`), with a SAFETY note as bench-wasm's and bench-lir's single blocks have; it is native only. Compiled modules are cached by the same shape key the wasm cache uses. Passed over: a child process speaking a pipe protocol (no `unsafe`, but a codec on both sides per call and a resident state in another process).

**Then an export** (stage 4): `wb export c <file>` writes a folder a person builds on. Foundations §11 holds: **the runtime is compiled away, not ported**. A composition is fixed at export, so the schedule is generated straight-line code (wire order as calls, exact time as integer counters, event queues with fixed capacities, params as constants); a small hand-written **platform** per target supplies the clock, inputs and outputs. The first platform is a command-line tool (the clock-`none` and `.demand` case: argv, stdin and files in; stdout and files out), because it is the cheapest per-OS pipeline and exercises file I/O; foundations §11 preferred an Xcode app and a CLAP plugin as the first templates and passed over the terminal tool as showing least, but under chapter 2's narrative a native tool built from Bench is the credible step, and the two templates follow at stages 6 and 7. The platform can write the run log, so **a native run's record replays in the page**: the cross-host guarantee, shown.

### 4.4 The per-OS pipeline, and how capabilities link

`wb` finds the compiler as `$CC`, then `cc`, `clang`, `gcc`; it pins `-std=c11 -O2 -ffp-contract=off` and refuses a compiler that fails a small conformance check (an `FLT_EVAL_METHOD` test, a float that must round one way). **The link line is a function of the capability set**: each capability has a C provider file per OS, carried inside `wb` as text and written beside the generated code only when the Program uses it, with its libraries:

| Capability | macOS | Linux | Windows |
|---|---|---|---|
| none (pure computation) | `-lm` | `-lm` | later |
| `host.file.*`, `host.date`, `host.store` | POSIX | POSIX | later |
| window and pixels | Cocoa (an Objective-C provider file) | X11 or Wayland **(open)** | later |
| `host.gpu` | Metal and QuartzCore (an MSL emitter from the GPU LIR) | OpenGL 3.3 (a GLSL 330 variant of today's emitter) | later |
| audio, MIDI | CoreAudio, AudioToolbox, CoreMIDI | ALSA | later |
| `host.text` | ICU or `NSRegularExpression` (§1.8) | ICU or PCRE2 if present | later |

A Program that uses no capability builds with `cc <program>.c bench_rt.c bench_math.c -lm`. Windows (MSVC or clang-cl) is later and marked so.

### 4.5 What "idiomatic enough to build on" means

The boundary is idiomatic and the body is generated, as SQLite's amalgamation or protobuf-c's output are. Checkable:

1. **One header per Program**: named C structs for the state and every port record, in the layout function's memory form (`items_at` alignment already suits C, `crates/bench-lir/README.md:257`); `<prog>_open`, `_init`, `_step`, `_text`, `_close`; a status enum and a trap struct (kind, file, line, function).
2. **Lists, strings and maps through accessor functions** (`bench_list_len`, `bench_str_utf8`), never raw offsets in user code.
3. **No global mutable state** outside the run object, so several runs share a process.
4. **Warning-free** under `-Wall -Wextra -std=c11` on clang and gcc.
5. **Readable enough to step through**: functions keep their Bench names, comments carry source spans (`/* fm.bench:42 */`).
6. **Parity**: the same values, traps, spans, counts and state hashes as the LIR interpreter.

### 4.6 Risks

- **Bit-exact floats from the environment's compiler** (`-ffp-contract=off` honored, no x87). The conformance check guards it; the parity suite proves it per host.
- **The bridge blocks standalone export** for string-heavy Programs until stage 4's porting; numeric Programs (the FM voice, the optics trace, automata) export first.
- **Compilers differ** (Apple clang, gcc, distribution versions). Keep the generated C to plain C11.
- **The platform is a second implementation of the run's schedule** for the shapes an export allows. Keep exports to fixed compositions and check each against the interpreter on seeded logs, as foundations §11 says.

## 5. Staging

Each stage closes with a dogfood under the house rules: blind legs (Sonnet and at least one Haiku, never Opus), each design stage with a non-game leg, guide trials adding DeepSeek and Qwen, the trial metrics on every leg, changes ganged into one combined run with per-component feedback ([dogfooding.md](dogfooding.md)). Detail falls off with confidence: stages 0 to 4 are specified; 5 to 8 are outlines.

| Stage | Ships | Builds | Dogfood (non-game legs marked) |
|---|---|---|---|
| **0. Paper, spike, probes** (during v1's tail) | answers, no product | (a) the `host` package as draft Bench with the rules as a checkable list; (b) a LIR-to-C spike on the FM voice and the optics port, compiled by `cc`, loaded in-process, held bit-exact against the LIR interpreter, timed against wasm; (c) artifact probes: `<input type=file>` in Safari and Chrome, a `db` per-person round trip and its latency, Web MIDI and `getUserMedia` under the iframe's policy, `desktop` files | a paper leg per component, in one run: a CSV explorer of a person's own file (non-game), a habit tracker using date and persist (non-game), loading a ROM into an emulator (game); the legs write Programs against the draft, `wb check` with stubs, and report what they guessed |
| **1. Bytes, pixels, checkpoints** | emulators, automata at scale, image processing over bundled images, dense heat maps | packed `Bytes` and its accessors and cells rule; `file <c>: Bytes`; the `image` node through wb-ui, wb-abi and `web/`; a PNG writer for `wb run`'s `shot`; checkpoint hashing (§3); `i64` and `u64` (§2.4) | a reaction-diffusion workbench at 256² (non-game); an image-filter workbench over a bundled PPM (non-game); a CHIP-8 emulator with a bundled ROM (game). Exit: a frame within half its budget on the dev machine and within budget on Ben's M1 Air (his rule), and every leg's record replays across the tree, IR and compiled engines |
| **2. The host contract: file in, date, store** | a person's own data; anything about today; prefs kept between visits | `wb-host` (sets, offers, refusal, the resource table, blobs, the results table without calls yet); the `.file` Control and `drop`; `WallTime`; `persist`; the record's `host` block, blob store and portability; the simulators and `wb run` commands; the artifact declaration from the set (`8vGG9N` grown); the `json`, `csv` and `date` packages in Bench | the stage 0 tasks built for real (two non-game, one game), tested headless with fixtures and by hand in an artifact and from `file://`; a guide-trial arm on the capability pages |
| **3. The C engine in `wb`** (parallel from stage 0's spike) | native speed for agents' command-line runs | `bench-c` (the emitter, node goldens, the C glue, bench-math in C held bit-exact), `wb-native` (compiler discovery, the conformance check, `dlopen`), `EngineKind::C`, `wb play --engine c`, the parity bar extended | a leg sweeping a lens over ten thousand prescriptions headless (non-game) and one rendering a minute of FM audio offline; both report friction and time against `--engine ir` |
| **4. The C export: a command-line tool** | a Bench Program as a native program a person links or runs | `wb export c`; the generated schedule; the CLI platform (argv, stdin, `host.file.path`, `host.date`, `host.store` in a file); the bridged primitives ported by rank; strippable budgets; the trap policy; a native run log that replays in the page | export the CSV explorer's core as a tool that summarizes a file (non-game); a leg writes `main.c` against an exported header (the "build on the C" check); a Haiku leg does both |
| 5. Text calls | case-insensitive search, locale sorting, regex | the call kind's results table; `host.text` providers in the page; the native provider probe (§1.8) | a log-file analyzer with regex (non-game) |
| 6. Native window and GPU | the emulator as a macOS app; GPU filters on a picked photo | a windowed platform (Cocoa and Metal first), the MSL emitter, the GLSL 330 variant; in the page, textures from `Bytes` and `Blob`, then feedback and passes (the backlog's GPU entries un-park) | a photo filter on a picked image (non-game); the emulator exported (game) |
| 7. Devices and streams | an external synth driven from a sequencer; a tuner | MIDI out; the microphone as a stream (ruling 2: a typed port whose `max` is the flow control, `last <n>` for a source that cannot pause); location; the CLAP template | a sequencer to an external synth (non-game), a tuner |
| 8. Network and others | dashboards, shared boards in an artifact | fetch where the place allows; WebSocket; `room` and shared `db`; `sample` and `mcp` as Program capabilities | a shared whiteboard in an artifact (non-game) |

**Why this order.** Pixels out needs no host contract, so it ships while the contract is dogfooded on paper; checkpoint hashing and packed `Bytes` must land before pixels pay off (a framebuffer in the state). File in is the limits doc's first-ranked unlock and forces the whole contract (declaration, logging by content hash, portability, simulation, place matrix) to be real against a user; date and store are the cheapest capabilities to prove the input and output halves beside it. The C engine is independent of both (new crates and one engine seam), so it runs in parallel; the export follows the engine because it reuses its emitter and needs stage 2's file and date providers. Text calls come after the export because their risk is on native hosts. Devices and network come last: narrow, permission-gated and, in an artifact, mostly walled.

**Against v1.** v1 closes first, in its order: the Book pane (`cAtiGX`), the guide teaching the book (`ypfWEI`), the Program picker (`Z6tc9c`), `8vGG9N` (built as the declaration function over a fixed set), the trimmed gallery republished, then the JS kit's retirement (`r5jDw0`). Stage 0 runs beside v1's tail: the paper dogfood, the spike (a new crate, no shipped code) and the probes touch nothing v1 ships. Stages 1 and 3 start when `r5jDw0` lands. Stage 1's packed `Bytes` changes the codec the C engine shares, so it lands before stage 3 reaches the codec. Each stage rewrites the limits block in `guide/start.md` and `wb help limits` for what it unlocks.

## Decisions for the converge

| # | Decision | Chosen | Passed over | When the other would be right |
|---|---|---|---|---|
| 1 | How a capability is declared | by use; the checker derives the set | a `uses` line; a manifest list | legs miss what a package can reach; a reviewer must grep for network use |
| 2 | Kinds | four: inputs, effects, resources, calls | three (calls folded into effects) | if no synchronous host function survives ruling 4's review |
| 3 | Refusing up front | hard for calls and essential resources, advisory for inputs and effects | all hard; all soft; author-marked | Programs that run anyway and silently do nothing |
| 4 | File pick | a Control kind and a `drop` gesture | an effect from `step` | never in a browser (the picker needs the gesture); natively both exist |
| 5 | Request and response | the outcome carries the request | ids the Program counts | an outcome too large to carry its request |
| 6 | Handles | kit opaque types, copyable ids, run-owned | affine or linear types; `Handle<K>`; `u32` | a real-time export with no run table |
| 7 | Large data | packed `Bytes`, cells per 16 bytes, `Blob` | a chunked persistent `Bytes`; host buffers | a workload rewriting large buffers at a high rate after stage 1 |
| 8 | 64-bit | `i64` and `u64`, strings in JSON | `i64` only | if `u64` finds no user by stage 2 |
| 9 | Recoverable errors | values for I/O, checked forms, a trap policy per part | catchable traps | never, by `[guarantee.runs]` |
| 10 | Persistence | `persist` state fields | a `Store` resource with effects | a Program that must choose when to write |
| 11 | Hashing | at checkpoints; per step as an option | every step; Merkle; only on export | an unreproducible cross-host divergence; a state too large to hash once a second |
| 12 | C source | the LIR | the IR | the generated body must be readable code, not only the boundary |
| 13 | C first delivery | an engine inside `wb` via `dlopen` | an export first; a child process | if `unsafe` for `dlopen` is unacceptable |
| 14 | First export platform | a command-line tool | the Xcode app, the CLAP plugin (foundations §11) | if the first audience is musicians or Mac app makers |
| 15 | First capability | pixels out (no contract), then file in | file in first | if user data matters more than emulators and images to the first chapter 2 audience |
| 16 | Text | host calls with a results table (ruling 4) | a kit regex engine | stage 5's probe shows the native and headless gap is large |
