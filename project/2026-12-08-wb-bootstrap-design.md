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
                   composing, testing, data-files
  reference/       LANGUAGE.md, MODULES.md, VIEWS.md, WORKBENCH.md, VIEW-CODES.md: copied, never edited here
VERSION            the core version these docs describe; a release tag of the same name carries the files
```

Release assets per version: `wb-<target>` binaries for macOS (arm64, x86-64) and Linux (x86-64, arm64), with the wasm core inside so that `wb bundle` needs no `--wasm`; `workbench.html`, the empty page; `install.sh`.

**The source of truth stays in `bensyverson/workbench`.** `guide/` is written there, beside the code it describes, and tested there: every snippet in it is checked by `wb bench check` in the fast suite, and the dogfood legs read it. A release script (`scripts/release-wb/`) copies `guide/`, the references and SKILL.md into `wb`, tags both, and uploads the assets. Passed over: authoring in `wb` (the docs drift from the checker the moment the language moves), and a `wb` that links to `workbench`'s raw files at a tag (no copy, but the agent then crosses into a large repo, and `wb` stops being the one small thing to fetch).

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
| Shell (Claude Code, OpenCode, Codex CLI, Pi) | `install.sh` puts `wb` on the path (pinned to `VERSION`); write `packages/<name>/` and a Program; `wb bench check`, `wb play`, `wb preview` until clean; `wb bundle` | `page.html`, opened from disk. Where an artifact tool and the type exist, also an artifact from the type with the files |
| Artifact host with the type (Claude.ai in Ben's org; Claude Code with the artifacts server) | `create_from_type`, then `publish_files` with the `.bench` files; the page checks them itself and shows its diagnostics. A sandbox with a shell (Claude.ai's code tool) runs `wb bench check` first | the artifact |
| Chat only | **Fork 1** | |

## What this asks of `workbench`

1. **The page loads content files.** Today the page reads its Bench files from an inline `#wb-docs` JSON block (`web/boot.js` `readDocs`). The type needs the page to read sibling files listed in a manifest (`workbench.json`, or the type's `content.index`), and to save edits back to them, as the M0 sibling-file probe did for the JS kit.
2. **`wb` carries its core.** It embeds the release wasm so that `wb bundle` needs no `--wasm`, and it reports its version for the pin.
3. **A release build**: cross-compiled binaries, `install.sh`, the empty page, the copy into `wb`.
4. **`guide/`**, written for Bench: this replaces `kit/START.md` and `kit/API.md`, which teach the retired JS Dialects (part of `r5jDw0`).
5. **A snippet check** in the fast suite: every `bench` block in `guide/` checks.
6. **Dogfood**: blind legs given only "Make a <thing> using bensyverson/wb" and the copied tree (fetching from a local mirror), one per place, Sonnet and Haiku, at least one leg non-musical and non-optical.

## Forks for Ben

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
