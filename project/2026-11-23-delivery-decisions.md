# Delivery decisions

*2026-11-23 · rulings from Ben in the first session, refining [the kit proposal](2026-11-23-workbench-kit-proposal.md)*

## The goal behind the kit

The aim is the tightest possible feedback loop for the user, at two levels: improving the domain language itself, and using it to try ideas quickly. Four things tighten it:

1. **Infrastructure:** the workbench HTML and its IR pipeline take a user-specified DSL to running code.
2. **Progressive disclosure for agents:** a short entry document, then the DSL reference, then the optional textbook. [`agents/cli-design.md`](agents/cli-design.md) ▸ Discoverability is the model, though this is not a CLI.
3. **Token efficiency:** less reading, searching, parsing, thinking and generating.
4. **Small models:** 1–3 together should let small local models use a finished workbench to make new apps quickly.

The user's flow on claude.ai is: paste a link → create a DSL → fill the workbench's slots (DSLs, files) → start the workbench → iterate on programs and on the DSL itself. The same flow must work locally, in Claude Code or OpenCode, and on other platforms.

## Rulings

- **Entry point is a GitHub repo link.** Its README carries an "if you're an agent and someone pasted this link" paragraph pointing at a playbook to fetch whole with `curl` from `raw.githubusercontent.com`, the pattern `bensyverson/bootstrap` uses. Whether the kit is this repo or a separate one is open; keep the kit self-contained in its own folder so it can be split out.
- **The wrapper HTML is fetched, not read.** The repo ships one or more prebuilt wrappers. The agent downloads a wrapper into its sandbox and publishes it unchanged beside the data files it wrote. It never reads the kit into context. (Rejected: a loader page that pulls the kit from a CDN.)
- **Storage is whatever is most Claude-native.** The DSL, book and configuration can be flat files. How to use the artifact `db` is the implementer's call.
  > **Settled by [M0](2026-11-23-m0-platform-probe.md):** the package is the artifact's own sibling files, and the page saves edits with `artifact.publish(files)`. `db` is an optional live channel between the chat and an open page.
- **Artifacts must survive download.** A user may start with an artifact and then download it to run locally. The downloaded form therefore has to work from `file://`, which in practice means one self-contained file.
- **In-page model access, in order:** Claude built in (the `sample` capability), then an Anthropic API key, then any OpenAI-compatible endpoint. On claude.ai only the first applies, because pages cannot fetch other hosts; opened locally, all three do.
- **No verbatim reuse of Ramon's or Manuel's prompts or HTML**, so there is no credit comment or reuse language, which keeps the kit business-friendly. The DMG Workbench serves only as a test oracle and a reference, read from `project/2026-11-23-dmg-workbench.html` by test scripts and never copied into the kit. The same holds for Manuel's [ds-js-os](https://github.com/wesen/2026-10-20--ds-js-os), Candela and CJI (2026-11-23, with Ben): take ideas, copy no code; they carry no license. See [passes, queries and several IRs](2026-11-23-passes-queries-and-several-irs.md).
- **Owning a parser is deliberate.** The original prompts said "no parser or interpreter" because, without that line, large models wrote their own every time. The kit builds or sources one once so that no workbench recreates it, and owning it is what lets runtime lambdas lower to the IR.
- **Checks run in the browser as the baseline.** Every check must run inside an artifact page. Node is an extra for agents with a shell; the kit's code runs in both.
- **Defaults delegated to the implementer:** D1 (typed operators) stays open, with the parser kept easy to extend for it; M1's preset choice and comparison method are the implementer's.
- > **Superseded 2026-12-04 (Ben): the stack moves to Rust.** See the ruling *One Rust core* at the end of this doc. The JavaScript stack below stands until the Rust core replaces it, and then retires.

  **Stack: JavaScript, type-checked by TypeScript.** The kit is plain JavaScript ES modules, checked with `tsc --noEmit` under `checkJs` and `strict`. Implementation files carry JSDoc annotations. Shared types such as the IR and the AST live in `.d.ts` files, imported with `/** @import … */`; they double as a compact, exact reference for agents. Tests use `node:test` on Node 26. `typescript` is the only dependency, dev-only and pinned.
  - **Why not TypeScript source**, which was briefly the ruling: the page is the baseline, and it can import the kit's sibling ES modules directly (M0). Plain JS means no build or type-stripping step on any path, and the single-file bundle only inlines. Workbench files (dialects, programs, helpers) must be JavaScript anyway, because the page runs them directly and the parser reads them through `String(fn)`. So everything that runs is what was written, in one language, with matching line numbers. The cost is wordier annotations in implementation files.

> **Ruled 2026-11-29 (Ben): the view is the web.** Any workbench host can be assumed to be web-based. The kit owns the run, the checks and the workbench around them, not the view: a package's view is ordinary web code, and the kit keeps a vocabulary only where something crosses a seam between packages. Simplify and delete what the web already does, and take care at the seams between the IR and WebGPU, WebGL, Canvas, JS numbers and strings, Web Audio and Web MIDI. Why and the plan: [the view is the web](2026-11-29-view-is-the-web-plan.md).

> **Ruled 2026-12-04 (Ben): one Rust core.** Everything the system needs moves into one Rust codebase. It builds to one wasm module for the page and one native executable for the command line, and the web app becomes a thin JavaScript layer for the DOM and web APIs (events, canvas and GPU submission, fetch, storage, the artifact runtime). The JavaScript DSL and the JS kit built around it retire rather than being ported. Bench is the language packages are written in, so the founding workbenches are rewritten in Bench, not translated from JS. Ben's words: "eat the frog and bring everything we need into Rust, retiring the old JS DSL and its kit." **Boundary rule, from the spike:** whole pipelines run inside the wasm, and only flat values cross: text and events in; diagnostics, emitted code and a display list out. Trees crossing as objects made the parser 3x slower than JS. **Still standing:** "the view is the web" (the host is a browser; the JS layer draws what the core decides) and "no lasting JavaScript escape hatch" (which this ruling completes). **Still to plan:** what moves over and in what order, and how the JS work becomes the parity reference. Why: [the Rust/wasm spike](2026-12-04-rust-wasm-spike-findings.md), [the lowering spike](2026-12-04-bench-lowering-spike.md).
