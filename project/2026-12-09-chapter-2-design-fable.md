# Chapter 2 design, take `fable`: Bench as a credible application language (2026-12-09)

One of two independent takes on [the chapter 2 brief](2026-12-08-chapter-2-brief.md), for the converge with Ben. Nothing here is built, filed in `job` or decided. Facts about today's system were read in the docs and code at `91f7da80` and are cited by file and line or by rule id; **a fact I did not verify is marked *(unverified)*, and they are gathered again in the last section.** Names of new syntax, packages and commands are drafts for the dogfood to break, not proposals to freeze.

## The recommendation

1. **A capability is a typed port bound in a `host` block.** A package's `step` keeps ordinary ports (event inputs, event outputs, value inputs). A new `host` block beside `ui` binds each such port to one kit capability, with its options, as data. The block is the Program's manifest: `wb show` prints it, a place compares it with what it provides and refuses before the run starts, and a publish writes the place's own declaration from it. No capability is a call into the host from the middle of a function, with one declared exception (item 4).
2. **Three kinds, one rule each.** An *input* is an event or a value that enters the log. An *effect* is a record a step pushes on an event output; the host performs it after the instant commits, and a replay performs none. A *resource* is never a live object in Bench: it is either an immutable content handle (`Blob`, `Image`: a digest and a length) or a small id whose life is told by events. **No affine or linear types**: the timeline rewinds state, and a linear handle to a live socket cannot be rewound.
3. **Every capability ships as three things or not at all:** its Bench types (in a built-in `host` package), a deterministic simulation in the core (what `wb run`, tests and replay use), and at least one real provider held to the simulation by the same scripts. The simulation is written first; it is the capability's definition.
4. **Regex and Unicode are *oracle calls*:** synchronous calls whose results are appended to the instant's log entry, so a replay reads the log and never asks the host. This is the one place a result enters mid-step, and it is the declared exception Ben ruled.
5. **State hashing becomes sparse.** A record keeps every step's instant and applied inputs (cheap, exact) and a state hash only at checkpoints, at a rebuild, at a stop and at the end. Replay recomputes a hash wherever the record has one, so the density is the recorder's choice and old records still replay. Large immutable data lives in `Blob`s that hash once.
6. **Language additions, small and each forced by a capability:** `i64` and `u64`; `Blob` and `Image`; binary `file` constants; the `host` block; oracle functions; a `recover` hook (a trapped instant is discarded and the Program is told). Outside failures are values and events, never traps, so no `catch` is added.
7. **The C backend emits from the LIR**, as bench-wasm does, into one linear memory with the same layout, so the state bytes, the hash, the codec and the parity bar are shared. What is idiomatic is the interface: a generated header with named structs, per-part entry points, a host table of function pointers, and `#line` directives so a debugger steps in the `.bench` source. `wb` runs compiled C as a child process over a pipe (no `unsafe`, a crash cannot take `wb` down).
8. **Order: file in first, then pixels out with sparse hashing, then date and a store; the C backend runs as a second track from the start.** Each stage ends in a blind dogfood with a non-game leg. One paper dogfood of the whole capability surface comes before any of it is built, and can start during v1.

## 1. The host interface contract

### How a capability is declared

Today's precedent is narrower than it looks. MIDI and gamepad are not ports of their own: host JS forwards raw readings (`web/devices.js:1-3`), the core maps them onto a Control (`crates/wb-abi/README.md:27`, events `GAMEPAD`, `MIDI`, and `Request::Devices`), and the Control plays an event input, which is what the log holds. The declaration is the Control's `midi:` option in the `ui` block (MODULES.md `[audio.inputs]`). So the kit already says "a port is plain; a block beside the language binds it to the outside". Options:

| Option | For | Against |
|---|---|---|
| **A. The port's type is the declaration** (`<port>: [host.File max <n>]`) | no new syntax; the manifest falls out of `step`'s signature | options have no home: the file types a port accepts, the origins a fetch may reach, a date's resolution. Those are exactly what a place needs to refuse up front and what a person consents to |
| **B. A `host` block that binds ports, as `ui` binds Controls** | one place holds the manifest as data; options are typed arguments; a `///` doc titles the affordance; the port stays an ordinary port, so a log, a wire or another package can feed it | one more block to teach; a port and its binding can disagree (the checker must compare shapes) |
| **C. The host as a pseudo-part wired in a workbench file** (like `page.out.<control>`, WORKBENCH.md `[wb.page-controls]`) | no package change at all | a single Program run alone could use no capability; every author writes a workbench file first |

**Chosen: B, with C's wiring as the sharing form.** A draft of the surface (placeholders, per the house rule):

```
pub host <B> {
  /// <title a person sees>
  <instance>: .<capability>(<port label>: <port>, <option>: <value>, …)
}
```

- **An entry binds one or two `step` ports** to a capability: an input capability names an event or value input, an effect names an event output, a request and its answer name one of each. The checker compares each port's record with the capability's by shape (`[port.shape]`), so a package may use the kit's record or its own of the same shape.
- **The instance name is the address**: in the log (`<part>.<port>` already, `[wb.log]`), in `wb show`, in a permission prompt and in a refusal.
- **A single Program's place binds every entry automatically**, as the page plays every Control without a wire. In a workbench file, a `place.<instance>` handle shares one binding between parts or reroutes it, shaped like `page.out.<control>`.
- **The manifest is the block plus what is already declared elsewhere**: a Control with `midi:` or a pad, a `surface` node (GPU), an audio clock (sound out), an action that gives bytes (downloads), the in-page agent (`sample`). Those need no new syntax; `wb show --host` lists them with the rest, so the founding features get manifest rows without a code change.
- **Because a bound port is still a port**, the headless story is mostly free: an unwired input is fed from a log today (`[wb.log]`), and a fixture package can stand in for the host in a composition.

**Serves, beyond the founding three:** a CSV explorer of the person's own file (file in), a CHIP-8 machine (file in, pixels, keys, beeps), a habit tracker (date, store), a serial monitor (a stream). The kit names none of their words.

### Typed and versioned

- **Types** live in one built-in package, `host` (resolved before any `packages/` folder, as `workbench`, `view`, `shade` and `units` are, `[wb.kit-package]`): the records each capability sends and takes, and the handle types `Blob` and `Image`.
- **Versions.** Each capability has an integer version. The source never writes it: the kit that checks the text resolves `host` to the versions it ships, and the built manifest records `<capability>@<n>`. A place advertises the versions it provides; a mismatch is a refusal that names both. A change that adds an optional field or option keeps the number; anything else is a new number, and a place may provide two for a while. A record carries the manifest and each provider's identity (`"text": "ICU 74, Unicode 15.1"`), so a divergence report can say which host answered.
- **No package may add a capability.** Capabilities are the kit's host code (ruling 6). A native embedder fills the same contract in C (section 4); it cannot add a call Bench can make.

### The three kinds

| Kind | In Bench | Logged | On replay |
|---|---|---|---|
| **Input as events** (a file picked, a MIDI byte, a fix, a response, a chunk) | an event input, `[<Rec> max <n>]` | the record; a payload over a small limit by content hash, the bytes in the blob store | read from the log; no device |
| **Input as a value** (today's date, the stored value at start) | a value input | when the value changes | read from the log |
| **Input by oracle call** (regex, case mapping, collation, a date in a zone) | a function of the `host` package | the result, appended to the instant's entry in call order, with a hash of the arguments | read from the log; a different argument hash is a divergence |
| **Effect** (save a file, put a value, send a request, MIDI out, speak) | an event output, `inout [<Rec> max <n>]` | not logged: the step makes it again | **not performed**; a scrub or replay collects effects and discards them |
| **Resource** | a `Blob` or `Image` (immutable, a digest and a length), or an id in a record | as the event that delivered it | from the blob store |

Rules that follow:

- **Effects are performed after the instant commits**, in push order. A step that traps performs nothing. A rewind does not undo an effect already performed; a live branch after a rewind performs its own. The store and the file system are the outside world, and the record says what the run read from them, not what it did to them.
- **A request and its answer are two instants.** The Program picks an id, pushes a request, and matches the answer's id later (`[values.share-by-id]` is already the language's idiom). There is no `async`. Failure of the outside world is a case of the answer's union, handled by `match`.
- **Streams (ruling 2).** A stream is an event input whose records are chunks (`seq`, `data: Blob`, `end`), or an event output of the same. Flow control reuses two words Bench already has. **Credit is the port's `max`**: the host delivers at most `max` chunks an instant and the rest wait, none lost (`[decide.event-overflow]`); when its bounded queue is full it stops reading the source (a file, a TCP socket). **A source that cannot be paused** (a microphone, MIDI, a serial line) declares `overflow: .keepLast | .keepFirst` in its `host` entry, the words wires use (`[wb.wire-options]`), and the dropped count is a field of the next chunk. Going out, a value input `room` says how many chunks the sink will take this instant; pushing more is the existing `capacity` trap.
- **Live resources are ids and events.** `open` is an effect, `Opened(id)` or `Failed(id, why)` an event; use after close is a `Failed` event, never a trap; the entry declares `max <n>` open at once; the host closes what is left when the run ends. After a rewind, an id names a resource the host reports as gone.

### Each place: provide or refuse

The place's answer is checked three times: `wb check --place <place>` at authoring, the page or binary at load (a refusal names the instance, the capability and the place, and the run does not start), and the composed check for a workbench. **A capability the Program can live without is marked `optional: true` in its entry**; its ports then read nothing in a place that lacks it, and a value input `<instance>.available: bool` says so. Refusal is the default because a silent no-op is how a page ends up broken.

| Capability (first set) | Claude.ai artifact | `file://` or our own https | Headless `wb run` | Native (C export) |
|---|---|---|---|---|
| File in (pick, drop; text, bytes) | provide: a file input in the page *(unverified in the sandbox; `allow-forms` is set, [probe findings](2026-12-08-claude-ai-probe-findings.md))* | provide | simulate: `give` a fixture path | provide: argv, stdin, a path |
| File out | provide: `downloads` (the page uses it, `web/host.js:551`) | provide: a download | simulate: collected, `expect`ed | provide: a file |
| Binary data files (build time) | provide (bundled) | provide | provide | provide: an embedded array |
| Pixels out (image node) | provide | provide | simulate: `shot` writes a PNG or its hash | window place only |
| Image decode and encode | provide (browser) | provide | provide: PNG only, by a small decoder of our own *(a decision to confirm: it is the one codec small enough to own)*; others refused | provide: the OS codec |
| Date | provide | provide | simulate: `--date`, default a fixed day | provide |
| Location | refuse *(unverified: the sandbox's permissions policy was not probed for geolocation)* | provide on https; `file://` *(unverified)* | simulate: `give` a fix | macOS: CoreLocation in an app bundle; else refuse |
| Store (one typed value per instance) | provide: host `db`, per person | provide: `localStorage` | simulate: in memory, preloaded by the script | provide: a file in the user's data folder |
| GPU surface | provide: WebGL2 | provide | simulate: the CPU form (`[gpu.flow]`: a `gpu` function runs on the CPU with the same results) | Metal on macOS, OpenGL elsewhere (new emitters, stage 7) |
| Sound out, MIDI in, gamepad | provide (built) | provide | simulate: blocks collected, peak and RMS; inputs from the script | CoreAudio, CoreMIDI, GameController; ALSA and evdev *(unverified)* |
| MIDI out, sound in | MIDI out *(unverified)*; microphone refuse *(unverified)* | provide where the browser does | simulate | provide |
| Serial and USB | refuse | Chromium only; Safari refuses ([limits doc](2026-12-08-workbench-limits.md)) | simulate: a scripted peer | provide: termios, IOKit, libusb *(unverified)* |
| Network fetch | **refuse**: `connect-src` allows only the frame's origin ([probe findings](2026-12-08-claude-ai-probe-findings.md)) | provide, CORS permitting, to the origins the entry lists | simulate: a fixture table of responses; `--live net` for the real thing | provide: the OS's HTTP client |
| Regex and Unicode (oracle) | provide: the browser's | provide | provide: the OS's ICU where present, else refuse *(unverified per OS)* | the same |

> **Corrected 2026-12-09 by the artifact probe** ([findings](2026-12-09-artifact-host-probe-findings.md)). Claude.ai artifact column: file in is probed, provided in Safari and Chromium (a file input and drop). Store is `db` per person, probed: about 300 ms a round trip, a document refused somewhere between 137 KB and 956 KB of JSON. MIDI out and the microphone are **refused**, no longer unverified: Chromium's frame policy disables `midi`, `microphone` and `camera`, Safari has no Web MIDI anywhere, and no declarable capability grants them. MIDI in (row "Sound out, MIDI in, gamepad") is refused in an artifact for the same reason, so its "provide (built)" holds only outside the frame and in Chromium.

Headless is always the simulation unless a script opts a capability into the real provider (`--live files`, `--live net`, `--live date`), which is also how `wb run` becomes "this tool, interpreted".

### How the artifact host maps in

Checked against the host on 2026-12-08 (`describe_capabilities`, runtime contract 0.2.109), which lists: `artifact`, `assets`, `comments`, `db`, `desktop`, `dictation`, `downloads`, `files`, `mcp`, `room`, `sample`, `tts`, `ui`, `user`. A page must declare each one it uses. **So the Program's manifest generates the artifact's declaration**: a publish reads `wb show --host` and declares exactly that set, and a Program that binds nothing declares nothing.

| Artifact capability | Chapter 2 capability | Note |
|---|---|---|
| `downloads` | file out | built |
| `sample` | the in-page agent | built; not offered to Programs (a model's answer could be an oracle input one day; parked) |
| `db` (+ `user`) | store, per person | the first new mapping. Shared rows are other users: out of scope, as the limits doc rules |
| `assets` | none at first | uploads kept by the host; a later backing for the blob store, so a record with large blobs survives a reload |
| `mcp` | none at first | the only outside data an artifact can reach. A later `connector` capability (request out, answer in, logged) would be the artifact's stand-in for fetch |
| `dictation`, `tts` | later: text events in, a speak effect out | cheap once the contract exists; on demand |
| `room`, `comments`, `artifact`, `files`, `desktop`, `ui` | none | other users or the host's own chrome. `desktop` (the artifact installed as an app with local files) may widen what the artifact place provides *(unverified; not read in detail)* |

**Risks.** The `host` block is a second place a port is described, and blind legs may forget it or guess its options: the paper dogfood (stage 0) exists to find that before any of it is built. Oracle logging can bloat a record (a regex per line of a large file): the functions are whole-text (`findAll`), results over the payload limit go to the blob store, and the dogfood measures a record's size.

**What would change the choice.** If the paper legs leave every option at its default, fold the block into port types (option A) and keep a block only for the capabilities with real options. If Ben wants a Program's capabilities visible in a workbench file and nowhere else, take C.

## 2. Language gaps

| Gap | Options weighed | Chosen |
|---|---|---|
| **Opaque host-owned handles** | a general `Handle<T>`; one opaque type per live resource; immutable content handles plus plain ids | **`Blob` and `Image` only**, both immutable and content-addressed: equality is the digest, a copy is free, and in the state each is 32 bytes and a length. Precedent: `Site`, `Rng` and `Param` ("an id of a value the host owns", `[param.id]`, `[settle.kit-types]`). Live resources are ids in ordinary records |
| **Handle lifecycle: affine or linear typing?** | linear types (use exactly once); affine (at most once); call-scoped loans; ids and events | **Ids and events; no affine or linear types.** Every value is copied (`[values.copy]`), a lambda captures copies, the state is checkpointed and rewound, and a record replays with no device: a must-use-once handle fits none of that. Where a host buffer must be lent, Bench already has the loan: an `inout` port that lasts one step and is not state (`inout Stereo`, `[audio.output]`: "neither hashed nor kept"; `[inout.lifetime]`) |
| **Large bytes without a copy per assignment** | a new buffer type; rely on copy-on-write | **Rely on what exists, and remove the two real costs.** A copy already costs nothing until changed, and a list held once is changed in place (`crates/bench-lir/README.md:179`). The costs are the per-step hash (section 3) and JSON: a value crosses a wire and enters the log as JSON (`crates/wb-run/README.md:129`), so a megabyte of `Bytes` is a megabyte-long array. A `Blob` crosses as its digest. Immutable input (a ROM, a photo, a dataset) is a `Blob`; mutable working memory (an emulator's RAM, a frame) is `Bytes` or `[u8 max <n>]` in the state |
| **Binary data at build time** | keep JSON only; `file <c>: Bytes`; `file <c>: Blob` | **`file <c>: Blob = "<path>"`**, lifting `[settle.file-types]`' refusal for this one type. A `Bytes` constant would be decoded into linear memory at load whether read or not |
| **64-bit integers** | stay at 32; `i64` only; `i64` and `u64` | **Both.** The stated reason for leaving them out was "JavaScript has no cheap 64-bit integer" ([foundations](2026-12-04-bench-language-foundations.md), line 132), and the JS kit is retiring. The LIR already has `I64` (`crates/bench-lir/src/lir.rs:17-22`) and wasm has it natively. Needed for file sizes and offsets, Unix-millisecond dates, money in cents, a 32x32 multiply and 64-bit hashes. Costs to settle: canonical JSON writes one as text past 2^53 (as `"inf"` is text today); `f64(<i64>)` cannot stay "exact" (`[num.convert]`), so it traps `conversion` unless exact and a named rounding form covers the rest; `gpu` functions refuse them (R002, as `u8`) |
| **Recoverable errors** | `catch` for traps; `attempt(<pure lambda>)` turning a trap into a failure; a per-instant `recover` hook; nothing | **Outside failures are values and events, so most of the need never becomes a trap. For a trap, a `recover` hook.** `fn recover(st: inout <State>, p: <B>, trap: Trap)`: when a `step` traps, the instant is discarded (the run already restores the last good state by stepping again, `crates/wb-run/README.md:107`), the records it took are dropped, `recover` runs on the good state, and the run goes on; a language without the hook stops as today. It is deterministic, so a replay repeats it. *Passed over:* `catch` (it would make budget traps catchable mid-call and leave half-changed `inout` state behind every one); `attempt` over a pure lambda, which is sound by construction (a lambda assigns nothing outside itself, `[fn.lambda]`) but needs an unwinding region per call in every engine: park it until a dogfood leg needs to isolate a parse of untrusted input |
| **Text** | our own regex and Unicode tables; bridge to the host (ruled) | **Oracle functions in `host`** (case mapping, normalization, graphemes, locale comparison, regex `find`, `findAll`, `replace`). **The pattern language is Bench's own subset**, checked at build time and translated by the kit to each host's syntax, because hosts disagree on syntax (ECMAScript, ICU) and a pattern must mean one thing; what stays host-versioned is the tables. Refused at build time (a constant cannot depend on the host) and in `gpu` functions. In a view, a call is made and not logged: a view is not in the replay guarantee |
| **Found along the way** | | **Reading binary formats**: little- and big-endian reads and writes on `Bytes` and `Blob` at an offset (core functions; today a `u32` is four index reads). **Budgets**: cells charge one per byte (`[decide.budgets]`) against 10M per call ([limits doc](2026-12-08-workbench-limits.md)), so a host-made `Blob` charges nothing and reading a window charges the window. **`Blob` past 4 GiB** is possible because it is host-owned and read by window, never mapped into linear memory. **A date** is an `i64` of milliseconds plus oracle functions for calendar fields in a zone (the zone database is host-versioned too) |

**Risks.** `recover` can hide a bug by letting a broken Program limp on: the page shows a count of discarded instants in the status line, as it shows underruns, never silently. `i64` touches every engine and the binary form at once; it is a wide change with a clear parity bar, best landed alone.

**What would change the choice.** A capability whose misuse cannot be made an event (a mapped GPU buffer two holders could write) would force a call-scoped loan type beyond `inout` ports. A second dogfood that needs trap isolation un-parks `attempt`.

## 3. State hashing

**Today.** After every step the run takes sha256 of the state's canonical binary form (`crates/wb-run/src/run/instant.rs:239`; README "The hash"). The parked measurement: 2.85 us per KB on the tree walker and 7.7 to 7.9 on a compiled state, so a 1 MB state costs 8.09 ms a step ([backlog](backlog.md), "a compiled step's fixed cost and state hash"; `node scripts/interp-speed/step-time.mjs steps`, measured 2026-12-07, not rerun here). At 60 steps a second that is half the second. A 4 MB picture in the state cannot run at all. This must change before pixels out is worth having.

| Option | What it is | Verdict |
|---|---|---|
| A. Keep per-step hashing, make it faster | hash the resident state's bytes in one read; a cheaper hash | helps a constant factor; still O(state) a step |
| B. Hash only when recording | no hash unless a record is being made | the page always records (the timeline, recovery), so this is A in practice |
| C. Structural hashing | cache a digest per heap block, invalidate on write | blocks are counted and shared, and a block does not know its holders, so a write cannot invalidate upward; page-level dirty bits for big byte lists cost a second store on every byte written, in exactly the hot loops |
| **D. Sparse: hashes at checkpoints** | every step still records its instant and the inputs it applied; a state hash only at each checkpoint (`checkpoint_every`, 1 s of T by default), at a rebuild, at a stop and at the end | **chosen** |
| E. Content handles for immutable data | a `Blob` hashes once, at birth | **chosen with D**: it takes ROMs, photos and datasets out of the per-checkpoint cost entirely |

**The design.**

- **A record's hash list is sparse and self-describing.** Each step row keeps `t` and `inputs`; a row may carry a hash. Replay recomputes a hash wherever the record has one and compares, so density is the recorder's choice and a record with a hash on every row (every record written so far) replays unchanged.
- **Defaults.** The page records at checkpoints. Headless runs and tests keep a hash on every step (they are small, and a test wants the step), with `--hash every|checkpoints|end`.
- **A checkpoint's hash can be late.** A checkpoint of a resident session becomes a counted reference to the state where it lies, which copy-on-write keeps immutable, instead of reading the whole state out as a `Val` (`crates/wb-run/README.md:106`) *(feasibility unverified: it needs a session to hold a second root)*. An immutable snapshot can be hashed in a later idle slice; a record is final when its pending hashes are.
- **What depends on per-step hashes today moves.** The trapped-step redo checks each re-stepped hash against the recorded one (`README.md:107`): it checks at its base and its end instead. The NaN question is already answered: the encoder canonicalizes a NaN (`crates/bench-rt/src/binary/reader.rs:49`), which matters more once C on x86 and wasm on ARM replay each other's records.

**What replay then guarantees.** (1) The same instants, and the same inputs applied at each, step for step. (2) The same state at every recorded hash and at the end. (3) On a difference, N005 names the first checkpoint interval; when both engines are at hand, `wb replay --bisect` reruns that interval with a hash at every step and names the step. (4) Across hosts, the same, **provided the record is portable**: every blob it names is in its store and every oracle result is in its log. A record with a missing blob says which, and is marked not portable (ruling 5). Live state transfer is not offered.

**Risks.** A divergence reported from the field against an engine nobody has is only an interval. A state with one huge mutable block copies that block once per checkpoint, on the first write after it.

**What would change the choice.** If checkpoint cost itself shows in a profile on the M1 (a state of tens of megabytes), add per-chunk digests for large byte lists with a dirty bit per chunk, paid only by lists over a size threshold. If Ben wants the exact step from any field record, keep a cheap non-cryptographic rolling hash per step beside the sha256 at checkpoints.

## 4. The C backend

### From LIR or from IR

| Option | For | Against |
|---|---|---|
| **From the LIR** | it was designed for this ("a later C backend reuses it", `crates/bench-lir/README.md:3`; structured control "mirroring both wasm and C", [the wasm design](2026-12-05-bench-wasm-design.md), line 42; items start at their alignment "for a C backend", `README.md:257`). Layout, counts, copy-on-write, budgets, traps, the prelude, the passes and the parity harness are reused | the bodies read like wasm2c output: offsets into one memory, three-address statements |
| From the IR | bodies with real C structs and names | a second decision of layout, counts, copy-on-write, budgets and traps, held to parity separately; the state's bytes differ, so the hash reader and codec fork |
| From the LIR, with a typed interface from the IR | the bodies are mechanical and the surface a person touches is idiomatic | two generators (small: the header is a walk of types and `Shape` offsets) |

**Chosen: the third.** A new crate `bench-c` beside `bench-wasm`, close to one-to-one, zero dependencies.

### The runtime in C

- **Memory**: one `uint8_t *` arena with 32-bit offsets, exactly the wasm layout, so state bytes and hashes are identical on every engine. Loads and stores go through `memcpy` (the compiler makes them single instructions) to stay clear of alignment and aliasing rules. Little-endian only, by `#error`.
- **Semantics the LIR requires** (`README.md:66`), each a named inline helper where C differs: wrapping integer arithmetic through unsigned types, never `-fwrapv`; shift counts masked; a saturating float-to-integer convert (undefined in C out of range); wasm's `min` and `max`; round half to even. Floats: `-ffp-contract=off` and the `STDC FP_CONTRACT` pragma (the foundations already name the flag), no fast-math, and `#error` unless `FLT_EVAL_METHOD` is 0.
- **Budgets and traps** are the LIR's own statements, emitted in line: `Tick`, `Enter` and `Charge` read and write the run block; a trap writes its kind and site and returns status 2 (`README.md:72-78`). **Copy semantics** are the prelude, which is LIR and so comes out as C with everything else.
- **Depth.** The engine runs hooks on a thread whose stack is sized from the depth budget and the widest frame, as the wasm engine sizes its ceiling; past it, fall back with the reason, as today.
- **What is not LIR**: the primitive bridge (bench-rt's `split`, `format` and the rest, `README.md:207`) and bench-math are Rust. **First, a static library** built from those crates with a C ABI (`rt_prim`, `rt_chunk`, `bench_math_<name>`: the names the wasm module already imports, `crates/bench-wasm/README.md:30`), which `wb` carries for its own platform as it carries the wasm core. **Later, self-contained C**: bridged primitives lowered natively or written as Bench bodies (as the higher-order functions already are), and the math as C held to bench-math's goldens bit for bit. The trigger is the first export to a platform `wb` ships no library for.
- **Two profiles.** `engine`: budgets and traps on, exact parity with a record. `export`: checked arithmetic and bounds stay (they are the language), budget charges may be stripped (the encoder's `Strip` already separates them).

### How `wb` uses it, and the per-OS pipeline

| Question | Options | Chosen |
|---|---|---|
| How does `wb` run compiled C? | load a shared library (needs `unsafe` FFI; the workspace denies it, `Cargo.toml:39`; a crash in generated code kills `wb`); **a child process over a pipe**; link nothing and only export | **A child process.** `wb` emits C, runs the environment's compiler (`$CC`, else `cc`; `cl` or `clang-cl` on Windows), caches the binary on disk under the same shape key the wasm cache uses, and drives it as one more `Hooks` engine (`--engine c`). The state stays in the child; with sparse hashing it crosses the pipe only at a checkpoint. No compiler found is a fallback with the reason, never an error |
| When is it compiled? | before the run; in the background | **In the background**: the run starts on the LIR interpreter and moves to C at an instant boundary when the build is ready (an engine swap is already what a fallback is). Compilation "need not be real-time" (Ben, [migration plan](2026-12-04-rust-core-migration-plan.md)) |

The pipeline is data, one row per OS and capability, so a refusal can name the missing library:

| | macOS | Linux | Windows |
|---|---|---|---|
| Compile | `cc -std=c11 -O2 -ffp-contract=off` | the same | `cl /O2 /fp:precise` *(flag equivalence unverified)* |
| Files, date, store | libc, a file in Application Support | libc, XDG data folder | Win32, AppData |
| Text oracle | `libicucore` *(unverified)* | `libicu` if present, else refuse | `icu.dll` *(unverified)* |
| Network | NSURLSession or libcurl *(unverified)* | libcurl if present, else refuse | WinHTTP |
| Window, pixels, GPU | AppKit, Metal | X11 or Wayland with EGL, OpenGL | Win32, OpenGL |
| Sound, MIDI, pads | CoreAudio, CoreMIDI, GameController | ALSA, evdev | WASAPI, winmm, XInput |
| Serial, USB | termios, IOKit | termios, libusb if present | Win32 |

**How capabilities link.** The generated code calls a table, `struct wb_host`, one function pointer per capability operation the manifest names. `wb` ships a default implementation per OS **as C source**, one file per capability, so an embedder reads it, replaces a file, or fills the table themselves. The manifest decides which files are compiled and which libraries are linked; a capability the platform lacks is refused at build, naming it. **Two native places at first**: `cli` (no window: files, date, store, network, text, stdin and stdout) and, later, `window` (one framebuffer or GPU surface, keys, pointer, pads, sound). DOM views have no native form; the page in a web view around a C core is the foundations' route for that and is out of chapter 2.

### What "idiomatic enough to build on" means

Six checks, each testable:

1. **One header per exported part**, generated from the IR's types: ports as named structs, enums as C enums, each documented from its `///` comment.
2. **Entry points take a context pointer**: `<part>_new`, `_init`, `_step`, `_text`, `_free`. No globals, so two instances run side by side.
3. **The host is a table the embedder owns**, with the defaults shipped as source.
4. **It compiles clean** under `-std=c11 -Wall -Wextra` with clang and gcc, with no flag beyond the float one.
5. **`#line` directives name the `.bench` source**, so lldb and gdb step through Bench; functions keep their Bench names. (LIR locals are numbered; a debug-name table on the LIR would name them. Small, and worth it.)
6. **State is read through generated accessors**, `static inline` functions built from the layout's offsets, never by hand-computed offsets.

Honestly stated: **idiomatic at the interface, mechanical inside.** The dogfood is the test: a blind leg gets only the header and a short README and must write a `main.c` that builds a working tool.

**Risks.** The static library ties the first C output to platforms `wb` is released for. A C compiler's optimizer is a new source of float divergence despite the flags; the parity bar (`same_on_all`, each budget cut one short) runs on C from the first leaf, and stage B1's exit is that it holds on clang and gcc, on x86-64 and arm64. Compile time is unmeasured *(unverified; my guess is one to three seconds at `-O2` for a program the size of the PEG port)*.

**What would change the choice.** If Ben wants people to edit generated bodies, not call them, emit from the IR with native structs and accept a second parity surface. If the pipe's cost shows at audio block rates, load a library behind one audited `unsafe` seam. Direct machine code from the LIR (ruling 3) slots in behind the same engine seam and needs none of this section's C-specific parts.

## 5. Staging

Two tracks. Track A is capabilities and the language; track B is the C backend, which depends on nothing in A until they meet at the native places. Every dogfood follows [the process](dogfooding.md): blind legs given START.md, API.md, the task, the rules and `check.sh`; Sonnet plus at least one Haiku, never Opus; tokens in and out, `wb` calls errored and ok, and wall time recorded per leg; changes ganged into one combined run per stage; a leg's guess read as friction in our docs, not as a spec. Each stage's best leg becomes a gallery entry.

| Stage | Ships | Why here | Dogfood (the non-game leg in bold) |
|---|---|---|---|
| **0. Paper** | drafts of the `host` block, the `host` package, `Blob`, `i64` and the `wb run` capability verbs, as docs and a checker script only | the design's own rule; it costs days and can start during v1 because it edits no shipped file | four legs write programs on paper against the drafts: **a CSV explorer of the person's own file**; **a habit tracker (date, store)**; **a photo filter (image in, pixels out, file out)**; a CHIP-8 machine. Reviewed by hand; the size of the massage is a finding |
| **A1. File in** | the manifest and `wb show --host`; `--place` refusals; the simulation seam and `give` / `expect` in `wb run`; `Blob`; the blob store and portable records; `file <c>: Blob`; binary reads; `i64` and `u64` | ranked first in the limits doc; works in every place; forces the contract's whole skeleton (manifest, refusal, simulation, payload by hash) on the simplest capability | **the CSV explorer, live**; a ROM hex viewer |
| **A2. Pixels out** | the `image` node (un-parking [the backlog entry](backlog.md), "the image node"); sparse hashing; checkpoints by reference; image decode and encode | the second wall named in the limits doc; hashing must land with it or a picture in the state cannot run | **the photo filter**; the CHIP-8 machine with a real ROM |
| **A3. Date, store, file out as an effect** | the date value input (a declared resolution: a day, a minute, a second; logged when it changes); the store on `localStorage` and the artifact's `db`; the publish step that writes the artifact's declaration from the manifest; `recover` | the first effects, the first mapping onto the artifact host, and the first "an app you come back to" | **the habit tracker, published as an artifact and reopened the next day**; a high-score table |
| **A4. Text** | the oracle log; the pattern subset; the text functions | needs the log format settled by A1 to A3 | **a log-file search and clean-up tool**; a word game |
| **A5. Streams, network, devices** | chunked inputs and outputs with credit; fetch outside artifacts; MIDI out; sound in; serial | narrow, costly, mostly outside artifacts; last, as the limits doc ranks it | **a serial monitor for a microcontroller**; a MIDI arpeggiator |
| **A6. GPU growth** | textures from an `Image`, then feedback | waits on `Image` (A2); each step keeps the CPU and GPU agreement rule | **the photo filter on the GPU**; a reaction-diffusion field |
| **B1. C as an engine** | `bench-c`; the static runtime library; `--engine c` as a child process; the parity bar on clang and gcc, x86-64 and arm64 | independent of A; gives `wb` native speed and proves the emitter under the hardest test we have | not a blind stage: its bar is parity. One measured leg: the PEG port and the FM `voice`, C against wasm and the tree |
| **B2. C to build on** | the header, the host table and its default sources, the `cli` place, `wb build --native` | meets A1 and A3 (files, date, store) | **a batch tool: a blind leg turns its A1 CSV workbench into a command-line program**; a second leg is given only the header and writes its own `main.c` |
| **B3. The window place** | pixels, keys, sound and pads natively on macOS; Metal and desktop OpenGL emitters beside GLSL ES | meets A2 and A6; the largest single piece, so last | the CHIP-8 machine as a native app; **the photo filter as a native app** |

**Detail tracks confidence.** Stages 0, A1, A2 and B1 are understood well enough to become leaves now. A3's store shape waits on a read of the `db` capability's own contract. A4 to A6 and B3 should each start with a "detail this stage from the last dogfood" leaf, not a plan written today. This doc carries no `tasks:` block on purpose: the converge writes one plan from two takes.

### Against v1's remaining items

| v1 item | Relation |
|---|---|
| The Book pane (`cAtiGX`), the Program picker (`Z6tc9c`) | no shared surface. A capability's affordance (an Open button for a file port) appears in the Controls pane; nothing waits either way |
| The guide teaching the book (`ypfWEI`) | **language changes land after its trial.** LANGUAGE.md and MODULES.md are what the guide teaches from and what the page compiles in for its agent; changing them under a running guide trial moves its baseline. The guide's "what a workbench can't do" block ([limits doc](2026-12-08-workbench-limits.md)) ships with v1 and is edited down at each stage's close |
| The JS kit's retirement (`r5jDw0`) | **A1 starts after it.** `i64` and `Blob` change the spec the retiring kit's 5,270 tests were written to; nobody should owe that kit parity. Stage 0 and B1 do not wait: one is paper, the other a new crate that touches no shared file |
| The trimmed gallery | chapter 2 adds entries (each stage's best leg); it blocks nothing |
| The record format | sparse hashes rewrite wb-run's goldens and touch the page's recovery path: after v1's page pass, before A2, as its own leaf |

*(The ids are the brief's; I did not run `job` to confirm them.)*

**Risks.** A1 is the widest stage: it carries the contract's skeleton and two language changes at once. If it runs long, split `i64` out as its own leaf ahead of it; nothing else in A1 can be cut without leaving the contract unproven. Track B can absorb all the attention because parity work is satisfying and unbounded: B1's exit is the parity bar on two compilers and two architectures, and nothing more.

**What would change the order.** If the first thing people ask of a published workbench is "remember my data", swap A2 and A3: the store needs neither pixels nor sparse hashing. If a v1 gallery entry already wants a picture (the spectral path tracer is the backlog's named trigger), pull A2's `image` node forward with hashing left at every step for small states only.

## Decisions for the converge

Each is a choice I made where the brief was open; the other take may differ.

1. **A `host` block over port types alone.** Ben would pick types alone if the block reads as ceremony.
2. **No affine or linear types.** Ben would pick affine handles if he wants misuse caught at check time more than he wants handles to survive a rewind.
3. **`recover` over `catch` or `attempt`.** Ben would pick `attempt` if per-call isolation matters more than its cost in every engine.
4. **Sparse hashes over structural hashing.** Ben would pick structural hashing if exact-step divergence from any field record is a requirement.
5. **C from the LIR with a typed header, run as a child process.** Ben would pick IR-level C if "build on" means "edit".
6. **A static Rust runtime library first, self-contained C later.** Ben would reverse the order if the first thing he wants from C is a plugin or an app on a platform `wb` does not ship for.
7. **Our own pattern subset over each host's regex syntax.** Ben would pick the host's syntax as-is if patterns are expected to be pasted from elsewhere.
8. **PNG decode and encode of our own for headless.** It bends "bridge, not our own" for one codec so that `wb run` can test image programs; the alternative is that headless refuses images.
9. **Refuse by default; `optional: true` to degrade.**

## Facts I did not verify

- That a file input works inside the Claude.ai artifact sandbox (the limits doc says so; I read only the sandbox flags).
- The artifact frame's permissions policy for geolocation, microphone, MIDI output and serial.
- The `db`, `assets` and `desktop` capabilities' limits and call shapes beyond their one-line descriptions.
- That a resident session can hold a second counted root, so a checkpoint is a reference and not a read-out.
- Which system libraries each OS really offers for ICU, HTTP, ALSA, evdev and USB, and MSVC's float flags.
- C compile times, and the pipe's cost per step.
- That `FileReaderSync` (or an equal) lets the run worker read a window of a large picked file synchronously; if not, a large file arrives as a stream.
- The v1 job ids, which are quoted from the brief.
- Hash throughput figures are the backlog's, measured 2026-12-07; I did not rerun `scripts/interp-speed/step-time.mjs`.
