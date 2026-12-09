# The hosted public demo: the example workbenches and the in-page agent on the visitor's own key

*2026-12-09, session 78, leaf `DvQsZm`. A design for Ben to rule on before any build; his calls are under "Taste calls for Ben". It serves place 1 of [Five places a workbench should work](2026-12-01-environments-and-use-cases.md) and Fork 1's second half in [the bootstrap design](2026-12-08-wb-bootstrap-design.md) (Ben, session 71: "a separate hosted public page as a demo people can use at once, the agent on their own API key; clunky as a work surface by design"). It is for people without Claude.ai; Ben has already used the page in Claude.ai inside and outside his org.*

## The goal

A person who has never heard of the kit opens one public address, picks an example (a lens designer, a synth, a GPU picture, a language playground, an epidemic model), plays with it at once, and, if they paste their own Anthropic API key, asks the page's agent to change it. Nothing to install and no account with us. It is a demo: one workbench per page, nothing saved but by Download, and the agent edits the open file only. The product is the bootstrap (a model building workbenches from `bensyverson/wb`); the demo is what makes someone want it.

## What exists (checked 2026-12-09)

- **The page is one workbench per file.** `wb bundle` writes a single-file page of about 4.5 MB, 3.5 MB of it the core ([gallery README](../examples/gallery/README.md)). `wb bundle <file> --loader --out <folder>` writes `loader.html` (the documents as plain text) and the npm package `@bensyverson/wb` (`package.json`, `page.js`, `core.js`, the core as base64 in a classic script); the loader's URLs are hard-coded to `https://cdn.jsdelivr.net/npm/@bensyverson/wb@<version>/` (`crates/wb-bundle/src/loader.rs`, `CDN`). npm publishing is not needed for v1 (leaf `7I6SDe`, closed 2026-12-09 on Ben's word).
- **The release** (`scripts/release-wb/`) assembles the `bensyverson/wb` tree, builds four binaries and the empty `workbench.html`, and publishes only under `publish.sh --publish`. No step serves a page.
- **The gallery** is five Bench workbenches, each its own Claude artifact behind an index (`examples/gallery/gallery.json`; `scripts/gallery-index/build.js` writes the index of cards): `lens-bench`, `fields`, `fm-synth`, `playground`, `epidemic`. Chapter 2's Showcases (`04QvPj`: the data workbench, Grotesk, page layout, the sequencer, the survey and cameras, DMG) are not landed. `guide/skeleton/` is the starter a model copies.
- **The in-page agent** ([wb-agent](../crates/wb-agent/README.md)) is Rust: the prompt (`build_prompt`: the guide, `kit/bench/LANGUAGE.md` + `WORKBENCH.md`, about 107 KB, then the packages, the text, the findings and the request; capped at 256 KiB), one tool `wb` whose input is a Bench snippet run with no page privileges, writes that build first, undo by request, and the error table. `web/agent.js` (99 lines) only calls `claude.use("sample")`, whose host runs the tool loop, and forwards. The Ask pane exists only while `sample` resolves with tools. No other model path exists.
- **The page keeps** only the dock's arrangement in `localStorage` (`web/host.js` `createStorage`); text is not saved across a reload. Download writes the single-file page.

## The ruled order for model access

The brief says the order is in `project/backlog.md`; it is in [delivery decisions](2026-11-23-delivery-decisions.md), and the environments doc links the wrong file. The ruling (2026-11-23):

> **In-page model access, in order:** Claude built in (the `sample` capability), then an Anthropic API key, then any OpenAI-compatible endpoint. On claude.ai only the first applies, because pages cannot fetch other hosts; opened locally, all three do.

The backlog's entry (2026-11-29, "The workbench's own agent, in the page") adds what to settle: "where a pasted key is held, and that a published page never ships a key from `.env`." This design follows both: `sample` wins wherever it resolves, the Anthropic key is the demo's path, OpenAI-compatible comes third and later. No build-time key exists on any path, so `.env` never reaches a page.

## The line: what the demo serves, and why that keeps a stored key safe

The environments doc names the risk: "someone else's package is code with the page's privileges, beside a stored key." That sentence was written for the JS kit, where a package was JavaScript running in the page. **The Rust page changed its premise, and the doc should say so in place** (a correction for the integrator, proposed in the report):

- **A package is Bench, run by the core's interpreter, with no page privileges.** It cannot call `fetch`, read storage or reach the DOM. A view returns typed nodes from a closed tag table that has no script, style, link, image, canvas or frame element (VIEWS.md `[node.tags]`); the JavaScript custom element is parked and nothing builds it (`[ui.unlowered]`). GPU code is GLSL the core emits; compiled code is wasm the core made, whose imports resolve only against the core's own exports (`web/compiled.js`).
- **The agent's tool is the `wb` verbs and nothing else** (`a_snippet_has_only_the_verbs_no_page_privileges`).

So the key is safe from a package **if the key never enters the core**. What a hostile package could still do on a page holding a key:

1. **Beacon out.** The `style` attribute is a free string, so `background: url(https://<elsewhere>/…)` makes the browser fetch another host, carrying whatever the view encodes (workbench data, not the key).
2. **Steer the agent.** A package's sources go into the prompt. Injected text can make the agent spend the visitor's tokens or tell them something false. It cannot reach the key, which the agent never sees.
3. **Any future escape hatch** (the parked custom element) would be JS in the page, beside the key.

**The line, and how the page holds it:**

| Rule | Enforced by |
|---|---|
| The key lives in the JS host layer only: never passed to the wasm, never in a prompt, a document, a log line, a download or a URL | the provider design below (the core builds the request without the key; `web/provider.js` adds the header); a test that a Download and the Events log hold no key |
| The demo serves only our examples. It loads no content by URL (no `?src=`, no hash that names a file), takes no upload or drop, and has no "open from link" | the demo build has no such path; the page has none today, and a test pins it for the demo bundle |
| What the visitor pastes into the editor is theirs to run | Bench has no privileges; residual risks 1 and 2 are the visitor's own doing |
| Beacons and injected script cannot leave or arrive | a Content Security Policy in a `<meta>` tag on every demo page: `default-src 'none'; script-src 'self' blob: 'wasm-unsafe-eval'; worker-src blob:; connect-src https://api.anthropic.com; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; font-src 'self'; media-src blob:; base-uri 'none'; form-action 'none'`. `style-src 'unsafe-inline'` is needed for the core's style attributes; `img-src` stops `url()` beacons. The exact policy is settled by the probe (leaf `probe`), since the blob worker, the audio worklet's `blob:` module and wasm compilation each need a directive |
| The runtime cannot be swapped under the key | the runtime is served from the demo's own origin, not a CDN (Question 1), so no third party's file runs beside the key |

**Past the line:** a shareable link to someone else's workbench, uploads, or a gallery of visitors' work. Those make the page run strangers' text with the visitor's key loaded, and the risk is then injection and spend, not theft. They need an isolation design first: the workbench in a sandboxed frame on a separate origin with no key, the key on the parent origin, and each model call brokered by `postMessage` with a per-request spend cap the visitor sees. That design is not this leaf; the backlog entry it would un-park is proposed in the tasks below.

## Question 1: where it is hosted, and how it is built and published

**Options for the host:**

- **(a) GitHub Pages on `bensyverson/wb`**, from an orphan `gh-pages` branch force-pushed by the release (one commit, no history, so the docs repo does not grow 10 MB a release). Address `https://bensyverson.github.io/wb/`. Free; 1 GB site, about 100 GB a month of bandwidth (a soft limit); no custom headers, so the CSP goes in a `<meta>` tag (enough for every directive above; `frame-ancestors` is the one a meta tag cannot set, and the demo does not need it). The release already pushes to that repo.
- **(b) Cloudflare Pages or Netlify.** Free, unlimited or larger bandwidth, real headers (a CSP header, `frame-ancestors`, caching rules). A new account and a deploy token: outward-facing setup for Ben.
- **(c) The pages on GitHub Pages, the runtime from jsDelivr** (the loader as it is today). No copy of the core in our deploy, but a third-party script beside the key, and it waits on the npm publish.
- **(d) A Claude artifact.** Rejected: the demo is for people without Claude.ai, and artifacts cannot fetch the API.

**Recommended: (a).** Nothing new to own; it rides the release we already run. (b) is the un-park if bandwidth runs out or a header is needed.

**How it is built.** Reuse the loader form, not the single-file page: the runtime (`page.js`, `core.js`) is written once per version and every example is a small `loader.html` that names it. A visitor who opens a second example loads only its few KB, because the browser has the core cached; single-file pages would download 4.5 MB per example. This needs one change to `wb bundle --loader`: **a `--runtime <url>` option** (default: the jsDelivr URL, so the Claude.ai path is unchanged) that names where `page.js` and `core.js` are served, relative or absolute. The demo passes `--runtime ./v/<version>`.

**The demo's tree** (written by a new `scripts/release-wb/demo.sh <out>`):

```
index.html                  cards from gallery.json (scripts/gallery-index, a local-link mode), the key note, the "start from scratch" card
v/<version>/page.js         the runtime, once
v/<version>/core.js
<name>/index.html           one loader per example, CSP meta added, --runtime ../v/<version>
scratch/index.html          the loader of guide/skeleton
shots/<name>.png            the gallery's pictures
```

**How it is published:** `demo.sh --publish` (Ben's yes, like `publish.sh`) force-pushes the tree to `gh-pages`; without the flag it prints the commands and runs none. It runs after `publish.sh` in the release order, pinned to the same `VERSION` (bootstrap Fork 3), so the demo never runs a core newer than the docs.

## Question 2: which examples it carries, and how a visitor picks one

**Options:** (a) the five gallery entries as they are; (b) wait for Chapter 2's Showcases; (c) the five plus a "start from scratch" page.

**Recommended: (c), with `gallery.json` the one list.** The demo ships with what is published today: Lens Bench (optics), Fields (a GPU picture), FM synth (sound), Language playground (languages), Epidemic (an SIR model, the non-game entry an AI built from the release). None is a game; DMG is not among them, and the founding `fields` is one of five, so the demo already serves more than the founding examples. **Start from scratch** opens `guide/skeleton/program.bench`, where the agent writes a whole single-file workbench; that is place 1's "use the agent to compose a new DSL", within what the agent can do (it edits the open file). As each Showcase lands it is added to `gallery.json` with its shot, and the next release's demo carries it; nothing in the demo names an example.

**Picking:** the index page, one card per entry (picture, title, one paragraph), opening that example's page in the same tab, so the key held for the tab carries over. Each example page gets a thin link back to the index, added by the demo build in the loader, outside the core (it is the demo's page, not the workbench's). Suggested questions for the agent are an example's own business: where an example has a book, its pages may carry `wb:ask?q=<words>` links (BOOK.md), which fill the Ask box without sending; the demo adds none of its own.

**Device line:** the index says "best on a desktop browser" (Safari or Chrome); the fields entry needs WebGL2, the synth a click to start sound. Being clunky on a phone is accepted.

## Question 3: the visitor's key, entered, kept, sent, and what the page says

**Sending: direct from the browser to `api.anthropic.com`.** Checked 2026-12-09 with `curl` (no key spent: an invalid key gets a 401):

- A preflight `OPTIONS /v1/messages` from any origin answers `access-control-allow-origin: *` and allows `x-api-key, anthropic-version, content-type, anthropic-dangerous-direct-browser-access`.
- A `POST` that sends `anthropic-dangerous-direct-browser-access: true` gets `access-control-allow-origin: *`, also for `Origin: null` (a page opened from `file://`). Without that header the response carries no CORS header, so the browser cannot read it.
- OpenAI's `/v1/chat/completions` answers a preflight with the origin echoed: the third path is open to browsers too. Other OpenAI-compatible hosts vary (a local server needs its own CORS setting, and an `https` page calling `http://localhost` meets mixed-content and private-network rules): that path's own leaf probes them.

So no proxy is needed and none is built: we never see a key or a request.

**Entering.** The key is typed into a small dialog drawn by the JS host layer (`web/key.js`), not by the core, so its characters never cross into the wasm as input events. This is host chrome, like `web/lock-overlay.js`, not package code; it is the one piece of page UI drawn in JS and is called out as such in `web/README.md`. The core's Ask pane shows "Add an API key to ask" with a button; the button's event asks the host to open the dialog (a new request in the frame, like `LOCKED`), and the dialog tells the core only "a key is set" or "no key", and the chosen model.

**Keeping. Options:**

- (a) memory only: gone on reload and on every move between examples (each is its own page). Too clunky even for a demo.
- (b) `sessionStorage`: kept for this tab across reloads and examples, gone when the tab closes.
- (c) `localStorage`: kept on this browser until cleared.
- (d) (b) by default, with a **Remember on this browser** box that moves it to (c).

**Recommended: (d).** A **Forget key** button in the dialog clears both. Either way the key sits in the origin's storage, readable by any script on the origin, which is why the line above keeps every script ours.

**What the page says** (draft, beside the field; the cost line filled in from leaf `dogfood`'s measurements):

> Your key stays in this browser. The page sends it only to api.anthropic.com, straight from your browser: there is no server of ours, and we never see it. It is forgotten when you close this tab, unless you tick Remember. Each question is billed to your key, usually a few cents to a dollar depending on the model. Use a key with a spending limit, and revoke it at console.anthropic.com when you are done.

**Sent with each request:** `x-api-key`, `anthropic-version`, `anthropic-dangerous-direct-browser-access: true`, `content-type`. Nothing else leaves the page.

## Question 4: the in-page agent there

**Where the loop lives. Options:**

- **(a) A JS stand-in for `sample`:** a `window.claude`-like object whose `use("sample")` runs the Messages API tool loop in JS, so `web/agent.js` is unchanged. Fastest, but the turn cap, the stop reasons, the error mapping, the cache layout and the model table are decisions, and an adapter that holds decisions is a bug (AGENTS.md, Library + thin executable). The OpenAI path would copy it.
- **(b) The loop in Rust, the bytes in JS.** wb-agent gets a provider module: it builds each Messages request (body and headers, without the key), reads the streamed response events, runs each `tool_use` through the existing `run_input`, appends the response's content verbatim and asks again, and ends the request with the existing `Done`. `web/provider.js` only POSTs what the core built, adds the key header, streams the bytes back and aborts on Stop. Raw HTTP is right here: there is no official Anthropic SDK for Rust.
- **(c) The official TypeScript SDK, vendored into the page.** A dependency (AGENTS.md: ask first), a bundling step the page does not have, and the decisions still in JS.

**Recommended: (b).** It keeps every decision testable in Rust against recorded transcripts, keeps the key out of the core by construction, and the OpenAI-compatible provider becomes a second request and response shape over the same loop.

**What the provider must honor** (from the Claude API reference, 2026-12-09):

- **The model is a table in one place** (id, label, price per million input, output and cache-read tokens), so the Ask pane can show a cost estimate. Today: `claude-opus-5-5` ($4 / $20), `claude-sonnet-5-5` ($2 / $10), `claude-haiku-5-5` ($0.10 / $0.50).
- **Thinking stays on** (Opus 5.5 cannot turn it off; omit `thinking` or send adaptive), `output_config.effort` is set explicitly (Opus 5.5 defaults to `medium`), `tool_choice` is `auto` (forced choices are refused on Opus 5.5 and Sonnet 5.5), and the history is **append-only**: each response's content, thinking blocks included, goes back unchanged.
- **Refusals:** check `stop_reason` before running tools; send the server-side fallback (`fallbacks: "default"` under the `server-side-fallback-2026-07-01` beta) as the reference advises for Opus 5.5 and Sonnet 5.5. A refusal that survives maps to the table's `refused`.
- **Caching:** the guide is about 107 KB, roughly 30,000 tokens (estimated at 3.5 bytes a token, not counted), sent on every turn of every request. `build_prompt` returns one string today; the provider needs it in two parts, the guide (stable, with a cache breakpoint) and the rest, plus the automatic breakpoint so the turns of one request reuse their prefix. Without caching each turn costs about $0.12 of input on Opus 5.5; with it about $0.006 after the first.
- **Limits a visitor can see:** a cap on turns per request (a constant, about 20, refusal text says so), `max_tokens` per turn, Stop (exists), and the request's usage (input, cached, output tokens and the estimate in dollars) shown under the answer when it ends.
- **Errors** map onto wb-agent's table: 429 and 529 `rate_limited` (keep the control), 5xx `upstream_error`, a network failure `upstream_error` with "check your connection", and **401/403 a new code, `bad_key`**, which keeps the control and opens the key dialog with "That key was refused".

**What the agent can do there** is what it does in an artifact: one request at a time, reading with `source()`, `report()`, `check()`, `show()`, `at()`, `play()`, pressing the views with `run(lines)`, writing the open file with `apply`, `edit`, `editAll`, `fix` (each builds first), and one Undo for the whole request. It edits the file shown in the editor, so in a composed workbench (the synth) it edits the workbench file or the package file the picker shows; it creates no files and keeps no history between requests. That is the "clunky by design" line, and it is the same agent, so the demo shows the real thing.

**Which path is offered where** (the ruled order, held in Rust; the page only reports what it found): `sample` resolves → the `sample` path, no key UI. No `sample`, and the page is not inside a Claude artifact (no `window.claude`) → the key path. Inside an artifact without `sample` → no agent (the artifact cannot fetch the API anyway). This puts the key path in every page, the downloaded single file included, as the ruling says ("opened locally, all three do"); see the taste calls.

## Question 5: what it costs us to run

- **Hosting: nothing.** A static site on GitHub Pages; no server, no function, no proxy, no database.
- **Model spend: nothing.** Every call is on the visitor's key.
- **Bandwidth:** a cold visit fetches `core.js` (9.7 MB raw, about 3.5 MB on the wire gzipped, figures from the bootstrap design's session 69 correction) plus `page.js` and one loader; later examples are a few KB each. 100 GB a month is about 28,000 cold visits. Serving the raw `.wasm` instead (1.7 MB brotli) halves that, but `web/boot.js` would have to fetch it; held back by the no-size-work ruling until the first workbench ships, and listed as the first un-park if the limit nears.
- **Our time:** one `demo.sh` run per release, after `publish.sh`.
- **A custom domain**, if Ben wants one: about $12 a year (taste call 1).

## The local rulings

- **No lasting JavaScript escape hatch.** Packages stay Bench; the demo adds no way to run unlowered code. The new JS is host plumbing the Rust ruling assigns to the JS layer (fetch, storage) and one dialog of host chrome for the key, kept in JS so the key never enters the core: called out in `web/README.md` as the page's one JS-drawn control besides the lock cover.
- **Serve more than the founding examples.** Five domains, no game, one founding entry; the provider names no example, and the demo build reads `gallery.json` only. The provider contract's other customer is the OpenAI-compatible path (a non-Anthropic endpoint), named in its leaf.
- **Dogfood before locking in.** Before the demo's address is announced: (1) blind visitor legs, a Sonnet and a Haiku agent each (never Opus, per the dogfood tiers) driving the deployed preview in WebKit with `sleepy`, given only the address, a capped key of Ben's and a task ("make the synth's third patch brighter", "start from scratch and build a mortgage calculator with a payment chart", one non-musical, non-optical); each reports where the key note, the cost line or the agent's limits misled them, with tokens, dollars and wall time; (2) two people without Claude.ai, told nothing; (3) one leg whose in-page model is Haiku 5.5, to see whether the cheap option is usable or should be hidden. The page's copy and limits change from what they report, then a rerun, before the address goes in the README.

## Taste calls for Ben

1. **The address.** `bensyverson.github.io/wb/` (free, today) or a custom domain (about $12 a year, a name people remember, and it moves with us if the host changes). *Recommended: github.io now; a domain when the demo is announced beyond friends.*
2. **How long the key is kept.** Tab only, with an opt-in Remember box (recommended); always tab only; or always remembered. *Recommended: tab only by default, Remember as a box.*
3. **The default in-page model.** Opus 5.5 (the strongest; the API reference's default, and a cost the visitor chooses to lower) or Sonnet 5.5 (half the price per question). The picker shows all three with a cost estimate either way. *Recommended: Opus 5.5, because the first impression is what the agent can do; the visitor sees the price before asking.*
4. **The key path in every page, or the demo only.** Every page follows the 2026-11-23 ruling (a downloaded page or a local `wb bundle` can ask too), with one code path; demo only keeps other pages exactly as they are. *Recommended: every page, offered only where no `sample` resolves and no artifact host is present.*
5. **"Start from scratch" in the demo.** It is place 1's promise and the most impressive thing a visitor can do, and it makes the demo look more like a work surface than "clunky by design" suggests. *Recommended: ship it, labeled as an experiment, with Download as the only save.*
6. **OpenAI-compatible endpoints.** In the demo's first version, or after it. *Recommended: after; ruled third, and the Anthropic path proves the provider first.*

## Order

1. The probe (host, CSP, the direct call from a real page) and Ben's taste calls, in parallel.
2. `wb bundle --loader --runtime` and the demo build, and the Rust provider, in parallel.
3. The JS layer (`provider.js`, `key.js`) and the Ask pane's key states, on the provider.
4. A private preview on GitHub Pages (an unlisted path or the same address, unannounced), the dogfood, the fixes.
5. Announce: the address in `bensyverson/wb`'s README and the bootstrap's `chat.md` place.

## Tasks

Not imported. When imported, under `16Hu0V` (v1.1 Bootstrap), note the date here.

```yaml
tasks:
  - title: "The hosted demo: the example workbenches and the in-page agent on the visitor's key"
    desc: |
      Place 1 of project/2026-12-01-environments-and-use-cases.md as a public demo (Ben, session 71): a static page on GitHub Pages holding the gallery's workbenches and the in-page agent running on the visitor's own Anthropic key, sent straight from the browser. Design: project/2026-12-09-hosted-demo-design.md. The line that keeps a stored key safe: the key never enters the core, the demo serves only our examples and loads nothing by URL, and a CSP meta tag limits every page.
    children:
      - title: "Ben's taste calls on the hosted demo"
        ref: calls
        labels: [decision]
        desc: |
          Six calls in project/2026-12-09-hosted-demo-design.md, "Taste calls for Ben", each with a recommendation: the address (github.io or a domain), how long the key is kept (tab only with a Remember box), the default model (Opus 5.5), the key path in every page or the demo only, a "start from scratch" entry, and when OpenAI-compatible endpoints come. The key-keeping and every-page calls change leaves `jslayer` and `askpane`; the address changes `demobuild`.
        criteria:
          - "Each of the six calls has Ben's ruling recorded in the design doc as a marked block quote."
      - title: "Probe: a loader page under the demo's CSP on GitHub Pages, calling the API from the browser"
        ref: probe
        desc: |
          Before building, learn whether the demo's shape works in real browsers. Hand-make one loader page (wb bundle --loader, URLs edited to a same-origin runtime) with the CSP from the design doc's line table, push it to a scratch GitHub Pages site, and check in Safari and Chrome on the M1 Air: the core starts (wasm-unsafe-eval), the blob worker runs, the fm-synth audio worklet loads from blob:, fields draws in WebGL2, a style url() to another host is blocked, and a fetch to api.anthropic.com with the browser-access header and a real key (Ben's, capped) answers. curl already showed the API's CORS answers (design doc, Question 3); this checks the browser side and the CSP. Disposable code; the outcome is the final CSP and any surprise.
        criteria:
          - "A findings doc in project/ records, per browser, each check above passing or failing, with the console's CSP reports."
          - "The CSP the demo will ship is written in the findings, each directive with the check that needs it."
      - title: "wb bundle --loader --runtime <url>, and the demo build script"
        ref: demobuild
        blockedBy: [probe]
        desc: |
          The demo serves the runtime from its own origin, once per version, and each example as a small loader (design doc, Question 1). Add --runtime <url> to wb bundle --loader (default stays the jsDelivr URL, so the Claude.ai path is unchanged): page.js and core.js are named under it, relative or absolute. Then scripts/release-wb/demo.sh <out> [--publish]: the index from examples/gallery/gallery.json through scripts/gallery-index (a mode whose cards link to <name>/ instead of an artifact URL), v/<VERSION>/ with the runtime, one loader per entry plus scratch/ from guide/skeleton, the probe's CSP meta in every page, and a link back to the index on each example page. Without --publish it prints the git commands that force-push an orphan gh-pages branch of bensyverson/wb and runs none; with it, it pushes (Ben's yes, as publish.sh). Update scripts/release-wb/README.md and the gallery-index README.
        criteria:
          - "A wb-cli test shows --runtime puts the given base in both script URLs and that the default is unchanged."
          - "A test of demo.sh on a stub gallery writes the tree in the design doc, every page carrying the CSP meta and no page naming an example the manifest lacks."
          - "demo.sh without --publish changes no remote; the dry run is shown in the leaf's notes."
          - "Opening the built tree from a local static server shows the index and every example running, with a screenshot per page."
      - title: "wb-agent: an Anthropic key provider (the tool loop in Rust)"
        ref: provider
        desc: |
          Today the agent runs only through claude.use("sample"), whose host runs the tool loop. Add a provider to wb-agent (and wb-core's session) that runs the loop itself over the Anthropic Messages API, for pages with no sample: it builds each request's body and headers without the key, reads the streamed events the page forwards, runs each tool_use with the existing run_input, appends the response content verbatim (thinking blocks included: the history must be append-only), and ends with the existing Done. Decided in the design doc (Question 4): the model table in one place with prices; thinking left on and effort explicit; tool_choice auto; fallbacks "default" under the server-side-fallback-2026-07-01 beta; build_prompt split so the guide carries a cache breakpoint; a per-request turn cap; usage and a dollar estimate in the request's state; HTTP errors mapped onto SAMPLE_FAILURES plus a new bad_key code (401/403) that keeps the control. The ruled order (sample, then key, then OpenAI-compatible) is decided here from what the page reports. Raw HTTP, since there is no Rust SDK. Serve the OpenAI-compatible endpoint as the contract's second customer: keep the request and response shapes behind one seam, without building it. Update crates/wb-agent/README.md.
        criteria:
          - "Tests replay recorded event streams (text only, one tool call, several, a refusal, max_tokens, a 401, a 529, an abort mid-stream) and assert the request state, the writes and the undo after each."
          - "A test asserts no request the provider builds, and no state it keeps, contains the key, which the core is never given."
          - "A test asserts the second turn's body begins with the first turn's messages byte for byte, and that the guide block carries a cache breakpoint."
          - "The turn cap ends a request with a notice that names the cap, and its writes stay undoable as one step."
      - title: "web: provider.js and the key dialog"
        ref: jslayer
        blockedBy: [provider, calls]
        desc: |
          The JS side of the key path (design doc, Question 3). web/provider.js POSTs what the core built to api.anthropic.com, adds x-api-key and anthropic-dangerous-direct-browser-access, forwards the streamed bytes to the core unread, and aborts on the core's request; it judges nothing. web/key.js draws the key dialog as host chrome (the core's Ask pane asks for it by a frame request), keeps the key in sessionStorage or, with Remember ticked, localStorage, offers Forget, and tells the core only whether a key is set and which model was chosen. It shows the page's note about the key (draft in the design doc). Call it out in web/README.md as the one JS-drawn control besides the lock cover, and add both modules to wb-bundle's MODULES.
        criteria:
          - "web tests with a stub fetch show a full request streamed to the core, an abort, and a refused key reopening the dialog."
          - "A test shows the key appears in no core call, no Events log line and no Download's bytes."
          - "With no window.claude and a key set, the Ask pane works in a real browser against the API; with sample present, no key UI appears (screenshots of both)."
      - title: "The Ask pane's key states: add a key, usage per request, a refused key"
        ref: askpane
        blockedBy: [provider, calls]
        desc: |
          The Ask pane (wb-core session/agent_view.rs) today exists only while sample resolves. With the key provider it also shows on pages with no sample and no artifact host: "Add an API key to ask" with a button that asks the host for the key dialog, the chosen model, the request's usage and dollar estimate under each answer, the bad_key notice, and the turn cap's notice. Its words come from the design doc's draft and the dogfood's changes.
        criteria:
          - "wb-core tests render the pane in each state (no key, key set, running, answered with usage, bad key, cap reached)."
          - "Headless screenshots of each state are attached to the leaf."
      - title: "Dogfood the demo preview: blind visitor legs and two people without Claude.ai"
        ref: dogfood
        blockedBy: [demobuild, jslayer, askpane]
        desc: |
          Before the address is announced (design doc, "The local rulings"). Deploy the preview. Blind legs: a Sonnet and a Haiku agent, each driving the page in WebKit with sleepy, given the address, a capped key of Ben's (spend needs his yes) and one task each (change an example, and start from scratch on a non-musical, non-optical tool); one more leg with Haiku 5.5 as the in-page model. Each reports where the key note, the cost line or the agent's limits misled them, plus tokens, dollars, wb calls ok and errored, and wall time. Then two people without Claude.ai, told nothing. Change the copy and limits from what they report, rerun the legs once, and fill the key note's cost line with measured figures.
        criteria:
          - "A findings doc records each leg's report and metrics, and what changed in the page because of it."
          - "The key note's cost line quotes measured dollars per question per model, naming how they were measured."
          - "Ben has seen the findings and said whether to announce."
      - title: "Announce the demo: the address in bensyverson/wb and the bootstrap's chat place"
        ref: announce
        blockedBy: [dogfood]
        desc: |
          Put the demo's address in bensyverson/wb's README (through guide/ and assemble.sh, never edited there) and in guide/places/chat.md as where a person without a shell or Claude.ai can try a workbench, and run demo.sh --publish in the release that carries it. Correct project/2026-12-01-environments-and-use-cases.md's place 1 in place: the key path exists, and its risk premise (packages as page code) was written for the JS kit.
        criteria:
          - "The released README and chat.md name the address, and the address serves the release's VERSION."
          - "The environments doc's place 1 carries a marked correction pointing at the design doc."
```

The isolation design for arbitrary packages is not a leaf here. If Ben wants shareable links or uploads, it goes in `project/backlog.md` as "Strangers' workbenches beside a visitor's key": a sandboxed frame on a separate origin, the key on the parent, each call brokered with a visible spend cap. It is un-parked by a request for shareable demo links.
