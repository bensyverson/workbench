# Live page control: `wb run`'s commands sent to a page in a real browser

Design for leaf `JeBOAg` under `16Hu0V` (design78a, session 78, 2026-12-09). It settles the transport, how the page receives commands, the clock, how inputs reach the page, how results come back, the CLI surface, what a published artifact allows, security, and how this composes with the hosted demo page (`DvQsZm`); then the build leaves. Nothing here is built.

**Ben's brief (2026-12-08), restated.** `wb` attaches to a workbench page open in a real browser and sends the same commands as `wb run` (press, hold, drag, edit, diagnostics, shot, expect ...), reading back diagnostics, console and screenshots. `wb run` executes the page's decisions natively and headless, so it cannot see real text measurement, the GPU, audio output, or WebKit and Chrome quirks. An agent, or Ben on his M1 Air in Safari and Chrome, should be able to point the same script at the real page.

**What it must not become.** A second implementation of the commands in JavaScript (AGENTS.md, "No lasting JavaScript escape hatch": the page's JS may carry transport glue, never command logic), a page that accepts commands from the network, or a tool that only works in Chrome.

## What exists to build on

- **`wb run` and its headless page** ([the wb run design](2026-12-08-wb-run-design.md), `crates/wb-core/src/headless/`, `wb run --help`, `wb help run-verbs`). `Page::exec(&Command) -> Block`; a `Block` is the canonical line, typed `Row`s and a `Status`; `print.rs` prints it as text or one JSON object. The headless `Host` holds both cores in one process and routes their `Request`s as `web/relay.js` does, on a virtual clock (`clock.rs`), with a `Mirror` of the patches in place of a DOM. Most verb files read the run worker's state (`host.run`: addressing, hit testing, gestures, expect, audio, names); `exec.rs`, `print.rs`, `book_verbs.rs` and `layouts.rs` also read the editor core (`host.editor`).
- **`Surface::Bridge` already exists** in `wb-verbs` (`verb.rs`): every verb of the table is already marked as carried by the bridge (`ALL`, `NO_LINK`, `FILES` and `NO_AGENT` all keep `bridge: true`), though nothing sends on it yet.
- **The page already runs commands on itself, split by core.** A book link is resolved by the editor core (`wb_book::check_command`) and forwarded as `Request::Book`; `relay.js` hands it to the run worker's `livebook`, which runs `SessionRun::book_frame` (`session_run/book.rs`). A `control` there is a *plan* of `Act::Send(Event)` and `Act::Wait(seconds)` read off the form's own tree: "The headless page runs the same plan on its virtual clock; the page's run worker sends its first events at once and the rest as display frames pass." That split is the seed of this design.
- **The page** (`web/README.md`): the editor core and the run worker are two instances of the same wasm in two Workers; the main thread applies patches (`dom.js`), routes requests (`relay.js`, `boot.js`), feeds display frames (`frame-pace.js`), answers `MEASURE` with the browser's widths (`measure.js`), draws GPU programs and reads them back (`gpu.js`, `GPU_READ`), and plays audio after the first gesture (`audio.js`, `lock-overlay.js`).
- **`sleepy`**: Ben's headless WebKit CLI for agents, with named live sessions (`sleepy open`), `shot`, `console`, trusted `press`. `scripts/guide-trial/check.sh` uses it for console errors and the screenshot.
- **Constraints.** The Cargo workspace has zero external crates (a server is `std::net` or a dependency Ben must approve); the sandboxed harness refuses to bind or connect to a local port (`project/agents/harness.md`); the Claude.ai probe found artifacts block every `fetch` (`connect-src`) to other hosts ([findings](2026-12-08-claude-ai-probe-findings.md)).

## Decisions

### 1. The transport: five options

**X1: a local server that serves the page and talks to it on the same origin.** `wb` bundles the page in memory (the function `wb bundle` and `wb run` already share), serves it at `http://127.0.0.1:<port>/<token>/`, and the page dials back to that same origin. Any browser opens it: Safari, Chrome, Firefox, `sleepy`, Ben's own window. No driver, no browser setting, no CORS (same origin), no Private Network Access prompt (a loopback page talking to loopback), and the page is a normal `http` origin (blob Workers and the AudioWorklet's `blob:` module load as in an artifact). Cost: the served page is `http://127.0.0.1`, not the `file://` page a person opens from disk, so `audio.js`'s `data:` URL branch (file only) is not exercised.

**X2: the page opened from disk dials a socket the CLI opens.** The delivered `page.html`, opened as `file://`, connects to `ws://127.0.0.1:<port>` named in its fragment. It tests the exact file a person has. But the page's origin is `null` (shared by every sandboxed iframe on the web, so the server must trust the token alone), Chrome's Local Network Access treats a `null` origin's loopback request as a permission prompt, and the delivered page would have to carry the dial-back code dormant in every copy. Parked (below).

**X3: WebDriver (Classic or BiDi).** `safaridriver` ships with macOS and `chromedriver` is a download; the protocol gives trusted input, real screenshots and (BiDi) console events. But Safari needs a one-time `safaridriver --enable` with an admin password and Develop ▸ Allow Remote Automation; its automation window refuses a person's input while a session runs, so Ben cannot poke the page beside a script; Safari's BiDi support is partial as of this writing (verify in the spike); chromedriver must match the browser's version. And the commands still need a page-side entry to reach the core's routing (`script.evaluate` calling into the page), so WebDriver would only replace the pipe.

**X4: the Chrome DevTools Protocol.** The richest (input, screenshots, console, performance, network), but Chrome and Edge only. WebKit's own inspector protocol is unstable and Playwright's WebKit is a patched build, not Safari. Fails the Safari requirement as the base.

**X5: Playwright or Puppeteer.** A Node dependency tree, and not real Safari. Rejected.

**Recommend X1.** It is the only option that works in Safari, Chrome and `sleepy` with nothing installed or enabled, and it lets Ben keep using the page by hand while a script runs. X3 stays possible as an *optional* layer for what only a driver can do (full-window pixels, trusted input; section 5); it never carries the commands.

**The pipe inside X1: Server-Sent Events down, `POST` up** (passed over: a WebSocket). The server streams each command to the page as one SSE event (`EventSource`, which reconnects by itself after a reload); the page posts each answer to `/<token>/answer`. With zero crates, SSE and POST need only an HTTP/1.1 reader and writer on `std::net`; a WebSocket adds the handshake (SHA-1 and base64), framing and client masking, about 250 lines more for the same two message kinds, and `EventSource`'s reconnect would have to be written by hand. A dropped stream is seen at once by the server (the write fails) and by the page (`onerror`). If a later need (binary streaming of audio to the CLI, many messages a frame) outgrows SSE, the WebSocket is the upgrade; nothing above the pipe changes.

### 2. How the page receives commands: one sequencer, two routers

**R1: a JS executor** that parses a line and calls the page's existing calls (`live`, `chrome_event`). Rejected outright: command logic in JS and a second implementation.

**R2: the run worker runs everything.** It holds the views' `DomNode` trees, the gestures and the audio, so most verbs could run there. But `diagnostics`, `edit`, `reveal`, `show`, a `set` that commits, and the settle after an edit are the editor core's, which the run worker cannot reach except through the page.

**R3: compile the headless `Host` into the page.** The page already has two real cores in two Workers; a third, shadow pair would test the shadow, not the page.

**R4: one sequencer in the editor core, the run worker's half of each verb in the run worker, and every host a router.** This generalizes the book link's split to the whole table:

- **The editor core holds the sequencer**: it takes a line (`bridge_line(text)`, a new call), parses it with `wb-verbs` for `Surface::Bridge`, runs the editor's verbs itself, and for each run-owned step emits a request; it advances only when the host says the page has settled. It already resolves names, owns the Diagnostics slots and the text, and already sends book commands to the run worker, so it is the one core that sees both halves.
- **The run worker gets a generalized `book_frame`**: `Request::Book { url }` and `BookRefused` become `Request::RunCommand { bytes }` and `Request::RunAnswer { bytes }` (an encoded `Command` down; typed rows or a refusal up). Its half of each verb is a plan of `Act`s (send this `Event`, wait this long) plus readers (an `expect` subject, a `print` of a view, `names`, the audio meter), exactly as `control_plan` is today.
- **Each host is a router.** `relay.js` gains branches that say where bytes go (`RunCommand` to the run worker's `live`, `RunAnswer` to the editor core, `BridgeAnswer` to the link) and one fact it alone knows: **idle**, when neither queue (`coalesce.js`) owes a call, no `MORE` slice is out and no display frame is in flight; it tells the editor core `bridge_idle()`. The headless `Host` routes the same requests synchronously, and its `settle` is its idle. *The headless page runs commands through the same sequencer*, so every `wb run` test in the fast suite exercises the live path except the JS glue.

**Recommend R4**, migrated verb group by verb group: the sequencer and the request pair land first with `wait`, `seek`, `pause`, `resume`, `print`, `diagnostics` and `names`; then the book verbs (folding `book_frame` in); then gestures and `expect`; then audio and `shot`; then `layouts`. Each move keeps its `wb run` tests green, unchanged: they are the oracle that the move kept behavior (TDD's red is the new `bridge_line` test on the moved verb). `headless/` shrinks to the router, the clock and the mirror; the verb files move under `session/bridge/` (editor side) and `session_run/commands/` (run side). This is the largest leaf of the plan and the reason the rest is cheap.

**The page-side glue**, `web/live-link.js` (about 80 lines, bundled only into a served page, section 7): opens the `EventSource`, hands each event's text to the editor core's `bridge_line`, posts each `BridgeAnswer` request's bytes back, and forwards what only the browser sees as plain records the core turns into rows: `window.onerror`, `unhandledrejection`, a Worker's `error`, `securitypolicyviolation`, and `console.error`/`console.warn` calls the page did not make itself. It reads no command and decides nothing; `crates/wb-bundle/tests/vocabulary.rs`'s grep covers it like every `web/` file.

### 3. Time on a real page: two options

**C1: the page's clock is held, and moves on command** (`wb run`'s T1, on the real page). While a script is attached, the core asks `frame-pace.js` to stop feeding browser frame times (`Request::HoldFrames { on }`), and the sequencer sends the display frames itself, one per 1/60 s of virtual time, waiting for idle between them; the run's audio blocks are pulled on that clock into the meter (the device does not play). The run is then deterministic, a script's `wait for=0.5` means what it means headless, and its expectations port: what differs from headless is only what the browser measures, draws and quirks. The page shows a banner, "driven by wb run: clock held", and the person's own clicks still reach the core (they join the script's state; the banner says so).

**C2: the real clock** (`wb run`'s parked T2, `--realtime`). The page plays at wall speed as for a person; `wait for=1` waits a wall second through the editor core's existing `Request::Timer`; `@<T>` waits until the run reaches T. Needed for what only real time shows: sound out of the speakers (an underrun, the worklet's lead), frame pacing on the M1, a drag's coalescing under load. Not deterministic; levels and T vary run to run.

**Recommend C1 by default and C2 with `--realtime`.** C1 is what makes "the same script" true; C2 is the honest mode for audio and pacing, which Ben listed. In C2 the first sound still needs a user activation (section 4).

### 4. How inputs reach the page

**I1: core-level events** (recommended): a gesture resolves on the run worker's `DomNode` tree and is sent through `Live::event` or `SessionRun::bench_event`, the event `dom.js` would have encoded, as headless does. Portable and identical in both hosts. What it does not test is `dom.js`'s own encoding and the browser's hit testing. So **the bridge cross-checks**: before sending, the core asks the page (a `Request::Probe { node, x, y }`, answered like `MEASURE`) which node the browser draws at that point of the marked box (`elementFromPoint`, mapped back to a node id by `dom.js`'s own table); a different node is a `warn` row (`probe <el>: the browser draws <other key path> there`). That catches a CSS layer over a control, a transform the core reads differently, or a WebKit-only offset, which is what the live page is for, without moving hit testing into JS.

**I2: synthetic DOM events** dispatched on the real element so `dom.js` forwards them. Tests `dom.js`, but `isTrusted` is false: no user activation (audio cannot start), and `setPointerCapture` refuses a synthetic pointer in Chrome. Passed over.

**I3: trusted input through a driver** (X3's `input.performActions`, `sleepy press`). The real hand, end to end, including activation. Parked as an optional layer (backlog, below): un-park when a defect shows up in `dom.js`'s encoding that I1 and the probe miss.

**The first sound.** Browsers start an `AudioContext` only after a user activation. In C1 nothing plays, so nothing is needed. In C2: `--browser chrome` launches Chrome with a fresh profile and `--autoplay-policy=no-user-gesture-required`; in Safari, Ben clicks the lock cover once (or allows auto-play for `127.0.0.1` in Safari's per-site settings), and the CLI waits on the lock with a message saying so; `sleepy` with no window cannot play sound to a device, so `--realtime` with it is refused with that reason.

### 5. Results: the same blocks, plus what only a browser has

- **Wire form.** The page answers each command with its `Block`, encoded as the JSON object `--json` already prints (`print.rs`); the CLI decodes it into the same `Block` type (one struct across the seam, no twin) and prints it with the same printer, text or `--json`. A script's expectations therefore read the same rows; the batch rule, cascades, the summary line and the exit codes are `wb run`'s.
- **New rows, live only:** `console <level> <text>` (a browser error or warning since the last command: an uncaught exception, a CSP violation, a Worker that failed), `warn probe ...` (section 4) and `measured` facts in `layouts` (section 6). Headless never prints them, so a script that greps the shared kinds is unaffected.
- **A new verb, `console`**, and an `expect` subject, `console=<level>` with `has=`, `lacks=` and `value=<count>`: on the live page it reads the browser's records; headless it reads the core's own `CONSOLE` lines (the findings the page prints there), so `expect console=error value=0` is portable and means the same thing in both, with the browser adding its own.
- **What may differ, and is named in `wb run --help`:** layout findings (real widths against the monospace bound), anything a box's real size changes (`at=` in CSS pixels on an unframed view: prefer `el=`, `label=` or frame units), audio levels and T under `--realtime`, and a GPU surface's pixels (headless draws the CPU reference).
- **`--compare`**: runs the script headless, then live, and prints only the rows that differ, by command line. The difference *is* the finding ("this panel wraps in Safari", "the GPU result differs from the reference"); exit 1 when any non-live-only row differs. Cheap once both hosts share the sequencer; recommended for the agent's loop.

### 6. Pixels, layouts and the GPU

- **`shot`** writes what headless writes (a panel's PNG, a view's SVG, a text hook's text), computed by the core on the live state, so the files compare with headless ones; **plus real pixels where the page can give them**: every GPU canvas through `gpu.js`'s existing `GPU_READ` (the real GPU's floats, written `<file>-<pane>.gpu.png`), which is the parity check `scripts/gpu-parity/` does by hand today. Each `file` row says which it is: `(core)` or `(browser)`.
- **Full-window pixels** cannot be taken by the page itself (no API without a capture prompt), so they come from outside: `sleepy shot` when the browser is `sleepy`; a driver's screenshot when `--browser` used one (I3's layer). With Safari or Chrome opened plainly, `shot` says so in a note and writes the core's files. Ben's call whether full-window pixels belong in the first build (taste call 4).
- **`layouts`** on a live page reports the page's real viewport only: each pane's real size, each panel's boxes with the browser's widths (the `MEASURE` answers already in the core), and the HTML-flow views headless lists as `unmeasured`, now measured from the patched DOM's boxes (a `Request::Boxes` the page answers with rectangles by node id, data only). `size=` other than the real one is refused with a tip (resize the window, or a driver later); a driver can set the window size, so that waits for I3.

### 7. The CLI surface

**Options:** (a) a flag on `wb run`; (b) a new verb `wb live run|open|close`; (c) `wb attach <url>` to a page served elsewhere. **Recommend (a)**, with named sessions for agents who iterate:

```bench-shape
wb run <file> --live [--browser safari|chrome|default|sleepy|none] [--realtime] [--compare] [--session <name>] [--json] [--package <folder>]...
wb live ls          # named sessions: name, file, browser, URL, age, attached or waiting
wb live close <name>
```

- **Ephemeral by default.** `--live` serves the page, opens the browser, waits for the page to dial in and settle (budget 60 s), prints `names` as headless does, runs stdin by the batch rule (or interactively at a terminal: Ben's REPL against Safari), then closes the page and the server.
- **State by name.** `--session <name>` leaves the page and its server running after the script (a small helper process, as `sleepy open` keeps one), so the next `wb run <file> --live --session <name>` reattaches without a browser launch and a 7 MB core load. The trigger for this daemon (house CLI rules ▸ State): a live browser page is a remote peer, and reopening costs seconds a run. A changed file on disk is pushed to the attached page as one `edit`-like settle and said in a row.
- **`--browser`**: `safari` opens Safari (`open -a Safari <url>`), `chrome` launches Chrome with a temporary profile (the person's own is never touched), `default` the system's browser, `sleepy` a named `sleepy` session, `none` prints the URL and waits for any browser to open it (another machine is not allowed, section 9). Default: taste call 3.
- **Exit codes**, the house table: 3 when the page does not dial in within its budget, when a command is not answered within its budget (default 30 s), or when the page goes away mid-script (closed, reloaded: the rest cascades, naming why); 4 when the page dialed in but its core did not start (the page reports its boot fault over the link); 5 for a port that cannot be bound (with the sandbox named when it is the cause: "the sandbox refuses local ports; run with it off"), a browser not found, or `sleepy` missing.
- **Help.** `wb run --help` gains a `--live` paragraph with one example; `wb help live` covers sessions, what differs from headless and security, generated from the same tables. No precondition: help works with no browser.

### 8. What a published artifact allows

A Claude.ai artifact runs in a sandboxed iframe on another origin whose CSP blocks `connect-src` to any host the probe tried, loopback included; it cannot accept connections, and it cannot dial the CLI. **So `--live` serves local pages only**, and the help says so in one line.

What an artifact could still offer, with no socket:

- **A Script pane** (taste call 2): a pane, off unless opened (a button beside Events, or `#script`), where a person pastes a `wb run` script and the page runs it on itself through the same `bridge_line` call, printing the blocks in a box with Copy. The person is the transport: Ben pastes a script into the published artifact on his phone, or in the Claude.ai viewer, and pastes the blocks back to the agent; an agent that drives Ben's real Chrome (Claude in Chrome) can fill the box and read it. It needs no new trust: the script is the person's own paste, with the same power as typing in the editor. `shot` and `record` there offer a Download instead of a file row.
- **The book's `wb:` links** already run commands on the live artifact.
- **The in-page agent's `run` verb** acts on its own headless world, not on what the person sees; pointing it at the live sequencer is possible later (one surface change), and out of scope here.

### 9. Security

- **Loopback only.** The server binds `127.0.0.1`, never `0.0.0.0`. It refuses a request whose `Host` is not `127.0.0.1:<port>` or `localhost:<port>` (DNS rebinding) and whose `Origin`, where sent, is not the served origin.
- **A token per session**: 128 bits from `/dev/urandom` (no crate), in the URL path (`/<token>/`). The page, the event stream and the answer endpoint all live under it; any other path answers 404 with no body. Another site open in the same browser cannot read the token (same-origin policy) and so cannot reach the stream or post answers.
- **The CLI trusts the page's answers only as data.** It accepts an answer only for the command it sent (by sequence number); a block's `File` rows are written only for a `shot` or `record` it sent, to the path its own script named, never to a path the page supplies. The page cannot ask the CLI to do anything.
- **Never in a published page.** `live-link.js` is joined only into the page the server serves (`wb-bundle` gains an explicit, typed list of optional host modules; `LiveLink` is one). `wb bundle` never includes it, and the served page's Download writes the bundle without it (a test). A published page has no command entry reachable from outside; the Script pane, if ruled in, takes only the person's paste.
- **Another machine** (an iPhone on the same network, Ben's M1 Air driven from the M5 Pro) is out: it needs binding beyond loopback. Parked (backlog): un-park when Ben wants a phone or a second Mac in the loop, with `--lan` opt-in, the token, and a printed QR.

### 10. The hosted demo page (`DvQsZm`)

The demo is a public `https` page serving the example workbenches with the in-page agent on the visitor's key. This design composes with it and depends on nothing in it:

- **No bridge in the demo.** A public page never carries `live-link.js` (section 9); the demo's bundle and this server's are built by the same bundler, each adding its own optional host module from one typed list, so the two leaves do not collide in `wb-bundle`.
- **The same bundle, tested before it is hosted.** `wb run <example> --live --browser safari < <script>` serves the bundle the demo would deploy; the demo's release step can run each example's script live in Chrome and `sleepy` (and Safari on Ben's machine) and refuse to deploy on a failure. A consumer, not a dependency.
- **The Script pane, if ruled in, works on the demo** as on any artifact: a visitor or Ben pastes a script and reads blocks.
- If the demo is not built, nothing here changes.

### 11. Where the code lives

- **`wb-abi`**: `RunCommand`, `RunAnswer`, `BridgeAnswer`, `HoldFrames`, `Probe` and `Boxes` requests and their answers (`abi.js` regenerated).
- **`wb-core`**: `session/bridge/` (the sequencer, the editor's verbs, `bridge_line`, `bridge_idle`), `session_run/commands/` (the run worker's half of each verb, folding `session_run/book.rs`; the meter moves here so the worklet's pulls and the held clock's pulls feed one meter), `headless/` reduced to the router, clock and mirror.
- **`wb-wasm`**: exports `bridge_line`, `bridge_idle`, `probed`, `boxes`.
- **`web/`**: `live-link.js` (new, served pages only); one branch each in `relay.js` (the new requests) and `frame-pace.js` (hold); `dom.js` answers `Probe` and `Boxes` from its node table. Every branch about where bytes go.
- **`wb-cli`**: `src/live/` (the HTTP server on `std::net`, the session helper, browser launch, the token) and `--live` in `run.rs`; decoding a block reuses `wb-core`'s type.

## The workbenches it must serve

Not only the founding ones. **The FM synth** (`examples/fm-synth`): `--realtime` sound out, the lock and activation, the meter fed by the worklet's pulls. **Lens Bench** (`examples/lens-bench`): panels measured by the browser, Grips through the probe, `layouts` on the real viewport. **The fields shader slice** (`examples/fields-live`): a GPU canvas read back through `GPU_READ` against the CPU reference under `--compare`. **The non-game leg: the PEG playground**: text-heavy panes and HTML-flow views that headless lists as unmeasured, actions and `edit`. The arm A epidemic workbench (slider-only) is the check that a headless script runs unchanged live.

## Dogfood before the CLI freezes

Per AGENTS.md ("Dogfood our own designs"), run by the main thread:

1. **A paper leg**, before the CLI leaf: three blind legs (two Sonnet, one Haiku; never Opus), each given START.md and API.md's successors (the guide's shell place), the draft `wb run --help` and `wb help live` written from sections 3 to 9, a check script, and a task only a real browser answers: (a) Lens Bench: "does any panel box wrap in Safari at the page's size that does not wrap headless?"; (b) the FM synth: "does a held key sound in Chrome, and does releasing it end the sound?"; (c) the PEG playground: "do the parse tree view's labels fit their boxes in WebKit?". Each writes its script and a report: which mode it chose (`--compare`, `--realtime`), what it guessed, where the help misled it. Read as design research ([dogfooding.md](dogfooding.md)): `--compare`'s output, the `console` rows and the browser choice are the likely pressure points. Changes go here as marked corrections.
2. **Ben's leg**: Ben runs one script against Safari and Chrome on the M1 Air at a terminal, interactively, and says what got in the way. The human REPL is half the brief.
3. **A live leg**, the stage's close: the same three tasks with the built tool, each workbench with a defect only a browser shows, unknown to the leg: a panel label that wraps only with the browser's font, a GPU program whose result differs only in WebGL (a precision qualifier), a CSP violation printed only in the browser's console. Scored on whether the script catches it; per leg, tokens in/out, `wb` calls errored and ok, wall. A Qwen4 leg (via pi) is optional, per the Qwen experiments.

## Taste calls for Ben

1. **The page runs commands through one sequencer shared with headless (R4)**, which means refactoring `wb run`'s headless verbs (about 6,000 lines) into an editor-core sequencer and the run worker's half, before any live command works. Recommended: it is the only way "the same code path" stays true and testable in the fast suite. The cheaper alternative, the run worker hosting what it can (R2) and the editor's verbs refused live, ships sooner and leaves `edit`, `diagnostics` and `set` out of live scripts.
2. **A Script pane in every page**, off until opened, so a person (or Claude in Chrome) can run a script on a published artifact. Recommended yes: it is the only way a script reaches an artifact, and it costs one pane. Against: one more UI surface in a page that is meant to stay small.
3. **The default `--browser`**: recommended `sleepy` when it is installed and the run is not at a terminal (an agent: headless WebKit, no window), `default` at a terminal (Ben). Alternatives: always `none` (print the URL, the person opens it), or always the system browser.
4. **Full-window real pixels in the first build.** Recommended no: the core's files plus every GPU canvas's real pixels cover parity; a full-window shot comes from `sleepy shot` when the browser is `sleepy`, and a WebDriver layer (trusted input, window size, screenshots in Safari and Chrome) waits in the backlog until a defect needs it.
5. **The clock: held by default (C1), `--realtime` opt-in (C2).** Recommended as stated: the same script means the same thing; real time is for audio and pacing.

## Decisions made here (the agent's, for Ben to check)

- The pipe is SSE down and `POST` up, not a WebSocket, because the workspace has no crates and `EventSource` reconnects by itself (section 1).
- Inputs are core-level events, with a browser hit-test probe as a warning; trusted input is parked (section 4).
- The served page is `http://127.0.0.1`, so `audio.js`'s `file://` branch is not exercised live; attaching to a `file://` page is parked (backlog).
- `console` is a new verb and `expect` subject in both hosts; headless reads the core's own console lines.
- `layouts` on a live page measures the real viewport only.
- Loopback only; a phone or second machine is parked behind a future `--lan`.

## Backlog entries this design adds (written when the plan is imported)

- **Attach to a `file://` page.** Parked: `null` origin, Chrome's Local Network Access prompt, dormant code in every delivered page. Un-park when a defect shows only on `file://` (`audio.js`'s `data:` branch).
- **A WebDriver layer**: trusted input, window size for `layouts size=`, full-window screenshots, in Safari and Chrome. Parked: setup cost and Safari's locked automation window. Un-park when a defect lives in `dom.js`'s encoding or needs a window size the person cannot set.
- **`--lan`**: another device on the network. Un-park when Ben wants a phone or a second Mac in the loop.

## Build leaves

> Not imported. The integrator imports this block under `16Hu0V` after Ben's calls; once imported, the tracker is the plan (`job edit`, not this YAML).

```yaml
tasks:
  - title: "Ben rules the live page design's taste calls"
    ref: rule
    labels: [decision]
    desc: |
      Why: five choices in project/2026-12-09-live-page-control-design.md ("Taste calls for Ben") shape every build leaf of live page control (JeBOAg): above all whether the headless verbs are refactored into one sequencer shared with the page (R4) before any live command works.

      What: Ben's answer to each, recorded in the design doc as a dated rulings section, with any change to sections 1 to 11 as a marked correction. The calls: R4 (one sequencer) or R2 (the run worker's verbs only); a Script pane in every page; the default --browser; full-window real pixels in the first build; the clock held by default with --realtime opt-in.
    criteria:
      - "The design doc has a dated rulings section answering all five calls"

  - title: "Spike: SSE, POST and the served page in Safari, Chrome and sleepy"
    ref: spike
    desc: |
      Why: the transport (project/2026-12-09-live-page-control-design.md, section 1) rests on facts no one has checked in real browsers: that a page served from http://127.0.0.1:<port>/<token>/ boots the bundled page (blob Workers, the AudioWorklet's blob: module, the wasm), that EventSource reconnects after a reload and the server sees the drop, and that sleepy's named session holds such a page with WebGL2. Safari matters most.

      What: a throwaway server (a Rust example or a scripts/live-spike/ tool on std::net only) that serves a bundle of examples/fm-synth and examples/fields-live, streams a line a second by SSE and prints what the page posts back. Open it in Safari, Chrome and a sleepy session on the M5 Pro (Ben's M1 Air if he will). Record per browser: boot, SSE delivery and reconnect, POST, WebGL2 and GPU_READ, AudioContext after one click, and whether Safari's BiDi is usable today (for the parked WebDriver layer). The spike's code is disposable.

      Where the answer goes: a dated findings doc in project/; a failure in Safari reopens section 1's choice (X3 as the pipe) before the sequencer leaf.

      Note: the sandboxed harness refuses local ports (project/agents/harness.md); run with the sandbox off.
    criteria:
      - "A dated findings doc reports each of the listed facts for Safari, Chrome and sleepy, with the commands that reproduce them"

  - title: "One sequencer: wb run's verbs run through the editor core and the run worker, headless as a router"
    ref: sequencer
    blockedBy: [rule, spike]
    desc: |
      Why: the live page must run commands through the page's own cores, never a JS reimplementation (AGENTS.md: no lasting JavaScript escape hatch). Today the headless page (crates/wb-core/src/headless/) executes verbs with both cores in hand; the page has them in two Workers. The book link already splits its verbs: the editor core resolves and forwards Request::Book, the run worker runs SessionRun::book_frame as a plan of Act::Send and Act::Wait (crates/wb-core/src/session_run/book.rs). This leaf generalizes that split to every verb (design section 2, R4).

      What: a sequencer in crates/wb-core/src/session/bridge/ (bridge_line(text) parses for Surface::Bridge, runs the editor's verbs, emits Request::RunCommand for run-owned steps, advances on bridge_idle(), answers Request::BridgeAnswer with the Block's JSON); the run worker's half in crates/wb-core/src/session_run/commands/ (Request::RunCommand in, Request::RunAnswer out; book.rs folds in, Request::Book and BookRefused retire into the pair); new wb-abi requests (regenerate web/abi.js). The headless Host becomes a router of these requests, its settle being idle. Move the verbs group by group: wait, seek, pause, resume, print, diagnostics, names first; then the book verbs; then gestures and expect; then audio (the meter moves into SessionRun) and shot; then layouts. Each group's wb run tests stay unchanged and green: they are the oracle. Red first: a bridge_line test per moved verb.

      Already decided (if Ben rules R4): the editor core holds the sequencer; every host only routes.

      Seams: crates/wb-core (session, session_run, headless), crates/wb-abi, crates/wb-wasm (exports), crates/wb-cli tests (must not change).

      Out of scope: web/ and the CLI's --live.

      Risks: the largest leaf; split it by verb group into child leaves when claimed. A verb whose headless test changes to pass is a behavior change: explain it or fix the move.
    criteria:
      - "Every crates/wb-cli/tests/it/run*.rs and wb-core headless test passes unchanged with headless routing through the sequencer"
      - "A wb-core test drives two separate Session and SessionRun values through bridge_line, carrying requests by hand as relay.js would, and gets the same blocks as Page::exec for a script with a gesture, an edit, an expect and diagnostics"
      - "crates/wb-core/src/session_run/book.rs's Request::Book path is gone, and a book link in the page still plays (web/test)"

  - title: "The page side: live-link.js, the relay's new branches, the held clock"
    ref: page
    blockedBy: [sequencer]
    desc: |
      Why: the page must receive lines from a local wb and answer blocks, with JS carrying bytes only (design sections 2 and 3).

      What: web/live-link.js (EventSource on /<token>/events, each event's text to the editor core's bridge_line, each BridgeAnswer's bytes POSTed to /<token>/answer; window.onerror, unhandledrejection, Worker errors, securitypolicyviolation and console.error/warn calls the page did not make forwarded as records); relay.js routes RunCommand, RunAnswer and BridgeAnswer and reports idle (no queued or owed call, no MORE slice, no frame in flight) as bridge_idle; frame-pace.js obeys HoldFrames; a "driven by wb run: clock held" banner drawn by the core. wb-bundle gains a typed list of optional host modules; LiveLink is joined only when asked, never by wb bundle, and the served page's Download omits it.

      Seams: web/ (README table and its Traps), crates/wb-bundle (MODULES and the vocabulary test), crates/wb-core chrome for the banner.
    criteria:
      - "node --test web/test/ drives a page with a fake EventSource through a script with a gesture and an expect and gets the blocks the headless page prints"
      - "A wb-bundle test shows wb bundle output and a served page's Download contain no live-link code"

  - title: "wb run --live: the loopback server, the token, browsers and sessions"
    ref: cli
    blockedBy: [page, paper]
    desc: |
      Why: the thin executable over the sequencer (design section 7): the same script, pointed at a real browser.

      What: crates/wb-cli/src/live/: an HTTP/1.1 server on std::net bound to 127.0.0.1 only, a 128-bit token from /dev/urandom in the path, Host and Origin checks, SSE down and POST up, answers accepted only for commands sent and File rows written only for shot or record lines of the script. --live on wb run with --browser safari|chrome|default|sleepy|none (Chrome with a temporary profile and --autoplay-policy=no-user-gesture-required), --realtime, --session <name> (a helper process keeps the page; wb live ls and wb live close), the house exit codes (3 for no dial-in, an unanswered command or a page gone; 4 a page whose core did not start; 5 a port, browser or sleepy missing, naming the sandbox when it is the cause). wb run --help and wb help live, with what differs from headless and the security rules.

      Seams: crates/wb-cli (run.rs, tests), crates/wb-commands help pages.
    criteria:
      - "Binary tests start --live with --browser none, play the page's side with a test client over HTTP, and check each exit code"
      - "A test shows a request with a wrong token, Host or Origin refused, and a page-supplied file path never written"
      - "A script that passes headless passes live in a sleepy session on Lens Bench with the same shared rows"

  - title: "What only a browser has: console rows, the hit probe, real GPU pixels, measured layouts, --compare"
    ref: browser
    blockedBy: [cli]
    desc: |
      Why: the point of the live page (design sections 4 to 6): what headless cannot see.

      What: the console verb and expect console=<level> (has=, lacks=, value=<count>) in both hosts (headless reads the core's own CONSOLE lines); Request::Probe answered by dom.js (the node drawn at a marked box's point) and a warn row when it differs from the core's target; shot adding each GPU canvas's real pixels through GPU_READ as <file>-<pane>.gpu.png, and a full-window shot through sleepy when the browser is sleepy; layouts on the real viewport with Request::Boxes measuring HTML-flow views; wb run --live --compare printing only the rows that differ from headless, exit 1 on a shared row that differs.

      Seams: web/dom.js, web/gpu.js, crates/wb-core (bridge, headless print), scripts/gpu-parity (may retire into --compare; say so).
    criteria:
      - "A fixture with a CSS layer over a button gives a warn probe row live and none headless"
      - "--compare on examples/fields-live prints the GPU surface as differing or equal, with the reference named"
      - "A fixture page whose script throws in a Worker shows a console error row and fails expect console=error value=0"

  - title: "The Script pane: a person runs a script on any page, artifacts included"
    ref: pane
    blockedBy: [sequencer, rule]
    desc: |
      Why: a published artifact cannot open a socket (design section 8), so the only way a script reaches it is a person's paste, or an agent driving the person's browser. Only if Ben rules it in (taste call 2).

      What: a pane drawn by the core, off until opened (a button beside Events, or #script): a text box, Run, the blocks printed below, Copy. It calls bridge_line on the page's own cores; shot and record offer a Download in place of a file row.

      Seams: crates/wb-core chrome (dock, panes), web/ only for the button if the core cannot draw it.
    criteria:
      - "A web test pastes a script with a gesture and an expect into the pane and reads the same blocks wb run prints"
      - "The pane is closed on load in a bundled page and in a published artifact"

  - title: "Paper dogfood of live page control: three blind legs and Ben"
    ref: paper
    blockedBy: [rule]
    desc: |
      Why: AGENTS.md "Dogfood our own designs" before the CLI freezes. The main thread runs it.

      What: three blind legs (two Sonnet, one Haiku; never Opus), given the guide's shell place, a draft wb run --help and wb help live written from sections 3 to 9 of project/2026-12-09-live-page-control-design.md, and a check script. Tasks: (a) Lens Bench: does any panel box wrap in Safari that does not wrap headless; (b) the FM synth: does a held key sound in Chrome, and does release end it; (c) the PEG playground (the non-game leg): do the parse tree view's labels fit in WebKit. Each writes its script and a report of what it guessed. Read as design research (project/dogfooding.md).
    criteria:
      - "A dated findings doc reports the legs' scripts and friction with tokens in/out and wall"
      - "The design doc carries a marked correction for each change the legs led to, or says none was needed"

  - title: "Live dogfood: blind legs catch defects only a browser shows"
    ref: live
    blockedBy: [browser, paper]
    desc: |
      Why: the stage's definition of done. The main thread runs it, and Ben runs one script himself on the M1 Air in Safari and Chrome.

      What: the paper leg's three tasks with the built tool, each workbench with a planted defect the leg does not know of: a panel label that wraps only with the browser's font, a GPU program whose result differs only in WebGL, a CSP violation printed only in the browser console. Per leg: tokens in/out, wb calls errored and ok, wall, and whether the script caught the defect. Ben's leg: what got in the way at the terminal.
    criteria:
      - "A dated findings doc reports each leg's metrics and whether its script caught the planted defect, and Ben's notes"
      - "At least two of three legs' scripts fail on their planted defect and pass on the fixed workbench"
```
