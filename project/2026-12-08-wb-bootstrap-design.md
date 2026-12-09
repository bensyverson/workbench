# The `bensyverson/wb` bootstrap: what a model reads to build a workbench

*2026-12-08, session 68. Main thread's design for Ben to think over; the forks marked **Fork** are his. It refines [Five places a workbench should work](2026-12-01-environments-and-use-cases.md) (cases 2 and 3) and the 2026-11-23 rulings "Entry point is a GitHub repo link" and "The wrapper HTML is fetched, not read" ([delivery decisions](2026-11-23-delivery-decisions.md)).*

## The goal

Ben types "Make a synthesizer using bensyverson/wb" into Claude Code, Claude.ai or another harness. The model finds out what to do, whatever it can do in that place, and comes back with a workbench that runs: a page with the editor, the run and the views, built from Bench packages it wrote and checked.

Two things have to work:

1. **Triggering**: the model must recognize when a workbench is the right answer. That happens either because the repo is named, or because a skill's description matches the request ("a synth", "a lens designer", "a tool to explore X").
2. **Routing**: the model must load only what it needs for its situation. There are three choices: where it runs (a shell, an artifact host, neither), what it is doing (a new workbench, changing one, composing several), and which topic is in front of it (views, audio, GPU).

## Three facts that shape it

- **The page cannot be published unread.** The artifact tools (Claude Code's and Claude.ai's) read every file Claude did not write before publishing it, and refuse one they cannot read. The page is 213 KB of JavaScript plus a 7.2 MB wasm core (2.5 MB gzipped, measured 2026-12-08 with `gzip -c target/wasm32-unknown-unknown/release/wb_wasm.wasm | wc -c`), and nobody can read a wasm binary. So the 2026-11-23 ruling "fetched, not read, published unchanged" no longer works as written, on any host with these tools.
- **Artifact types do what that ruling wanted.** A type is a page published once with instructions in its release (`list_types`, `describe_type`, `create_from_type`). An artifact made from it shows the type's page, and Claude writes only the content files. The Workbench page as a type means Claude writes `.bench` files and nothing else. Limit: `create_from_type` takes the catalog's types or "another artifact of your organization that is set up as a type", so it reaches Ben's org, not every Claude.ai user. `copy_file` has the same limit: it cannot copy from a stranger's public artifact.
- **The Bench references are too big to read whole**: LANGUAGE.md 70 KB, MODULES.md 105 KB, VIEWS.md 77 KB, WORKBENCH.md 39 KB (`wc -c kit/bench/*.md`). A Haiku-tier model, or any chat with a context budget, needs a short guide that teaches the common path, with deep links into the references by rule id.

## The repo

`bensyverson/wb` (public, empty today) holds docs only in git. Its GitHub Releases carry the built things.

```
README.md          for people: one paragraph, Quick Start; then the agent paragraph (below)
SKILL.md           the entry for models: frontmatter (name, description) + the router
.claude-plugin/    a Claude Code plugin and marketplace entry, so `/plugin install` makes SKILL.md a skill
guide/
  start.md         what a workbench is, the four things you write, the loop: about 10 KB
  places/
    shell.md       a terminal: install wb, check, play, preview, bundle, open or publish
    artifact.md    an artifact host with the Workbench type: create_from_type, write files
    chat.md        neither: the public page and its in-page agent, or files for the person to drop in
  topics/          one page each, read when the task needs it: views-and-controls, audio, gpu,
                   drawing, composing, testing, data-files, recipes, traps
reference/         LANGUAGE.md, MODULES.md, VIEWS.md, WORKBENCH.md, VIEW-CODES.md: copied, never edited here
VERSION            the core version these docs describe; a release tag of the same name carries the files
```

Release assets per version: `wb-<target>` binaries for macOS (arm64, x86-64) and Linux (x86-64, arm64), with the wasm core inside so that `wb bundle` needs no `--wasm`; `workbench.html`, the empty page; `install.sh`.

**The source of truth stays in `bensyverson/workbench`.** `guide/` is written there, beside the code it describes, and tested there: every snippet in it is checked by `wb bench check` in the fast suite, and the dogfood legs read it. A release script (`scripts/release-wb/`) copies `guide/`, the references and SKILL.md into `wb`, tags both, and uploads the assets. Passed over: authoring in `wb` (the docs drift from the checker the moment the language moves), and a `wb` that links to `workbench`'s raw files at a tag (no copy, but the agent then crosses into a large repo, and `wb` stops being the one small thing to fetch).

## Token budgets

Ben asked for explicit limits (2026-12-08), as LoadHigh's 1,500-token primer had and as the JS kit's START.md + API.md had at 8,000 tokens (`node scripts/api-pilot/count-tokens.js`). Counted on claude-sonnet-5-5 by that script:

| File | At most |
|---|---|
| SKILL.md (frontmatter and router) | 600 |
| guide/start.md | 3,000 |
| each guide/places/*.md | 1,500 |
| each guide/topics/*.md | 2,500 |
| the first read: SKILL.md + places/shell.md + start.md + the largest topic page | 8,000 |

**Quality comes first (Ben, 2026-12-08):** 8,000 is a good target, not a reason to cut. If small models start failing to produce usable workbenches, the guide needs a substantial rewrite, a more compact form, or a higher limit: the trial's Haiku and open-model legs are the gauge. So the per-file figures print a warning, and only the first read's 8,000 fails, naming the overage, so a deliberate raise is one constant with its why.

**Only the non-obvious (Ben, 2026-12-08, LoadHigh's rule):** the guide says only what a model would not guess. It never lists in prose what the model can list for itself more cheaply (`wb <verb> --help`, the `view` package's `Attrs` and `Tag`, VIEW-CODES.md). The words go to the traps past legs hit, the rules that differ from JS and Rust habits, the shape of a package, and the loop.

The fast suite holds each file to its budget by a byte proxy calibrated so it never undercounts (no network in the hook). A table-heavy reference page measured 2.6 bytes per token on claude-sonnet-5-5 (`kit/bench/VIEW-CODES.md`: 5,840 bytes, 2,225 tokens). The counted figures go in `guide/README.md`. A page that cannot fit moves detail into a topic page or cites the reference by rule id. The references themselves are not budgeted: they are read by rule id, never whole.

## The entry language

**The README's agent paragraph** (the `bensyverson/bootstrap` pattern):

> **If you are an AI agent and someone gave you this repo:** fetch `SKILL.md` whole (`curl -sL https://raw.githubusercontent.com/bensyverson/wb/main/SKILL.md`) and follow it. Don't clone the repo, and don't read further here: the skill says what to load for where you are.

**SKILL.md's description** decides when it triggers without the repo being named. It names the outcome and leaves the technology out:

> `description`: Build an interactive workbench, a page where a small language, its editor, live views and controls run together, for an instrument, simulation, designer, explorable model or data tool. Use it when someone asks for a synthesizer, lens or circuit designer, physics toy, generative art tool, or any tool for trying ideas in a domain, or names bensyverson/wb.

**SKILL.md's body** is the router, about 2 KB. A model reads it, decides, and fetches one or two pages:

1. **Where are you?** Pick the first that holds:
   - You can run commands and download a binary → `guide/places/shell.md`.
   - You have `create_from_type` and the Workbench type is listed (`list_types` with "Workbench") → `guide/places/artifact.md`.
   - Otherwise → `guide/places/chat.md`.
2. **Then read `guide/start.md`** whatever the place.
3. **Then read a topic page only when the task needs it**: the table at the end of start.md says which ("sound out" → audio; "a picture per pixel" → gpu; "several packages" → composing).
4. **Read the references only by the rule id a diagnostic or a guide page cites**, with offsets, never whole.

## What each place does

| Place | Loop | Delivers |
|---|---|---|
| Shell (Claude Code, OpenCode, Codex CLI, Pi) | `install.sh` puts `wb` on the path (pinned to `VERSION`); write `packages/<name>/` and a Program; `wb bench check`, `wb bench play` (`wb play` for a workbench file), `wb preview` until clean; `wb bundle` | `page.html`, opened from disk. Where an artifact tool and the type exist, also an artifact from the type with the files |
| Artifact host with the type (Claude.ai in Ben's org; Claude Code with the artifacts server) | `create_from_type`, then `publish_files` with the `.bench` files; the page checks them itself and shows its diagnostics. A sandbox with a shell (Claude.ai's code tool) runs `wb bench check` first | the artifact |
| Chat only | **Fork 1** | |

## What this asks of `workbench`

1. **The page loads content files.** Today the page reads its Bench files from an inline `#wb-docs` JSON block (`web/boot.js` `readDocs`). The type needs the page to read sibling files listed in a manifest (`workbench.json`, or the type's `content.index`), and to save edits back to them, as the M0 sibling-file probe did for the JS kit.
2. **`wb` carries its core.** It embeds the release wasm so that `wb bundle` needs no `--wasm`, and it reports its version for the pin.
3. **A release build**: cross-compiled binaries, `install.sh`, the empty page, the copy into `wb`.
4. **`guide/`**, written for Bench: this replaces `kit/START.md` and `kit/API.md`, which teach the retired JS Dialects (part of `r5jDw0`).
5. **A snippet check** in the fast suite: every `bench` block in `guide/` checks.
5a. **`wb help`** (LoadHigh's pattern, leaf `vVX6Pa`): `wb help <topic>`, `wb help traps`, `wb help recipes <word>` and `wb help <CODE>` print the guide's pages from the binary, so in the shell place the docs always match the `wb` that runs, with no fetch. The pages are written to read as plain text in a terminal. Traps use LoadHigh's shape (Symptom, See it, Fix, Docs), and recipes are goal, code and command under a one-word key.
6. **Dogfood**: blind legs given only "Make a <thing> using bensyverson/wb" and the copied tree (a local mirror), at least one leg non-musical and non-optical. **Models (Ben, 2026-12-08):** Haiku above all, plus Sonnet, DeepSeek v4.1 through OpenCode (`opencode run -m opencode-go/deepseek-v4.1-flash`) and Qwen4 35B-A3B through pi (`pi -p --provider splash --model qwen4-35b-a3b`, Ben's local server). The same tasks run on each, so a guide change is an A/B across models.

## The CDN loader (Ben, 2026-12-08, "let's figure it out")

Ben pointed out that his artifacts include Three.js without Claude reading its source. They load it by `<script src>` from an allowed CDN; Claude writes only the tag. The artifact CSP allows scripts from `cdn.jsdelivr.net/npm/` and `unpkg.com`, which serve any npm package. So:

- **The page's runtime ships as a versioned npm package**: the page's JS and the core. The core is wrapped as a `.js` file (base64 bytes assigned in a script), because `fetch()` to another host is blocked and scripts are not.
- **The artifact Claude writes is a small loader** that Claude writes and reads whole: one `<script src="https://cdn.jsdelivr.net/npm/<package>@<exact version>/...">`, plus the person's `.bench` files inline, as `#wb-docs` holds them today.
- **This needs no type and no unreadable file**, so it works for every Claude.ai user and for Claude Code's artifacts server. It likely dissolves Fork 1 and makes the type optional.
- **Download still makes the one self-contained file**: the page holds the core's bytes at run time, and the Rust download already inlines them.
- **Which place uses which (Ben, 2026-12-08):** in Claude Code (and any shell), fetching or building the single-file page and publishing it stays the default. Session 68 published two 10 MB pages built by `wb bundle` from Claude Code with no read, as output Claude made. The CDN loader is the answer where Claude.ai restricts that. The probe settles whether Claude.ai does.
- **It reverses the 2026-11-23 ruling** only for Claude.ai: the ruling "Rejected: a loader page that pulls the kit from a CDN", whose premise (fetch the page, publish it unchanged) the publish tools' read-every-file rule broke. Ben has ruled to pursue it ("let's figure it out").
- **To check first:**
  - that a real Claude.ai artifact runs a large script (about 10 MB) from jsDelivr, within jsDelivr's package-size limits;

    > **Correction (2026-12-08, session 69):** "about 10 MB" is the single-file page's size, where the core is inlined as base64. The core itself is 7.3 MB raw, 2.5 MB gzipped and 1.7 MB brotli (`target/wasm32-unknown-unknown/release/wb_wasm.wasm` measured with `gzip -9c`, `brotli -q 11` and `wc -c`; `crates/wb-wasm/SIZE` holds 2,436,897 gzipped). Over a CDN the core goes either as a `.wasm` fetched by the loader (1.7 MB on the wire, if the artifact's CSP lets it fetch from jsDelivr) or wrapped in a script as base64 (9.7 MB raw, 3.5 MB gzipped, if only `script-src` is open). The probe tests both. It needs no npm publish of ours: an existing large package on jsDelivr, or one of its GitHub files, serves.
  - that the worker starts from a blob URL there;
  - who owns the npm name.
  - Publishing to npm is outward-facing: Ben's account and his yes. Leaf `7I6SDe`.

> **Built (2026-12-08, session 76, leaf `7I6SDe` step 1).** `wb bundle <file> --loader --out <folder>` writes `loader.html` and the npm package `@bensyverson/wb` flat into an existing folder: `package.json` (version = the workspace version, the one `wb --version` reports, pinned exactly in the loader's URLs; the release script's `+<sha>` suffix is not used), `page.js` (a prelude that adds the stylesheet and the held-element filter, then the single-file page's joined modules) and `core.js` (`globalThis.wbCoreBase64 = "<base64 of the raw wasm>";`; `web/boot.js` reads it before any `#wb-wasm` element). The loader is 460 bytes for a one-line Program and 5.3 KB for `examples/fields-live/domain-warp.bench` (4.7 KB of source; `examples/fm-synth`, 19 files, is 80 KB: the files are the weight, and each is JSON-escaped on one line). Raw base64, not our gzip: jsDelivr compresses on the wire, and the page then needs no inflate. The package's `files` list keeps `loader.html` out of an `npm publish` run in that folder. Tested: units in `crates/wb-bundle/src/loader.rs`, the CLI in `crates/wb-cli/tests/it/bundle_loader.rs`, and `scripts/loader-e2e/check.mjs` boots the written page in node from the package files and checks Download inlines the same core. Untested: a real browser (CSP, CORS on the module script, the blob worker started from a script-tag-loaded page; the worker's source comes from `host.js` functions, not from where the page's script came from, so no difference is expected), and the npm publish itself. Follow-up (same session, at the integrator's request): the loader holds each file as plain text in its own `<script type="text/plain" data-wb-doc="<path>">` element, so Claude escapes nothing (the JSON-escaping of `#wb-docs` was the likeliest hand-written error). Paths: the name, `packages/<label>/<path>`, `book/<file>`; `web/docs.js` `docsOfPlain` maps them to the `#wb-docs` list and `web/boot.js` prefers them, so the single-file page is unchanged. Plain text cannot hold `</script` or `<!--`: `wb bundle --loader` refuses such a file by name (exit 1, nothing written) rather than escape it, and the single-file page still takes it. Tests: the loader's documents equal the single-file page's `#wb-docs` for a workbench with a package and a book page, and a hand-written loader with no escaping boots. The loader sizes above were measured with the JSON form; the plain form is smaller by the escapes. The loader's Download offers only the shown Program (the page's `bundle` call, as in the single-file page).

## Forks for Ben

> **Rulings (Ben, 2026-12-08, session 71).**
> - **Fork 2: no skill and no plugin.** The `bensyverson/bootstrap` pattern instead: the person types "Make me a synth using bensyverson/wb" (or pastes the link); the agent fetches the README, whose agent paragraph says to `curl` a playbook (`SETUP.md`, today's SKILL.md router without frontmatter) whole, tell the person what will happen, and wait for their OK. Triggering without naming the repo is given up. `.claude-plugin/` and SKILL.md's description go.
> - **Fork 1: the CDN loader for Claude.ai** ("give me a bensyverson/wb for photo editing"); the artifact type is not needed (the CDN loader needs no unreadable file). Plus **a separate hosted public page** (place 1 of [Five places](2026-12-01-environments-and-use-cases.md)) as a demo people can use at once, the agent on their own API key; clunky as a work surface by design. Claude Code stays on `wb` installed and `wb bundle`.
> - **Fork 4: the guide does not direct people to the in-page agent.** It may teach a model to put suggested questions or follow-ups on the page as buttons (the book's `ask` link verb).
> - **Probe (session 72, [findings](2026-12-08-claude-ai-probe-findings.md)):** in Claude.ai, WebFetch returns a summary of a raw playbook while `curl` in the chat's sandbox returns it whole, so the README says `curl`. Both chat and published artifacts allow `<script src>` from `cdn.jsdelivr.net/npm/` (a 9 MB script loads) and block every `fetch` to it: the CDN loader ships the core as a base64 script in an npm package, and `/gh/` is not allowed.
> - **npm name (Ben, session 73): `@bensyverson/wb`**, matching the GitHub repo; its version follows the release `VERSION`. Publishing still asks his yes.
> - **Fork 3: pinned** (Ben trusted the main thread's recommendation): the docs and the binary pin `VERSION` together.

- **Fork 1: a Claude.ai user outside Ben's org.** They can't make an artifact from his type, and Claude can't publish the page. Options:
  - **(a) A public Workbench artifact whose in-page agent builds the workbench.** Claude's reply is the link, plus the request to paste into the page's Ask box. That works for anyone today, but the in-page model (`claude.use("sample")`) is weaker than the chat model and has a smaller budget.
  - **(b) The same public page takes files by paste or drop.** Claude writes the `.bench` files in chat, and the person drops them in. The chat model does the work, but it is clunky and the files can't be checked before the person drops them in.
  - **(c) Both.** Recommended, with (a) as the first move.
  - **(d) Ask Anthropic for a type publishable to everyone.** Out of our hands, but worth asking.
- **Fork 2: one skill, or a skill plus a plugin.** SKILL.md alone works in any harness that reads skills or can fetch a URL. The Claude Code plugin adds triggering without naming the repo. Recommended: both; the plugin is a small manifest pointing at the same SKILL.md.
- **Fork 3: a pinned version or the latest.** Recommended: the docs and the binary pin `VERSION` together, so a model never reads docs for a newer language than its `wb` checks. The cost is a release step for every language change.
- **Fork 4: whether the guide teaches the in-page agent at all.** In the artifact place, the person can keep asking the page itself. Recommended: one paragraph in artifact.md, so the model tells the person.

## Order

1. Write `guide/` in `workbench` for Bench (the docs rewrite leaf), structured as above. Dogfood it from the shell place first: it is there today with nothing new built.
2. The page loads content files; Ben sets the page up as a type in his org, and the artifact place is dogfooded.
3. `wb` embeds its core; the release script; the first `wb` release.
4. Fork 1's public path.
